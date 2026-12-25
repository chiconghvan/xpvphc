use super::{
    PREVIEW_MIN_REM, Shell,
    navigation::Page,
    preview_max_width,
    table::{Header, LedgerTable, Row},
    widgets::{caption, file_drop_zone, scene_body, scene_title, section},
};
use crate::excel_import::{
    self, CellAddress, DetailField, DetailTab, ImportCommit, ImportKind, ImportedRow, Issue,
    Review, ReviewRow, WorkbookInput,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, Selectable, Sizable, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    label::Label,
    notification::Notification,
    resizable::ResizableState,
    select::{Select, SelectEvent, SelectState},
    spinner::Spinner,
    tab::{Tab, TabBar},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, ExternalPaths, FocusHandle, Focusable, PathPromptOptions, Pixels,
    ScrollHandle, SharedString, Subscription, TestSupportExt, Window, div, relative, rems,
};
use std::{io::Write, path::Path, sync::Arc};

const ROWNUM: Header = Header("row", "Dòng", 5.0, true);
const STATE: Header = Header("status", "Trạng thái", 18.0, false);
const NAME: Header = Header("name", "Tên đối tượng", 16.0, false);
const CASE_NAME: Header = Header("name", "Tên vụ việc", 16.0, false);
const PEOPLE: &[Header] = &[ROWNUM, NAME, Header("id", "Số CCCD", 12.0, false), STATE];
const ORGS: &[Header] = &[
    ROWNUM,
    NAME,
    Header("id", "Số định danh", 14.0, false),
    STATE,
];
const CASES: &[Header] = &[
    ROWNUM,
    CASE_NAME,
    Header("party", "Đối tượng đã đối chiếu", 16.0, false),
    Header("date", "Ngày vi phạm", 10.0, false),
    Header("outcome", "Kết quả xử lý", 13.0, false),
    STATE,
];
const SAVED_CASES: &[Header] = &[ROWNUM, Header("code", "Mã vụ việc", 12.0, false), CASE_NAME];
const SAVED_SUBJECTS: &[Header] = &[ROWNUM, Header("code", "Mã đối tượng", 12.0, false), NAME];
#[derive(Default)]
enum Stage {
    #[default]
    Choose,
    Review {
        input: Arc<WorkbookInput>,
        review: Arc<Review>,
    },
    Saved {
        kind: ImportKind,
        filename: String,
        rows: Vec<ImportedRow>,
    },
}

#[derive(Default, PartialEq, Eq)]
enum Work {
    #[default]
    Idle,
    Prompting,
    Reading(String),
    Saving,
    SavingTemplate,
    CheckingEdit,
}

enum CellInput {
    SingleLine(Entity<InputState>),
    Multiline(Entity<TextareaState>),
    Choices(Entity<SelectState<Vec<SharedString>>>),
}

impl CellInput {
    fn focus(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        match self {
            Self::SingleLine(input) => input.read(cx).focus_handle(cx).focus(window, cx),
            Self::Multiline(input) => input.read(cx).focus_handle(cx).focus(window, cx),
            Self::Choices(input) => input.read(cx).focus_handle(cx).focus(window, cx),
        }
    }
}

struct CellEditor {
    address: CellAddress,
    input: CellInput,
    error: Option<String>,
    _subscription: Option<Subscription>,
}

pub(super) struct ImportScene {
    kind: Entity<SelectState<Vec<SharedString>>>,
    table: Entity<TableState<LedgerTable>>,
    stage: Stage,
    work: Work,
    error: Option<String>,
    errors_only: bool,
    selected: Option<crate::domain::Id>,
    show_detail: bool,
    detail_tab: DetailTab,
    detail_scroll: ScrollHandle,
    detail_focus: FocusHandle,
    review_panes: Entity<ResizableState>,
    show_empty_fields: bool,
    editor: Option<CellEditor>,
}

impl ImportScene {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        let kinds = ImportKind::ALL.map(|kind| SharedString::from(kind.label()));
        Self {
            kind: cx
                .new(|cx| SelectState::new(kinds.to_vec(), Some(IndexPath::new(0)), window, cx)),
            table: cx.new(|cx| {
                TableState::new(LedgerTable::new(PEOPLE), window, cx).row_selectable(true)
            }),
            stage: Stage::Choose,
            work: Work::Idle,
            error: None,
            errors_only: false,
            selected: None,
            show_detail: false,
            detail_tab: DetailTab::Overview,
            detail_scroll: ScrollHandle::new(),
            detail_focus: cx.focus_handle(),
            review_panes: cx.new(|_| ResizableState::default()),
            show_empty_fields: false,
            editor: None,
        }
    }

    pub(super) fn is_busy(&self) -> bool {
        self.work != Work::Idle
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Shell>) {
        self.stage = Stage::Choose;
        self.work = Work::Idle;
        self.error = None;
        self.errors_only = false;
        self.show_empty_fields = false;
        self.editor = None;
        self.refresh_table(cx);
    }

    fn selected_kind(&self, cx: &gpui_kit::App) -> ImportKind {
        self.kind
            .read(cx)
            .selected_index(cx)
            .map_or(ImportKind::Individual, |index| ImportKind::ALL[index.row])
    }

    fn refresh_table(&mut self, cx: &mut Context<Shell>) {
        let (headers, rows) = match &self.stage {
            Stage::Choose => (PEOPLE, Vec::new()),
            Stage::Review { input, review } => {
                let headers = match input.kind {
                    ImportKind::Individual => PEOPLE,
                    ImportKind::Organization => ORGS,
                    _ => CASES,
                };
                let rows = review
                    .rows
                    .iter()
                    .filter(|row| !self.errors_only || !row.issues.is_empty())
                    .map(|row| {
                        let mut cells = vec![
                            row.row.to_string().into(),
                            row.name.clone().into(),
                            row.identification.clone().into(),
                        ];
                        if input.kind.is_case() {
                            cells.extend([row.date.clone().into(), row.outcome.clone().into()]);
                        }
                        cells.push(row.issues.first().map_or_else(
                            || "Hợp lệ".into(),
                            |issue| format!("{} · {}", issue.location(), issue.message).into(),
                        ));
                        Row {
                            target: row.id,
                            key: row.id.to_string().into(),
                            cells,
                        }
                    })
                    .collect();
                (headers, rows)
            }
            Stage::Saved { kind, rows, .. } => (
                if kind.is_case() {
                    SAVED_CASES
                } else {
                    SAVED_SUBJECTS
                },
                rows.iter()
                    .map(|row| Row {
                        target: row.id,
                        key: row.id.to_string().into(),
                        cells: vec![
                            row.row.to_string().into(),
                            row.code.clone().into(),
                            row.name.clone().into(),
                        ],
                    })
                    .collect(),
            ),
        };
        let selected = self
            .selected
            .and_then(|id| rows.iter().position(|row| row.target == id));
        self.table.update(cx, |table, cx| {
            table.delegate_mut().set_rows(headers, rows);
            table.refresh(cx);
            if let Some(index) = selected {
                table.set_selected_row(index, cx);
            } else {
                table.clear_selection(cx);
            }
        });
        if selected.is_none() {
            self.selected = None;
            self.show_detail = false;
        }
        cx.notify();
    }

    fn selected_row(&self) -> Option<&ReviewRow> {
        let Stage::Review { review, .. } = &self.stage else {
            return None;
        };
        let id = self.selected?;
        review.rows.iter().find(|row| row.id == id)
    }
}

impl Shell {
    pub(super) fn subscribe_excel_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.subscriptions.push(cx.subscribe_in(
            &self.excel_import.kind,
            window,
            |shell, _, _: &SelectEvent<Vec<SharedString>>, _, cx| {
                shell.excel_import.error = None;
                cx.notify();
            },
        ));
        self.subscriptions.push(cx.subscribe_in(
            &self.excel_import.table,
            window,
            |shell, table, event: &TableEvent, window, cx| {
                if let TableEvent::ColumnWidthsChanged(widths) = event {
                    table.update(cx, |table, _| table.delegate_mut().remember_widths(widths));
                    return;
                }
                if shell.excel_import.is_busy()
                    || !matches!(shell.excel_import.stage, Stage::Review { .. })
                {
                    return;
                }
                let (TableEvent::SelectRow(index) | TableEvent::DoubleClickedRow(index)) = *event
                else {
                    return;
                };
                let id = table
                    .read(cx)
                    .delegate()
                    .rows
                    .get(index)
                    .map(|row| row.target);
                if shell.excel_import.selected != id {
                    if shell.excel_import.editor.is_some() {
                        let selected = shell.excel_import.selected;
                        table.update(cx, |table, cx| {
                            if let Some(index) = table
                                .delegate()
                                .rows
                                .iter()
                                .position(|row| Some(row.target) == selected)
                            {
                                table.set_selected_row(index, cx);
                            }
                        });
                        return;
                    }
                    shell.excel_import.selected = id;
                    shell.excel_import.detail_tab = DetailTab::Overview;
                    shell.excel_import.show_empty_fields = false;
                    shell
                        .excel_import
                        .detail_scroll
                        .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
                }
                let width = shell.available_workspace_width(window.viewport_size().width, cx);
                let rem = cx.theme().font_size;
                shell.excel_import.show_detail = id.is_some()
                    && (shell.excel_import.show_detail
                        || preview_max_width(width, rem) >= rem * PREVIEW_MIN_REM
                        || matches!(event, TableEvent::DoubleClickedRow(_)));
                cx.notify();
            },
        ));
    }

    pub(super) fn close_import_detail(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !(self.navigation.page() == Page::Settings
            && self.settings_tab == super::settings::SettingsTab::ExcelImport)
            || !self.excel_import.show_detail
        {
            return false;
        }
        self.excel_import.show_detail = false;
        self.excel_import.editor = None;
        self.excel_import
            .table
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
        true
    }

    fn open_import_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.excel_import.selected_row().is_none() {
            return;
        }
        self.excel_import.show_detail = true;
        self.excel_import
            .table
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    fn edit_import_cell(
        &mut self,
        address: CellAddress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scene = &mut self.excel_import;
        if scene.is_busy() || scene.editor.is_some() {
            return;
        }
        let Some(field) = scene
            .selected_row()
            .into_iter()
            .flat_map(|row| &row.details)
            .flat_map(|group| &group.fields)
            .find(|field| field.address.as_ref() == Some(&address))
        else {
            return;
        };
        let value = field.value.clone();
        let is_money = field.is_money;
        let (input, subscription) = if !field.options.is_empty() {
            let options = field
                .options
                .iter()
                .copied()
                .map(SharedString::from)
                .collect();
            let selected = field
                .options
                .iter()
                .position(|option| *option == value)
                .map(IndexPath::new);
            (
                CellInput::Choices(cx.new(|cx| SelectState::new(options, selected, window, cx))),
                None,
            )
        } else if value.contains('\n') {
            (
                CellInput::Multiline(
                    cx.new(|cx| TextareaState::new(window, cx).rows(3).default_value(value)),
                ),
                None,
            )
        } else {
            let input = cx.new(|cx| {
                if is_money {
                    super::forms::money_input(&value, window, cx)
                } else {
                    InputState::new(window, cx).default_value(value)
                }
            });
            let subscription = cx.subscribe_in(
                &input,
                window,
                |shell, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        shell.apply_import_cell(window, cx);
                    }
                },
            );
            (CellInput::SingleLine(input), Some(subscription))
        };
        input.focus(window, cx);
        scene.editor = Some(CellEditor {
            address,
            input,
            error: None,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn cancel_import_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.excel_import.is_busy() && self.excel_import.editor.take().is_some() {
            self.excel_import.detail_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn apply_import_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scene = &mut self.excel_import;
        if scene.is_busy() {
            return;
        }
        let (Stage::Review { input, .. }, Some(editor)) = (&scene.stage, &mut scene.editor) else {
            return;
        };
        let mut input = input.clone();
        let value = match &editor.input {
            CellInput::SingleLine(input) => input.read(cx).value(),
            CellInput::Multiline(input) => input.read(cx).value(),
            CellInput::Choices(input) => {
                input.read(cx).selected_value().cloned().unwrap_or_default()
            }
        };
        let address = editor.address.clone();
        editor.error = None;
        let store = self.local_store.clone();
        let ledger = store.is_none().then(|| self.ledger.clone());
        let sectors = self.settings.sectors.clone();
        scene.work = Work::CheckingEdit;
        self.run_job(
            move || {
                Arc::make_mut(&mut input)
                    .edit_cell(&address, &value)
                    .map_err(str::to_owned)?;
                let ledger = match (store, ledger) {
                    (Some(store), _) => store.load().map_err(|error| error.to_string())?,
                    (None, Some(ledger)) => ledger,
                    _ => unreachable!(),
                };
                let review = excel_import::review(&input, &ledger, &sectors);
                Ok::<_, String>((input, review))
            },
            |shell, result, window, cx| {
                let scene = &mut shell.excel_import;
                scene.work = Work::Idle;
                match result {
                    Ok((input, review)) => {
                        if scene.errors_only
                            && review
                                .rows
                                .iter()
                                .any(|row| Some(row.id) == scene.selected && row.issues.is_empty())
                        {
                            scene.errors_only = false;
                        }
                        scene.stage = Stage::Review {
                            input,
                            review: Arc::new(review),
                        };
                        scene.editor = None;
                        scene.error = None;
                        scene.refresh_table(cx);
                        scene.detail_focus.focus(window, cx);
                    }
                    Err(error) => {
                        if let Some(editor) = &mut scene.editor {
                            editor.error = Some(error);
                            editor.input.focus(window, cx);
                        }
                    }
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn choose_import_file(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.excel_import.is_busy() {
            return;
        }
        self.excel_import.work = Work::Prompting;
        cx.notify();
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn tệp Excel".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let result = choice.await;
            let _ = owner.update_in(cx, |shell, window, cx| {
                shell.excel_import.work = Work::Idle;
                match result {
                    Ok(Ok(Some(paths))) => shell.read_import_file(&paths, window, cx),
                    Ok(Ok(None)) => cx.notify(),
                    _ => {
                        shell.excel_import.error =
                            Some("Không mở được hộp chọn tệp. Hãy thử lại.".into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn read_import_file(
        &mut self,
        paths: &[std::path::PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.excel_import.is_busy() {
            return;
        }
        let [path] = paths else {
            self.excel_import.error = Some("Chọn một tệp Excel mỗi lần nhập.".into());
            cx.notify();
            return;
        };
        let kind = match &self.excel_import.stage {
            Stage::Review { input, .. } => input.kind,
            _ => self.excel_import.selected_kind(cx),
        };
        let path = path.clone();
        self.excel_import.work = Work::Reading(excel_import::filename(&path));
        self.excel_import.error = None;
        let store = self.local_store.clone();
        let ledger = store.is_none().then(|| self.ledger.clone());
        let sectors = self.settings.sectors.clone();
        self.run_job(
            move || {
                let input = excel_import::read_workbook(path, kind)?;
                let ledger = match (store, ledger) {
                    (Some(store), _) => store.load().map_err(|error| error.to_string())?,
                    (None, Some(ledger)) => ledger,
                    _ => unreachable!(),
                };
                let review = excel_import::review(&input, &ledger, &sectors);
                Ok::<_, String>((input, review))
            },
            |shell, result, window, cx| {
                let scene = &mut shell.excel_import;
                scene.reset(cx);
                match result {
                    Ok((input, review)) => {
                        scene.stage = Stage::Review {
                            input: Arc::new(input),
                            review: Arc::new(review),
                        };
                        scene.refresh_table(cx);
                        scene.table.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    Err(error) => scene.error = Some(error),
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn save_import_template(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.excel_import.is_busy() {
            return;
        }
        let kind = self.excel_import.selected_kind(cx);
        let choice = cx.prompt_for_new_path(Path::new("."), Some(kind.filename()));
        self.excel_import.work = Work::SavingTemplate;
        self.excel_import.error = None;
        cx.notify();
        cx.spawn_in(window, async move |owner, cx| {
            let result = choice.await;
            let _ = owner.update_in(cx, |shell, window, cx| match result {
                Ok(Ok(Some(path))) => shell.run_job(
                    move || {
                        let template = excel_import::template(kind)
                            .map_err(|_| "Không tạo được tệp mẫu Excel.".to_owned())?;
                        let confirmed_path = path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"));
                        let destination = if confirmed_path {
                            path
                        } else {
                            let mut with_extension = path.into_os_string();
                            with_extension.push(".xlsx");
                            std::path::PathBuf::from(with_extension)
                        };
                        let operation = || -> std::io::Result<()> {
                            let parent = destination
                                .parent()
                                .filter(|path| !path.as_os_str().is_empty())
                                .unwrap_or(Path::new("."));
                            let mut file = tempfile::NamedTempFile::new_in(parent)?;
                            file.write_all(&template)?;
                            // The picker confirmed only the original path.
                            if confirmed_path {
                                file.persist(destination).map_err(|error| error.error)?;
                            } else {
                                file.persist_noclobber(destination)
                                    .map_err(|error| error.error)?;
                            }
                            Ok(())
                        };
                        operation()
                            .map_err(|_| "Không lưu được tệp mẫu tại vị trí đã chọn.".to_owned())
                    },
                    |shell, result, window, cx| {
                        shell.excel_import.work = Work::Idle;
                        match result {
                            Ok(()) => window
                                .push_notification(Notification::success("Đã lưu mẫu Excel."), cx),
                            Err(error) => shell.excel_import.error = Some(error),
                        }
                    },
                    window,
                    cx,
                ),
                Ok(Ok(None)) => {
                    shell.excel_import.work = Work::Idle;
                    cx.notify();
                }
                _ => {
                    shell.excel_import.work = Work::Idle;
                    shell.excel_import.error =
                        Some("Không mở được hộp lưu tệp. Hãy thử lại.".into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn confirm_excel_import(&mut self, window: &Window, cx: &mut Context<Self>) {
        let scene = &mut self.excel_import;
        let Stage::Review { input, review } = &scene.stage else {
            return;
        };
        if scene.is_busy() || scene.editor.is_some() || !review.is_ready() {
            return;
        }
        let kind = input.kind;
        let filename = excel_import::filename(&input.path);
        let input = input.clone();
        let reviewed = review.clone();
        let store = self.local_store.clone();
        if store.is_none() && !self.demo {
            scene.error = Some("Mở kho dữ liệu trong Cài đặt → Lưu trữ trước khi nhập.".into());
            cx.notify();
            return;
        }
        let ledger = store.is_none().then(|| self.ledger.clone());
        let sectors = self.settings.sectors.clone();
        scene.work = Work::Saving;
        scene.error = None;
        self.run_job(
            move || match (store, ledger) {
                (Some(store), _) => store.commit_excel_import(&input, &reviewed, &sectors),
                (None, Some(mut ledger)) => {
                    let current = excel_import::review(&input, &ledger, &sectors);
                    if !current.same_records(&reviewed) {
                        return Ok(ImportCommit::Changed(current));
                    }
                    let rows = excel_import::append_records(current, &mut ledger, |_| Ok(()))?;
                    Ok(ImportCommit::Saved { ledger, rows })
                }
                _ => unreachable!(),
            },
            move |shell, result, window, cx| {
                let scene = &mut shell.excel_import;
                scene.work = Work::Idle;
                match result {
                    Ok(ImportCommit::Saved { ledger, rows }) => {
                        scene.stage = Stage::Saved {
                            kind,
                            filename,
                            rows,
                        };
                        scene.selected = None;
                        scene.show_detail = false;
                        scene.refresh_table(cx);
                        scene.table.read(cx).focus_handle(cx).focus(window, cx);
                        shell.ledger = ledger;
                        shell.refresh_lookups(cx);
                    }
                    Ok(ImportCommit::Changed(latest)) => {
                        let Stage::Review { review, .. } = &mut scene.stage else {
                            return;
                        };
                        *review = Arc::new(latest);
                        scene.error = Some(
                            "Kho dữ liệu đã thay đổi. Hãy rà soát lại trước khi xác nhận.".into(),
                        );
                        scene.refresh_table(cx);
                    }
                    Err(error) => scene.error = Some(format!("{error} Đã lưu 0 hồ sơ.")),
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    pub(super) fn render_excel_import(&self, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let scene = &self.excel_import;
        let contents = match &scene.stage {
            Stage::Choose => self.render_import_choice(cx),
            Stage::Review { input, review } => self.render_import_review(input, review, width, cx),
            Stage::Saved {
                kind,
                filename,
                rows,
            } => self.render_import_result(*kind, filename, rows, cx),
        };
        v_flex()
            .id("excel-import")
            .key_context("ExcelImport")
            .size_full()
            .min_h_0()
            .min_w_0()
            .on_action(
                cx.listener(|shell, _: &crate::OpenSelectedRecord, window, cx| {
                    shell.open_import_detail(window, cx)
                }),
            )
            .child(contents)
            .into_any_element()
    }

    fn render_import_choice(&self, cx: &Context<Self>) -> AnyElement {
        let scene = &self.excel_import;
        let busy = scene.is_busy();
        let layout = v_flex()
            .gap_3()
            .w_full()
            .max_w(rems(38.0))
            .min_w_0()
            .child("Loại nhập")
            .child(
                Select::new(&scene.kind)
                    .accessibility_label("Loại nhập")
                    .disabled(busy)
                    .w_full(),
            )
            .child(
                h_flex().child(
                    Button::new("excel-template")
                        .outline()
                        .icon(IconName::Download)
                        .label("Tải mẫu Excel…")
                        .disabled(busy)
                        .loading(scene.work == Work::SavingTemplate)
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.save_import_template(window, cx)
                        })),
                ),
            )
            .child(caption("Dòng 1 là tên cột. Bắt đầu điền từ dòng 2.", cx))
            .child(
                file_drop_zone("excel-drop", "Chọn một tệp .xlsx, tối đa 32 MB.", cx)
                    .test_support()
                    .on_drop(cx.listener(|shell, paths: &ExternalPaths, window, cx| {
                        shell.read_import_file(paths.paths(), window, cx)
                    }))
                    .child(h_flex().child(self.choose_import_button(
                        "excel-choose",
                        "Chọn tệp Excel…",
                        cx,
                    ))),
            );
        v_flex()
            .gap_3()
            .size_full()
            .min_h_0()
            .child(scene_body(&self.scroll, layout.child(self.import_status())))
            .into_any_element()
    }

    fn choose_import_button(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(label)
            .disabled(self.excel_import.is_busy() || self.excel_import.editor.is_some())
            .on_click(cx.listener(|shell, _, window, cx| shell.choose_import_file(window, cx)))
    }

    fn import_status(&self) -> impl IntoElement {
        let scene = &self.excel_import;
        v_flex()
            .gap_2()
            .when_some(scene.error.clone(), |view, error| {
                view.child(Alert::error("excel-error", error))
            })
            .when_some(
                match &scene.work {
                    Work::Reading(filename) => Some(filename.clone()),
                    _ => None,
                },
                |view, name| {
                    view.child(
                        h_flex()
                            .gap_2()
                            .child(Spinner::new())
                            .child(format!("Đang kiểm tra {name}")),
                    )
                },
            )
    }

    fn render_import_review(
        &self,
        input: &WorkbookInput,
        review: &Review,
        width: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let scene = &self.excel_import;
        let compact = width < cx.theme().font_size * 43.;
        let (total, valid) = (review.rows.len(), review.valid_count());
        let object = object_name(input.kind);
        let invalid = total - valid;
        let has_errors = !review.is_ready();
        let selected = scene.selected_row();
        let open = scene.show_detail && selected.is_some();
        let preview = selected.map(|row| {
            let body = v_flex()
                .gap_2()
                .p_3()
                .pr_0()
                .child(
                    h_flex().child(
                        scene_title(format!("Chi tiết dòng {}", row.row))
                            .id("excel-row-title")
                            .test_support()
                            .text_sm(),
                    ),
                )
                .when(input.kind.is_case(), |body| {
                    body.child(detail_tabs(scene, cx.weak_entity()))
                })
                .child(render_row_detail(row, scene, cx.weak_entity(), cx));
            self.lookup_preview_frame(
                "excel-row-preview",
                Button::new("excel-close-detail").on_click(cx.listener(|shell, _, window, cx| {
                    shell.close_import_detail(window, cx);
                })),
                scene_body(&scene.detail_scroll, body),
                cx,
            )
            .into_any_element()
        });
        let filter = |caption, errors_only| {
            Button::new(if errors_only {
                "excel-errors"
            } else {
                "excel-all"
            })
            .outline()
            .small()
            .tooltip(caption)
            .accessibility_label(caption)
            .when(compact, |button| {
                button.icon(if errors_only {
                    IconName::Info
                } else {
                    IconName::FileText
                })
            })
            .when(!compact, |button| button.label(caption))
            .selected(scene.errors_only == errors_only)
            .disabled(scene.is_busy() || scene.editor.is_some())
            .on_click(cx.listener(move |shell, _, _, cx| {
                shell.excel_import.errors_only = errors_only;
                shell.excel_import.refresh_table(cx);
            }))
        };
        let confirm_label = if scene.work == Work::Saving {
            "Đang nhập".to_owned()
        } else if has_errors {
            "Xác nhận nhập".to_owned()
        } else {
            format!("Xác nhận nhập {valid} {object}")
        };
        let confirm = Button::new("excel-confirm")
            .primary()
            .accessibility_label(confirm_label.clone())
            .tooltip(confirm_label.clone())
            .when(compact, |button| button.icon(IconName::Check))
            .when(!compact, |button| button.label(confirm_label))
            .disabled(has_errors || scene.is_busy() || scene.editor.is_some())
            .loading(scene.work == Work::Saving)
            .on_click(cx.listener(|shell, _, window, cx| shell.confirm_excel_import(window, cx)));
        let table = if scene.errors_only && invalid == 0 {
            v_flex()
                .flex_1()
                .child(caption("Các lỗi ở sheet phụ được liệt kê dưới đây.", cx))
                .into_any_element()
        } else {
            DataTable::new(&scene.table)
                .accessibility_label("Dữ liệu rà soát")
                .into_any_element()
        };
        v_flex()
            .gap_2()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(
                h_flex()
                    .gap_2()
                    .min_w_0()
                    .when(has_errors, |bar| {
                        bar.child(filter("Tất cả", false))
                            .child(filter("Có lỗi", true))
                    })
                    .child(
                        Button::new("excel-back")
                            .small()
                            .outline()
                            .accessibility_label("Đổi loại nhập")
                            .tooltip("Đổi loại nhập")
                            .when(compact, |button| button.icon(IconName::ArrowLeft))
                            .when(!compact, |button| button.label("Đổi loại nhập"))
                            .disabled(scene.is_busy() || scene.editor.is_some())
                            .on_click(cx.listener(|shell, _, _, cx| shell.excel_import.reset(cx))),
                    )
                    .child(if compact {
                        Button::new("excel-replace")
                            .small()
                            .icon(IconName::FolderOpen)
                            .tooltip("Chọn lại tệp…")
                            .accessibility_label("Chọn lại tệp…")
                            .disabled(scene.is_busy() || scene.editor.is_some())
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.choose_import_file(window, cx)
                            }))
                    } else {
                        self.choose_import_button("excel-replace", "Chọn lại tệp…", cx)
                            .small()
                    })
                    .when(selected.is_some() && !open, |bar| {
                        bar.child(
                            Button::new("excel-details")
                                .small()
                                .outline()
                                .accessibility_label("Xem nhanh")
                                .tooltip("Xem nhanh")
                                .when(compact, |button| button.icon(IconName::ChevronLeft))
                                .when(!compact, |button| button.label("Xem nhanh"))
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.open_import_detail(window, cx)
                                })),
                        )
                    })
                    .child(confirm.small()),
            )
            .child(Self::preview_workspace(
                Page::Settings,
                width,
                table,
                open,
                &scene.review_panes,
                preview.unwrap_or_else(|| div().into_any_element()),
                cx,
            ))
            .when(has_errors, |layout| {
                let first = review
                    .unlinked_issues
                    .first()
                    .or_else(|| selected.and_then(|row| row.issues.first()))
                    .or_else(|| review.rows.iter().find_map(|row| row.issues.first()));
                layout
                    .when_some(first, |layout, issue| {
                        layout.child(caption(
                            format!("{} · {}", issue.location(), issue.message),
                            cx,
                        ))
                    })
                    .when(!review.unlinked_issues.is_empty(), |layout| {
                        layout.child(
                            Button::new("excel-unlinked")
                                .outline()
                                .disabled(scene.is_busy() || scene.editor.is_some())
                                .label(format!(
                                    "Lỗi ở sheet phụ ({})…",
                                    review.unlinked_issues.len()
                                ))
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.show_unlinked_issues(window, cx)
                                })),
                        )
                    })
                    .child(caption("Sửa ô trong Excel, lưu tệp rồi chọn lại.", cx))
            })
            .into_any_element()
    }

    fn show_unlinked_issues(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::Review { review, .. } = &self.excel_import.stage else {
            return;
        };
        let review = review.clone();
        window.open_sheet(cx, move |sheet, window, cx| {
            let rem = cx.theme().font_size;
            sheet
                .title("Lỗi ở sheet phụ")
                .size(
                    (window.viewport_size().width - rem)
                        .min(rem * 30.0)
                        .max(rem),
                )
                .child(issue_list(&review.unlinked_issues, cx))
        });
    }

    fn render_import_result(
        &self,
        kind: ImportKind,
        _filename: &str,
        _rows: &[ImportedRow],
        cx: &Context<Self>,
    ) -> AnyElement {
        let destination = if kind.is_case() {
            Page::Cases
        } else {
            Page::Subjects
        };
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("excel-again")
                            .outline()
                            .label("Nhập tệp khác")
                            .on_click(cx.listener(|shell, _, _, cx| shell.excel_import.reset(cx))),
                    )
                    .child(
                        Button::new("excel-open-ledger")
                            .label(if kind.is_case() {
                                "Mở Sổ vụ việc"
                            } else {
                                "Mở Đối tượng"
                            })
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.request_leave(Some(destination), window, cx)
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().min_w_0().child(
                DataTable::new(&self.excel_import.table).accessibility_label("Hồ sơ đã nhập"),
            ))
            .into_any_element()
    }
}

fn object_name(kind: ImportKind) -> &'static str {
    if kind.is_case() {
        "vụ việc"
    } else {
        "đối tượng"
    }
}

fn issue_list(issues: &[Issue], cx: &gpui_kit::App) -> impl IntoElement {
    v_flex()
        .gap_2()
        .min_w_0()
        .children(issues.iter().enumerate().map(|(index, issue)| {
            div()
                .id(("excel-issue", index))
                .w_full()
                .whitespace_normal()
                .text_color(cx.theme().danger)
                .child(Label::new(format!("{} · {}", issue.location(), issue.message)).text_sm())
        }))
}

fn detail_tabs(scene: &ImportScene, owner: gpui_kit::WeakEntity<Shell>) -> TabBar {
    TabBar::new("excel-detail-tabs")
        .menu(true)
        .underline()
        .selected_index(scene.detail_tab as usize)
        .children(DetailTab::ALL.map(|tab| {
            Tab::new()
                .label(tab.label())
                .disabled(scene.editor.is_some() || scene.is_busy())
        }))
        .on_click(move |index, _, cx| {
            let _ = owner.update(cx, |shell, cx| {
                if shell.excel_import.is_busy() {
                    return;
                }
                shell.excel_import.detail_tab = DetailTab::ALL[*index];
                shell
                    .excel_import
                    .detail_scroll
                    .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
                cx.notify();
            });
        })
}

fn render_row_detail(
    row: &ReviewRow,
    scene: &ImportScene,
    owner: gpui_kit::WeakEntity<Shell>,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let groups: Vec<_> = row
        .details
        .iter()
        .filter(|group| group.tab == scene.detail_tab)
        .collect();
    let has_issue = |field: &DetailField| {
        field
            .address
            .as_ref()
            .is_some_and(|address| row.issues.iter().any(|issue| address.matches(issue)))
    };
    let is_hidden = |field: &DetailField| field.value.is_empty() && !has_issue(field);
    let empty = groups
        .iter()
        .flat_map(|group| &group.fields)
        .filter(|field| is_hidden(field))
        .count();
    v_flex()
        .id("excel-detail-fields")
        .track_focus(&scene.detail_focus)
        .w_full()
        .min_w_0()
        .gap_2()
        .when(!row.issues.is_empty(), |body| {
            body.child(issue_list(&row.issues, cx))
        })
        .when(groups.is_empty(), |body| {
            body.child(caption("Không có thông tin trong tệp.", cx))
        })
        .children(groups.into_iter().filter_map(|group| {
            let mut fields = group
                .fields
                .iter()
                .filter(|field| scene.show_empty_fields || !is_hidden(field))
                .peekable();
            fields.peek()?;
            let rows =
                v_flex()
                    .min_w_0()
                    .children(fields.enumerate().map(|(index, field)| {
                        render_detail_field(field, index, scene, owner.clone(), cx)
                    }));
            Some(
                div()
                    .id(group.id.to_string())
                    .min_w_0()
                    .child(if group.id == row.id {
                        rows.into_any_element()
                    } else {
                        section(group.title.clone(), rows).into_any_element()
                    }),
            )
        }))
        .when(empty > 0, |body| {
            body.child(
                Button::new("excel-empty-fields")
                    .ghost()
                    .small()
                    .self_start()
                    .label(if scene.show_empty_fields {
                        format!("Ẩn {empty} trường trống")
                    } else {
                        format!("Hiện {empty} trường trống")
                    })
                    .disabled(scene.editor.is_some() || scene.is_busy())
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |shell, cx| {
                            shell.excel_import.show_empty_fields =
                                !shell.excel_import.show_empty_fields;
                            cx.notify();
                        });
                    }),
            )
        })
}

fn render_detail_field(
    field: &DetailField,
    index: usize,
    scene: &ImportScene,
    owner: gpui_kit::WeakEntity<Shell>,
    cx: &gpui_kit::App,
) -> AnyElement {
    let key = field
        .address
        .as_ref()
        .map_or_else(|| format!("resolved-{index}"), CellAddress::location);
    let value = if field.value.is_empty() {
        "—"
    } else {
        &field.value
    };
    let editable = !scene.is_busy() && scene.editor.is_none();
    let row = h_flex()
        .id(key)
        .test_support()
        .min_w_0()
        .items_start()
        .gap_2()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .w(rems(8.0))
                .max_w(relative(0.4))
                .flex_none()
                .whitespace_normal()
                .child(caption(short_detail_label(&field.name).to_owned(), cx)),
        );
    if let Some(editor) = scene
        .editor
        .as_ref()
        .filter(|editor| field.address.as_ref() == Some(&editor.address))
    {
        let busy = scene.is_busy();
        let input = match &editor.input {
            CellInput::Multiline(input) => Textarea::new(input)
                .accessibility_id("excel-cell-input")
                .aria_label(field.name.clone())
                .disabled(busy)
                .into_any_element(),
            CellInput::SingleLine(input) => Input::new(input)
                .small()
                .accessibility_id("excel-cell-input")
                .aria_label(field.name.clone())
                .disabled(busy)
                .into_any_element(),
            CellInput::Choices(input) => Select::new(input)
                .id("excel-cell-choice")
                .small()
                .accessibility_label(field.name.clone())
                .cleanable(true)
                .disabled(busy)
                .w_full()
                .into_any_element(),
        };
        let cancel_owner = owner.clone();
        return row
            .child(
                v_flex()
                    .id("excel-cell-editor")
                    .key_context("ExcelCellEditor")
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .on_action({
                        let owner = owner.clone();
                        move |_: &crate::CancelExcelCellEdit, window, cx| {
                            let _ =
                                owner.update(cx, |shell, cx| shell.cancel_import_cell(window, cx));
                        }
                    })
                    .child(input)
                    .child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                Button::new("excel-apply-cell")
                                    .primary()
                                    .small()
                                    .label("Áp dụng")
                                    .disabled(busy)
                                    .loading(busy)
                                    .on_click(move |_, window, cx| {
                                        let _ = owner.update(cx, |shell, cx| {
                                            shell.apply_import_cell(window, cx)
                                        });
                                    }),
                            )
                            .child(
                                Button::new("excel-cancel-cell")
                                    .ghost()
                                    .small()
                                    .label("Hủy")
                                    .disabled(busy)
                                    .on_click(move |_, window, cx| {
                                        let _ = cancel_owner.update(cx, |shell, cx| {
                                            shell.cancel_import_cell(window, cx)
                                        });
                                    }),
                            ),
                    )
                    .when_some(editor.error.clone(), |row, error| {
                        row.child(div().text_sm().text_color(cx.theme().danger).child(error))
                    }),
            )
            .into_any_element();
    }
    row.child(
        div().flex_1().min_w_0().child(
            Label::new(value.to_owned())
                .id("excel-field-value")
                .whitespace_normal()
                .text_sm(),
        ),
    )
    .when_some(field.address.clone(), |row, address| {
        let edit_owner = owner.clone();
        let edit_address = address.clone();
        row.on_click(move |event, window, cx| {
            if editable && event.standard_click() && event.click_count() == 2 {
                let _ = edit_owner.update(cx, |shell, cx| {
                    shell.edit_import_cell(edit_address.clone(), window, cx)
                });
            }
        })
        .child(
            Button::new("excel-edit-cell")
                .ghost()
                .xsmall()
                .icon(IconName::Pencil)
                .disabled(!editable)
                .accessibility_label(format!("Sửa {}", field.name))
                .tooltip(format!("Sửa {}", field.name))
                .on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |shell, cx| {
                        shell.edit_import_cell(address.clone(), window, cx)
                    });
                }),
        )
    })
    .into_any_element()
}

fn short_detail_label(label: &str) -> &str {
    match label {
        "Địa chỉ thường trú" => "HKTT",
        "Địa chỉ cư trú" => "Nơi cư trú",
        "Số điện thoại" => "SĐT",
        "Mã số doanh nghiệp" => "Mã số DN",
        "Số GCN đăng ký kinh doanh" => "Số GCN ĐKKD",
        _ => label,
    }
}

impl ImportScene {
    pub(super) fn status_summary(&self) -> String {
        if let Some(error) = &self.error {
            return error.to_string();
        }
        match &self.work {
            Work::Reading(name) => return format!("Đang kiểm tra {name}…"),
            Work::Saving => return "Đang nhập dữ liệu…".into(),
            Work::SavingTemplate => return "Đang lưu mẫu Excel…".into(),
            _ => {}
        }
        match &self.stage {
            Stage::Choose => "Chờ chọn tệp Excel".into(),
            Stage::Review { input, review } => format!(
                "{} · {} dòng · {} hợp lệ · {} lỗi",
                excel_import::filename(&input.path),
                review.rows.len(),
                review.valid_count(),
                review.rows.len() - review.valid_count()
            ),
            Stage::Saved { filename, rows, .. } => {
                format!("{filename} · {} hồ sơ đã tạo", rows.len())
            }
        }
    }
}
