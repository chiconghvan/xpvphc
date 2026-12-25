mod case_detail;
mod catalog;
mod dashboard;
mod excel_import;
mod files;
mod forms;
pub mod navigation;
mod numbered_documents;
mod record;
pub mod settings;
mod subjects;
mod table;
pub mod theme;
mod trash;
pub(crate) mod widgets;

use crate::domain::{Id, Ledger, MeasureGroup, lookup_key, money};
use crate::store::LocalStore;
use crate::{GoBack, HideLookupPreview, OpenSelectedRecord, ShowLookupPreview};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme, Disableable, FocusTrapElement, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::{DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    h_flex,
    popover::Popover,
    resizable::{ResizableState, h_resizable, resizable_panel},
    scroll::{ScrollableElement, Scrollbar},
    select::{Select, SelectEvent, SelectItem, SelectState},
    sidebar::{Sidebar, SidebarItem, SidebarMenu, SidebarMenuItem, SidebarToggleButton},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, Focusable, FontWeight, MouseButton, Pixels,
    ScrollHandle, SharedString, Subscription, TestSupportExt, Window, div, px, rems,
};
use navigation::{CaseTab, Child, Navigation, Page};
use std::sync::Arc;
use table::{Header, LedgerTable, Row};
use widgets::{caption, details, placeholder, scene_header};

const CASE_COLS: &[Header] = &[
    Header("ordinal", "STT", 4.0, true),
    Header("code", "Mã vụ việc", 10.0, false),
    Header("name", "Tên vụ việc", 13.0, false),
    Header("party", "Đối tượng", 14.0, false),
    Header("period", "Ngày vi phạm", 12.0, false),
    Header("fine", "Tiền phạt", 8.0, true),
    Header("outcome", "Kết quả xử lý", 11.0, false),
];
const SUBJECT_COLS: &[Header] = &[
    Header("ordinal", "STT", 4.0, true),
    Header("code", "Mã đối tượng", 10.0, false),
    Header("name", "Tên đối tượng", 16.0, false),
    Header("kind", "Loại", 7.0, false),
    Header("identity", "Số định danh", 10.0, false),
    Header("address", "Địa bàn", 13.0, false),
    Header("cases", "Số vụ", 5.0, true),
];
const MEASURE_COLS: &[Header] = &[
    Header("ordinal", "STT", 4.0, true),
    Header("case_code", "Mã vụ việc", 10.0, false),
    Header("case_name", "Tên vụ việc", 14.0, false),
    Header("subject_code", "Mã đối tượng", 10.0, false),
    Header("decision", "Quyết định nguồn", 13.0, false),
    Header("party", "Đối tượng", 15.0, false),
    Header("measure", "Biện pháp", 20.0, false),
    Header("group", "Nhóm", 12.0, false),
];

const ICON_RAIL_WIDTH: Pixels = px(48.0);
const LIST_MIN_REM: f32 = 27.0;
const PREVIEW_MIN_REM: f32 = 17.0;

fn compact_sidebar(width: Pixels, rem: Pixels) -> bool {
    width < rem * 47.0
}

fn workspace_width(width: Pixels, rem: Pixels) -> Pixels {
    let reserved = if compact_sidebar(width, rem) {
        ICON_RAIL_WIDTH + rem
    } else {
        rem * 16.0
    };
    (width - reserved).max(px(0.0))
}

fn sidebar_panel_width(state: &ResizableState, rem: Pixels) -> Pixels {
    state.sizes().first().copied().unwrap_or(rem * 14.0)
}

fn preview_max_width(workspace: Pixels, rem: Pixels) -> Pixels {
    (workspace - rem * (LIST_MIN_REM + 1.0)).min(rem * 28.0)
}

type SelectEntity = Entity<SelectState<Vec<SharedString>>>;

#[derive(Clone)]
struct CasePickerOption {
    id: Id,
    title: SharedString,
    search_key: String,
}

impl SelectItem for CasePickerOption {
    type Value = Id;

    fn title(&self) -> SharedString {
        self.title.clone()
    }
    fn value(&self) -> &Id {
        &self.id
    }
    fn matches(&self, query: &str) -> bool {
        self.search_key.contains(&lookup_key(query))
    }
}

#[derive(Clone)]
struct SubjectPickerOption {
    id: Id,
    title: SharedString,
    search_key: String,
}

impl SelectItem for SubjectPickerOption {
    type Value = Id;

    fn title(&self) -> SharedString {
        self.title.clone()
    }
    fn value(&self) -> &Id {
        &self.id
    }
    fn matches(&self, query: &str) -> bool {
        self.search_key.contains(&lookup_key(query))
    }
}

fn case_picker_options(ledger: &Ledger) -> Vec<CasePickerOption> {
    ledger
        .cases
        .iter()
        .filter(|case| !case.trashed)
        .map(|case| {
            let subject_terms = case
                .parties
                .iter()
                .filter_map(|party| ledger.subject(party.id))
                .map(|subject| {
                    format!(
                        "{} {} {}",
                        subject.code,
                        subject.name(),
                        subject.displayed_id()
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            let title = format!("{} · {} · {}", case.code, case.name, case.party_names());
            CasePickerOption {
                id: case.id,
                search_key: lookup_key(&format!("{title} {subject_terms}")),
                title: title.into(),
            }
        })
        .collect()
}

fn subject_picker_options(ledger: &Ledger) -> Vec<SubjectPickerOption> {
    ledger
        .subjects
        .iter()
        .map(|subject| {
            let title = format!(
                "{} · {} · {}",
                subject.code,
                subject.name(),
                subject.kind().label()
            );
            SubjectPickerOption {
                id: subject.id,
                search_key: lookup_key(&format!("{title} {}", subject.displayed_id())),
                title: title.into(),
            }
        })
        .collect()
}

struct Lookup {
    search: Entity<InputState>,
    filter: SelectEntity,
    table: Entity<TableState<LedgerTable>>,
}

pub struct Shell {
    ledger: Ledger,
    local_store: Option<LocalStore>,
    settings: settings::AppSettings,
    settings_tab: settings::SettingsTab,
    case_outcome_filter: Option<crate::domain::CaseOutcomeKind>,
    dashboard_period: usize,
    dashboard_quarters: bool,
    dashboard_cache: dashboard::DashboardCache,
    dashboard_sector: Option<String>,
    database_path_input: Entity<InputState>,
    storage_directory_input: Entity<InputState>,
    catalogs: catalog::Catalogs,
    excel_import: excel_import::ImportScene,
    ledger_generation: u64,
    record: Option<record::RecordDraft>,
    document_draft: Option<case_detail::DocumentDraft>,
    document_focus: Option<(Id, FocusHandle)>,
    opened_files: Option<Arc<tempfile::TempDir>>,
    deleting_file: Option<files::FileTarget>,
    numbering: Option<numbered_documents::NumberingDraft>,
    numbered_documents: numbered_documents::NumberedDocuments,
    subject_draft: Option<subjects::SubjectDraft>,
    subject_file_busy: Option<Id>,
    subject_file_error: Option<(Id, SharedString)>,
    navigation: Navigation,
    selected_case: Option<Id>,
    selected_trash: Option<Id>,
    selected_subject: Option<Id>,
    case_preview_open: bool,
    trash_preview_open: bool,
    subject_preview_open: bool,
    case_panes: Entity<ResizableState>,
    trash_panes: Entity<ResizableState>,
    subject_panes: Entity<ResizableState>,
    sidebar_panes: Entity<ResizableState>,
    sidebar_collapsed: Option<bool>,
    sidebar_toggle_focus: FocusHandle,
    sidebar_overlay_focus: FocusHandle,
    cases: Lookup,
    trash: Lookup,
    file_cleanup_pending: bool,
    trash_purge_busy: Option<Id>,
    subjects: Lookup,
    measures: Lookup,
    back_focus: Vec<FocusHandle>,
    draft_baselines: Vec<Option<Vec<String>>>,
    preview_focus: FocusHandle,
    record_focus: FocusHandle,
    add_subject_focus: FocusHandle,
    content_focus: FocusHandle,
    scroll: ScrollHandle,
    demo: bool,
    banner: Option<SharedString>,
    subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(ledger: Ledger, demo: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::configured(
            ledger,
            demo,
            None,
            settings::AppSettings::load(),
            window,
            cx,
        )
    }

    pub fn configured(
        ledger: Ledger,
        demo: bool,
        local_store: Option<LocalStore>,
        settings: settings::AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let weak = cx.weak_entity();
        let lookup = |page: Page,
                      titles: &'static [Header],
                      search_hint,
                      filters: Vec<SharedString>,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
            let owner = weak.clone();
            let table = cx.new(|cx| {
                let mut delegate = LedgerTable::new(titles);
                if matches!(page, Page::Cases | Page::Subjects | Page::Trash) {
                    delegate.on_click_row(move |cx| {
                        let _ = owner.update(cx, |shell, cx| {
                            let preview = match page {
                                Page::Cases => &mut shell.case_preview_open,
                                Page::Trash => &mut shell.trash_preview_open,
                                _ => &mut shell.subject_preview_open,
                            };
                            if !*preview {
                                *preview = true;
                                cx.notify();
                            }
                        });
                    });
                }
                TableState::new(delegate, window, cx).row_selectable(true)
            });
            let search = cx.new(|cx| InputState::new(window, cx).placeholder(search_hint));
            let filter =
                cx.new(|cx| SelectState::new(filters, Some(IndexPath::new(0)), window, cx));
            Lookup {
                search,
                filter,
                table,
            }
        };
        let cases = lookup(
            Page::Cases,
            CASE_COLS,
            "Tìm mã/tên vụ việc, số biên bản, số quyết định hoặc đối tượng",
            std::iter::once("Tất cả lĩnh vực".to_owned())
                .chain(settings.sectors.iter().cloned())
                .map(Into::into)
                .collect(),
            window,
            cx,
        );
        let trash = lookup(
            Page::Trash,
            CASE_COLS,
            "Tìm mã/tên vụ việc, số biên bản, số quyết định hoặc đối tượng",
            std::iter::once("Tất cả lĩnh vực".to_owned())
                .chain(settings.sectors.iter().cloned())
                .map(Into::into)
                .collect(),
            window,
            cx,
        );
        let subjects = lookup(
            Page::Subjects,
            SUBJECT_COLS,
            "Tìm tên, số định danh hoặc địa chỉ",
            ["Tất cả loại", "Cá nhân", "Tổ chức"]
                .into_iter()
                .map(Into::into)
                .collect(),
            window,
            cx,
        );
        let measures = lookup(
            Page::Measures,
            MEASURE_COLS,
            "Tìm đối tượng hoặc biện pháp",
            std::iter::once("Tất cả nhóm")
                .chain(MeasureGroup::ALL.map(MeasureGroup::label))
                .map(Into::into)
                .collect(),
            window,
            cx,
        );

        let catalogs = catalog::Catalogs::new(window, cx);
        let database_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(settings.database_path().to_string_lossy().into_owned())
        });
        let storage_directory_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(settings.storage_directory.to_string_lossy().into_owned())
        });
        let rem = cx.theme().font_size;
        let docked = preview_max_width(workspace_width(window.viewport_size().width, rem), rem)
            >= rem * PREVIEW_MIN_REM;
        let mut shell = Self {
            selected_case: ledger
                .cases
                .iter()
                .find(|case| !case.trashed)
                .map(|case| case.id),
            selected_trash: ledger
                .cases
                .iter()
                .find(|case| case.trashed)
                .map(|case| case.id),
            trash_preview_open: docked && ledger.cases.iter().any(|case| case.trashed),
            trash_panes: cx.new(|_| ResizableState::default()),
            trash_purge_busy: None,
            file_cleanup_pending: local_store
                .as_ref()
                .is_some_and(|store| store.retry_case_file_cleanup().is_err()),
            trash,
            selected_subject: ledger.subjects.first().map(|subject| subject.id),
            case_preview_open: docked && !ledger.cases.is_empty(),
            subject_preview_open: docked && !ledger.subjects.is_empty(),
            case_panes: cx.new(|_| ResizableState::default()),
            subject_panes: cx.new(|_| ResizableState::default()),
            sidebar_panes: cx.new(|_| ResizableState::default()),
            sidebar_collapsed: None,
            sidebar_toggle_focus: cx.focus_handle().tab_stop(true),
            sidebar_overlay_focus: cx.focus_handle(),
            ledger,
            local_store,
            settings,
            settings_tab: settings::SettingsTab::Storage,
            case_outcome_filter: None,
            dashboard_period: 1,
            dashboard_quarters: false,
            dashboard_cache: std::cell::RefCell::new(None),
            dashboard_sector: None,
            database_path_input,
            storage_directory_input,
            catalogs,
            excel_import: excel_import::ImportScene::new(window, cx),
            ledger_generation: 0,
            record: None,
            document_draft: None,
            document_focus: None,
            opened_files: None,
            deleting_file: None,
            numbering: None,
            numbered_documents: numbered_documents::NumberedDocuments::new(window, cx),
            subject_draft: None,
            subject_file_busy: None,
            subject_file_error: None,
            navigation: Navigation::default(),
            cases,
            subjects,
            measures,
            demo,
            banner: None,
            back_focus: Vec::new(),
            draft_baselines: Vec::new(),
            content_focus: cx.focus_handle(),
            preview_focus: cx.focus_handle().tab_stop(true),
            record_focus: cx.focus_handle().tab_stop(true),
            add_subject_focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            subscriptions: Vec::new(),
        };
        shell.subscribe(window, cx);
        shell.reload_numbered_documents(None, cx);
        for page in [Page::Cases, Page::Subjects, Page::Measures, Page::Trash] {
            shell.refresh_table(page, cx);
        }
        shell
    }

    fn subscribe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.subscribe_numbered_documents(window, cx);
        for page in [Page::Cases, Page::Subjects, Page::Measures, Page::Trash] {
            let lookup = self.lookup(page);
            self.subscriptions.push(cx.subscribe_in(
                &lookup.search,
                window,
                move |shell, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        shell.refresh_table(page, cx);
                    }
                },
            ));
            let filter = self.lookup(page).filter.clone();
            self.subscriptions.push(cx.subscribe_in(
                &filter,
                window,
                move |shell, _, _: &SelectEvent<Vec<SharedString>>, _, cx| {
                    shell.refresh_table(page, cx);
                },
            ));
        }
        for page in [Page::Cases, Page::Subjects, Page::Measures, Page::Trash] {
            let table = self.lookup(page).table.clone();
            self.subscriptions.push(cx.subscribe_in(
                &table,
                window,
                move |shell, state, event: &TableEvent, window, cx| {
                    if let TableEvent::ColumnWidthsChanged(widths) = event {
                        state.update(cx, |table, _| table.delegate_mut().remember_widths(widths));
                        return;
                    }
                    let index = match event {
                        TableEvent::SelectRow(index) | TableEvent::DoubleClickedRow(index) => {
                            *index
                        }
                        _ => return,
                    };
                    let Some(id) = state
                        .read(cx)
                        .delegate()
                        .rows
                        .get(index)
                        .map(|row| row.target)
                    else {
                        return;
                    };
                    match page {
                        Page::Cases if shell.selected_case != Some(id) => {
                            shell.selected_case = Some(id);
                            shell.case_preview_open = true;
                        }
                        Page::Trash if shell.selected_trash != Some(id) => {
                            shell.selected_trash = Some(id);
                            shell.trash_preview_open = true;
                        }
                        Page::Subjects if shell.selected_subject != Some(id) => {
                            shell.selected_subject = Some(id);
                            shell.subject_preview_open = true;
                        }
                        _ => {}
                    }
                    if matches!(event, TableEvent::DoubleClickedRow(_)) {
                        shell.activate_row(page, id, window, cx);
                    }
                    cx.notify();
                },
            ));
        }
        self.subscribe_excel_import(window, cx);
        self.subscriptions
            .push(cx.observe_window_bounds(window, |shell, window, cx| {
                if let gpui_kit::WindowBounds::Windowed(bounds) = window.window_bounds()
                    && shell.settings.remember_window_size(
                        bounds.size.width.as_f32(),
                        bounds.size.height.as_f32(),
                    )
                {
                    let _ = shell.settings.save();
                }
                cx.notify();
            }));
    }

    fn lookup(&self, page: Page) -> &Lookup {
        match page {
            Page::Cases => &self.cases,
            Page::Trash => &self.trash,
            Page::Subjects => &self.subjects,
            Page::Measures => &self.measures,
            _ => unreachable!("only the three lookup pages have a table"),
        }
    }

    fn refresh_table(&mut self, page: Page, cx: &mut Context<Self>) {
        let lookup = self.lookup(page);
        let query = lookup_key(lookup.search.read(cx).value().as_ref());
        let filter = lookup
            .filter
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row);
        let table = lookup.table.clone();
        let rows = self.table_rows(page, filter, &query);
        if page == Page::Cases
            && !rows
                .iter()
                .any(|row| Some(row.target) == self.selected_case)
        {
            self.selected_case = rows.first().map(|row| row.target);
        }
        if page == Page::Subjects
            && !rows
                .iter()
                .any(|row| Some(row.target) == self.selected_subject)
        {
            self.selected_subject = rows.first().map(|row| row.target);
        }
        if page == Page::Trash
            && !rows
                .iter()
                .any(|row| Some(row.target) == self.selected_trash)
        {
            self.selected_trash = rows.first().map(|row| row.target);
        }
        let selected = match page {
            Page::Trash => self.selected_trash,
            Page::Subjects => self.selected_subject,
            _ => self.selected_case,
        };
        table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            if matches!(page, Page::Cases | Page::Subjects | Page::Trash) {
                let target = selected;
                let selected_index = table
                    .delegate()
                    .rows
                    .iter()
                    .position(|row| Some(row.target) == target);
                if let Some(index) = selected_index {
                    table.set_selected_row(index, cx);
                } else {
                    table.clear_selection(cx);
                }
            }
        });
        cx.notify();
    }

    fn table_rows(&self, page: Page, filter: usize, query: &str) -> Vec<Row> {
        let matches = |terms: &str| lookup_key(terms).contains(query);
        let row = |target: Id, key: String, cells: Vec<String>| Row {
            target,
            key: key.into(),
            cells: cells.into_iter().map(Into::into).collect(),
        };
        match page {
            Page::Cases | Page::Trash => self
                .ledger
                .cases
                .iter()
                .filter(|case| {
                    case.trashed == (page == Page::Trash)
                        && (page != Page::Cases
                            || self
                                .case_outcome_filter
                                .is_none_or(|kind| match &case.outcome {
                                    crate::domain::Outcome::Sanctioned(_) => {
                                        kind == crate::domain::CaseOutcomeKind::Sanctioned
                                    }
                                    crate::domain::Outcome::Other { kind: actual, .. } => {
                                        kind == *actual
                                    }
                                }))
                        && (filter == 0
                            || self
                                .settings
                                .sectors
                                .get(filter - 1)
                                .is_some_and(|sector| sector == &case.sector))
                        && matches(&format!(
                            "{} {} {} {} {} {}",
                            case.code,
                            case.display_name(),
                            case.party_names(),
                            case.behavior,
                            case.minutes.as_ref().map_or("", |minutes| &minutes.number),
                            case.decision().map_or("", |decision| &decision.number)
                        ))
                })
                .enumerate()
                .map(|(index, case)| {
                    row(
                        case.id,
                        case.code.clone(),
                        vec![
                            (index + 1).to_string(),
                            case.code.clone(),
                            case.display_name().to_owned(),
                            case.party_names(),
                            case.period.display(),
                            if case.fine() == 0 {
                                "—".into()
                            } else {
                                format!("{} ₫", money(case.fine()))
                            },
                            if case.parties.is_empty() {
                                "Chưa hoàn thiện".into()
                            } else {
                                case.outcome.label().into()
                            },
                        ],
                    )
                })
                .collect(),
            Page::Subjects => self
                .ledger
                .subjects
                .iter()
                .filter(|subject| {
                    (filter == 0 || subject.kind().label() == ["", "Cá nhân", "Tổ chức"][filter])
                        && matches(&format!(
                            "{} {} {} {}",
                            subject.code,
                            subject.name(),
                            subject.address(),
                            subject.displayed_id()
                        ))
                })
                .enumerate()
                .map(|(index, subject)| {
                    row(
                        subject.id,
                        subject.code.clone(),
                        vec![
                            (index + 1).to_string(),
                            subject.code.clone(),
                            subject.name().into(),
                            subject.kind().label().into(),
                            subject.displayed_id(),
                            subject.address().into(),
                            self.ledger.subject_cases(subject.id).count().to_string(),
                        ],
                    )
                })
                .collect(),
            Page::Measures => {
                let mut rows = Vec::new();
                for case in &self.ledger.cases {
                    let Some(decision) = case.decision() else {
                        continue;
                    };
                    for (index, measure) in decision.measures.iter().enumerate() {
                        if filter != 0 && MeasureGroup::ALL[filter - 1] != measure.group {
                            continue;
                        }
                        for subject in &case.parties {
                            if matches(&format!(
                                "{} {} {} {} {} {}",
                                case.code,
                                case.display_name(),
                                subject.subject_code,
                                subject.name,
                                decision.number,
                                measure.name
                            )) {
                                rows.push(row(
                                    case.id,
                                    format!("{}-{}-{index}", case.code, subject.subject_code),
                                    vec![
                                        (rows.len() + 1).to_string(),
                                        case.code.clone(),
                                        case.display_name().to_owned(),
                                        subject.subject_code.clone(),
                                        decision.number.clone(),
                                        subject.name.clone(),
                                        measure.name.clone(),
                                        measure.group.label().into(),
                                    ],
                                ));
                            }
                        }
                    }
                }
                rows
            }
            _ => Vec::new(),
        }
    }

    fn activate_row(&mut self, page: Page, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        match page {
            Page::Cases | Page::Trash => self.open(Child::Case(id, CaseTab::Overview), window, cx),
            Page::Subjects => self.open(Child::Subject(id), window, cx),
            Page::Measures => self.open(Child::Case(id, CaseTab::Decision), window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn refresh_lookups(&mut self, cx: &mut Context<Self>) {
        self.dashboard_cache.borrow_mut().take();
        for page in [Page::Cases, Page::Subjects, Page::Measures, Page::Trash] {
            self.refresh_table(page, cx);
        }
    }

    fn show_error(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.banner = Some(text.into());
        self.scroll_to_top(window, cx);
    }

    fn run_job<T: Send + 'static>(
        &self,
        run: impl FnOnce() -> T + Send + 'static,
        finish: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let generation = self.ledger_generation;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async move { run() }).await;
            this.update_in(cx, |shell, window, cx| {
                if shell.ledger_generation == generation {
                    finish(shell, result, window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open(&mut self, child: Child, window: &mut Window, cx: &mut Context<Self>) {
        match child {
            Child::Record => {
                let selected = match self.navigation.child() {
                    Some(Child::Subject(id)) => Some(id),
                    _ => None,
                };
                self.record = Some(record::RecordDraft::new(
                    &self.ledger,
                    selected,
                    self.demo,
                    &self.settings.sectors,
                    window,
                    cx,
                ));
            }
            Child::EditCase(id) => {
                if self.ledger.case(id).is_none_or(|case| case.trashed) {
                    return;
                }
                if let Some(case) = self.ledger.case(id).cloned() {
                    self.record = Some(record::RecordDraft::from_case(
                        &self.ledger,
                        &case,
                        self.demo,
                        &self.settings.sectors,
                        window,
                        cx,
                    ));
                }
            }
            Child::AddSubject => {
                self.subject_draft = Some(subjects::SubjectDraft::new(&self.ledger, window, cx))
            }
            Child::EditSubject(id) => {
                let subject = self.ledger.subject(id).cloned();
                self.subject_draft = subject.as_ref().map(|subject| {
                    subjects::SubjectDraft::from_subject(&self.ledger, subject, window, cx)
                });
            }
            _ => {}
        }

        let exists = match child {
            Child::Case(id, _) => self.ledger.case(id).is_some(),
            Child::EditCase(id) => self.ledger.case(id).is_some(),
            Child::Subject(id) => self.ledger.subject(id).is_some(),
            _ => true,
        };
        if !exists {
            self.banner = Some("Hồ sơ nguồn không còn trong sổ.".into());
            cx.notify();
            return;
        }
        self.back_focus.push(
            window
                .focused(cx)
                .unwrap_or_else(|| self.content_focus.clone()),
        );
        self.draft_baselines.push(self.form_snapshot(child, cx));
        self.navigation.open(child);
        self.banner = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.content_focus.focus(window, cx);
        if let Child::EditCase(_) = child
            && let Some(draft) = &self.record
        {
            draft.focus_name(window, cx);
        }
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form_busy() {
            return;
        }

        if let Some(closed) = self.navigation.back() {
            self.draft_baselines.pop();
            match closed {
                Child::Record | Child::EditCase(_) => self.record = None,
                Child::AddSubject | Child::EditSubject(_) => self.subject_draft = None,
                Child::NumberDocument | Child::EditNumberedDocument => self.numbering = None,
                _ => {}
            }
            self.banner = None;
            self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            if let Some(focus) = self.back_focus.pop() {
                focus.focus(window, cx);
            }
            cx.notify();
        }
    }

    fn form_snapshot(&self, child: Child, cx: &gpui_kit::App) -> Option<Vec<String>> {
        match child {
            Child::Record | Child::EditCase(_) => {
                self.record.as_ref().map(|draft| draft.snapshot(cx))
            }
            Child::AddSubject | Child::EditSubject(_) => {
                self.subject_draft.as_ref().map(|draft| draft.snapshot(cx))
            }
            Child::NumberDocument | Child::EditNumberedDocument => {
                self.numbering.as_ref().map(|draft| draft.snapshot(cx))
            }
            _ => None,
        }
    }

    fn leave(&mut self, page: Option<Page>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = page else {
            self.back(window, cx);
            return;
        };
        if self.sidebar_overlay_open(window, cx) {
            self.sidebar_collapsed = None;
        }
        self.navigation.select(page);
        self.numbering = None;
        if matches!(page, Page::NumberedDocuments | Page::Trash) {
            self.reload_numbered_documents(None, cx);
        } else if page == Page::Settings
            && self.settings_tab == settings::SettingsTab::DocumentBooks
        {
            self.reload_document_books(cx);
            self.refresh_catalogs(cx);
        }
        self.back_focus.clear();
        self.draft_baselines.clear();
        self.record = None;
        self.subject_draft = None;
        self.banner = None;
        self.scroll_to_top(window, cx);
    }

    fn request_leave(&mut self, page: Option<Page>, window: &mut Window, cx: &mut Context<Self>) {
        if self.form_busy() {
            return;
        }
        if page.is_none() && self.close_import_detail(window, cx) {
            return;
        }
        let changed = self
            .navigation
            .children()
            .iter()
            .zip(&self.draft_baselines)
            .rev()
            .take(if page.is_some() { usize::MAX } else { 1 })
            .any(|(child, baseline)| self.form_snapshot(*child, cx) != *baseline);
        if !changed {
            self.leave(page, window, cx);
            return;
        }
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog.title("Bỏ thay đổi chưa lưu?").footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("keep-editing")
                            .outline()
                            .label("Tiếp tục nhập")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("discard-form")
                            .danger()
                            .label("Bỏ thay đổi")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = owner.update(cx, |shell, cx| shell.leave(page, window, cx));
                            }),
                    ),
            )
        });
    }

    pub fn page(&self) -> Page {
        self.navigation.page()
    }
    pub fn active_child(&self) -> Option<Child> {
        self.navigation.child()
    }
    pub fn selected_case(&self) -> Option<Id> {
        self.selected_case
    }

    fn form_busy(&self) -> bool {
        self.excel_import.is_busy()
            || self.record.as_ref().is_some_and(|draft| draft.busy)
            || self.subject_draft.as_ref().is_some_and(|draft| draft.busy)
            || self.numbering.as_ref().is_some_and(|draft| draft.busy)
            || self.document_draft.as_ref().is_some_and(|draft| draft.busy)
    }

    fn sidebar(
        &self,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let busy = self.form_busy();
        let item = |page: Page| {
            SidebarMenuItem::new(page.label())
                .id(page.id())
                .accessibility_label(page.label())
                .icon(page.icon())
                .active(page == self.navigation.page())
                .disable(busy)
                .collapsed(compact)
                .on_click(cx.listener(move |shell, _, window, cx| {
                    shell.request_leave(Some(page), window, cx)
                }))
        };
        Sidebar::new("sidebar")
            .w_full()
            .min_w_0()
            .h_full()
            .flex_none()
            .collapsible(true)
            .collapsed(compact)
            .header(self.sidebar_header(compact, cx))
            .child(SidebarMenu::new().children(Page::ALL.into_iter().map(item)))
            .footer(
                div().w_full().min_w_0().child(
                    SidebarMenu::new()
                        .w_full()
                        .child(item(Page::Settings))
                        .render("settings-menu", window, cx),
                ),
            )
    }

    fn sidebar_overlay_open(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.sidebar_collapsed == Some(false)
            && compact_sidebar(window.viewport_size().width, cx.theme().font_size)
    }

    fn close_sidebar_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_collapsed = None;
        self.sidebar_toggle_focus.focus(window, cx);
        cx.notify();
    }

    fn sidebar_header(&self, collapsed: bool, cx: &Context<Self>) -> impl IntoElement {
        let toggle = cx.listener(move |shell, _, window, cx| {
            let collapse = !collapsed;
            let auto_collapse = compact_sidebar(window.viewport_size().width, cx.theme().font_size);
            shell.sidebar_collapsed = (collapse != auto_collapse).then_some(collapse);
            if !collapse && auto_collapse {
                shell.sidebar_overlay_focus.focus(window, cx);
            } else {
                shell.sidebar_toggle_focus.focus(window, cx);
            }
            cx.notify();
        });
        // SidebarHeader highlights its entire row on hover. This header's
        // only interactive element is the toggle button.
        let header = h_flex()
            .id("sidebar-heading")
            .test_support()
            .w_full()
            .items_center()
            .gap_2();
        if collapsed {
            header.justify_center().child(
                Button::new("collapse")
                    .ghost()
                    .small()
                    .icon(IconName::Menu)
                    .tooltip("Mở rộng thanh bên")
                    .accessibility_label("Mở rộng thanh bên")
                    .aria_expanded(false)
                    .track_focus(&self.sidebar_toggle_focus)
                    .on_click(toggle),
            )
        } else {
            header
                .child(
                    SidebarToggleButton::new()
                        .collapsed(collapsed)
                        .accessibility_label("Thu gọn thanh bên")
                        .on_click(toggle),
                )
                .child(
                    div()
                        .id("app-title")
                        .test_support()
                        .aria_label("QL XPHC")
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child("QL XPHC"),
                )
        }
    }

    fn lookup_toolbar(&self, page: Page, narrow: bool, cx: &Context<Self>) -> impl IntoElement {
        let lookup = self.lookup(page);
        let filter_label = match page {
            Page::Cases | Page::Trash => "Lĩnh vực",
            Page::Subjects => "Loại đối tượng",
            _ => "Nhóm biện pháp",
        };
        let outcome_filter = || {
            use crate::domain::CaseOutcomeKind;
            use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
            let owner = cx.weak_entity();
            Button::new("case-outcome-filter")
                .small()
                .outline()
                .icon(IconName::FileText)
                .tooltip("Lọc theo kết quả xử lý")
                .accessibility_label("Lọc theo kết quả xử lý")
                .when(!narrow, |button| {
                    button.label(
                        self.case_outcome_filter
                            .map_or("Kết quả xử lý", CaseOutcomeKind::label),
                    )
                })
                .dropdown_menu(move |menu, _, _| {
                    std::iter::once((None, "Tất cả kết quả"))
                        .chain(
                            CaseOutcomeKind::ALL
                                .into_iter()
                                .map(|kind| (Some(kind), kind.label())),
                        )
                        .fold(menu, |menu, (kind, label)| {
                            let owner = owner.clone();
                            menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |shell, cx| {
                                    shell.case_outcome_filter = kind;
                                    shell.refresh_table(Page::Cases, cx);
                                    cx.notify();
                                });
                            }))
                        })
                })
        };
        h_flex()
            .gap_2()
            .w_full()
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&lookup.search)
                        .small()
                        .id(format!("lookup-input-{}", page.id()))
                        .aria_label(match page {
                            Page::Cases | Page::Trash => "Tìm vụ việc",
                            Page::Subjects => "Tìm đối tượng",
                            _ => "Tìm biện pháp",
                        }),
                ),
            )
            .child(if narrow {
                let filter = lookup.filter.clone();
                Popover::new(format!("{}-filter-popover", page.id()))
                    .trigger(
                        Button::new(format!("{}-filters", page.id()))
                            .small()
                            .outline()
                            .icon(IconName::Settings)
                            .tooltip("Bộ lọc")
                            .accessibility_label("Bộ lọc"),
                    )
                    .content(move |_, _, _| {
                        div().w(rems(16.)).child(
                            Select::new(&filter)
                                .small()
                                .w_full()
                                .accessibility_label(filter_label),
                        )
                    })
                    .into_any_element()
            } else {
                div()
                    .w(rems(12.))
                    .child(
                        Select::new(&lookup.filter)
                            .small()
                            .w_full()
                            .accessibility_label(filter_label),
                    )
                    .into_any_element()
            })
            .when(page == Page::Cases, |bar| bar.child(outcome_filter()))
            .child(
                Button::new(format!("{}-reset", page.id()))
                    .small()
                    .outline()
                    .label("Đặt lại")
                    .tooltip("Đặt lại bộ lọc")
                    .on_click(cx.listener(move |shell, _, window, cx| {
                        if page == Page::Cases {
                            shell.case_outcome_filter = None;
                        }
                        let lookup = shell.lookup(page);
                        lookup
                            .search
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        lookup.filter.update(cx, |state, cx| {
                            state.set_selected_index(Some(IndexPath::new(0)), window, cx)
                        });
                        shell.refresh_table(page, cx);
                    })),
            )
            .when(page == Page::Cases && !self.case_preview_open, |toolbar| {
                toolbar.child(
                    Button::new("show-case-preview")
                        .small()
                        .outline()
                        .icon(IconName::ChevronLeft)
                        .accessibility_label("Xem nhanh")
                        .tooltip("Xem nhanh")
                        .when(!narrow, |button| button.label("Xem nhanh"))
                        .disabled(self.selected_case.is_none())
                        .on_click(
                            cx.listener(|shell, _, window, cx| shell.show_case_preview(window, cx)),
                        ),
                )
            })
            .when(page == Page::Trash && !self.trash_preview_open, |toolbar| {
                toolbar.child(
                    Button::new("show-trash-preview")
                        .small()
                        .outline()
                        .icon(IconName::ChevronLeft)
                        .accessibility_label("Xem nhanh")
                        .tooltip("Xem nhanh")
                        .when(!narrow, |button| button.label("Xem nhanh"))
                        .disabled(self.selected_trash.is_none())
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.set_trash_preview(true, window, cx)
                        })),
                )
            })
            .when(
                page == Page::Subjects && !self.subject_preview_open,
                |toolbar| {
                    toolbar.child(
                        Button::new("show-subject-preview")
                            .small()
                            .outline()
                            .icon(IconName::ChevronLeft)
                            .accessibility_label("Xem nhanh")
                            .tooltip("Xem nhanh")
                            .when(!narrow, |button| button.label("Xem nhanh"))
                            .disabled(self.selected_subject.is_none())
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.show_subject_preview(window, cx)
                            })),
                    )
                },
            )
    }

    fn lookup_results(
        &self,
        page: Page,
        title: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let lookup = self.lookup(page);
        let count = lookup.table.read(cx).delegate().rows.len();
        v_flex()
            .gap_2()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .key_context("LedgerLookup")
                    .on_action(
                        cx.listener(move |shell, _: &OpenSelectedRecord, window, cx| {
                            let table = shell.lookup(page).table.read(cx);
                            let target = table
                                .selected_row()
                                .and_then(|index| table.delegate().rows.get(index))
                                .map(|row| row.target);
                            if let Some(id) = target {
                                shell.activate_row(page, id, window, cx);
                            }
                        }),
                    )
                    .on_action(
                        cx.listener(move |shell, _: &ShowLookupPreview, window, cx| match page {
                            Page::Cases => shell.show_case_preview(window, cx),
                            Page::Trash => shell.set_trash_preview(true, window, cx),
                            Page::Subjects => shell.show_subject_preview(window, cx),
                            _ => {}
                        }),
                    )
                    .child(
                        if count == 0
                            && page == Page::Trash
                            && !self.ledger.cases.iter().any(|case| case.trashed)
                        {
                            placeholder(
                                "Thùng rác trống",
                                "Vụ việc chuyển vào Thùng rác sẽ xuất hiện tại đây.",
                            )
                            .into_any_element()
                        } else if count == 0 {
                            placeholder(
                                "Không có kết quả",
                                "Thay đổi từ khóa hoặc bộ lọc để tìm lại.",
                            )
                            .into_any_element()
                        } else {
                            DataTable::new(&lookup.table)
                                .accessibility_label(title)
                                .into_any_element()
                        },
                    ),
            )
    }

    fn show_case_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_case.is_some() {
            self.case_preview_open = true;
            self.cases.table.read(cx).focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    fn hide_case_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.case_preview_open = false;
        if self.selected_case.is_some() {
            self.cases.table.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.cases
                .search
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn confirm_delete_case(&self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(case) = self.ledger.case(id) else {
            return;
        };
        let name = case.party_names();
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .child(
                    DialogHeader::new()
                        .child(
                            DialogTitle::new()
                                .child(format!("Chuyển vụ việc {} vào Thùng rác?", name)),
                        )
                        .child(DialogDescription::new().child(
                            "Hồ sơ, số văn bản đã cấp và tài liệu sẽ được giữ lại để khôi phục.",
                        )),
                )
                .child(DialogContent::new())
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("cancel-delete-case")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete-case")
                                .danger()
                                .label("Chuyển vào Thùng rác")
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        window.close_dialog(cx);
                                        owner
                                            .update(cx, |shell, cx| {
                                                shell.delete_case(id, window, cx)
                                            })
                                            .ok();
                                    }
                                }),
                        ),
                )
        });
    }

    fn delete_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(_case) = self.ledger.case(id).cloned() else {
            return;
        };
        if let Some(store) = &self.local_store {
            if let Err(error) = store.set_case_trashed(id, true) {
                self.show_error(error.to_string(), window, cx);
                return;
            }
        }
        if let Some(saved) = self.ledger.cases.iter_mut().find(|saved| saved.id == id) {
            saved.trashed = true;
        }
        self.selected_case = self
            .ledger
            .cases
            .iter()
            .find(|case| !case.trashed)
            .map(|case| case.id);
        if matches!(self.navigation.child(), Some(Child::Case(case_id, _) | Child::EditCase(case_id)) if case_id == id)
        {
            self.back(window, cx);
        }
        self.refresh_lookups(cx);
        cx.notify();
    }

    fn case_preview(&self, page: Page, cx: &Context<Self>) -> impl IntoElement {
        let trash = page == Page::Trash;
        let selected = if trash {
            self.selected_trash
        } else {
            self.selected_case
        };
        let body = match selected.and_then(|id| self.ledger.case(id)) {
            Some(case) => {
                let id = case.id;
                let (summary, first_detail) = if trash {
                    let summary = if case.behavior.is_empty() {
                        case.outcome.label().to_owned()
                    } else {
                        case.behavior.clone()
                    };
                    (summary, ("Tên vụ việc", case.display_name().to_owned()))
                } else {
                    (
                        case.display_name().to_owned(),
                        ("Hành vi vi phạm", case.behavior.clone()),
                    )
                };
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("preview-case-code")
                                    .test_support()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(case.code.clone()),
                            )
                            .child(
                                Button::new("open-case")
                                    .small()
                                    .label("Mở hồ sơ")
                                    .track_focus(&self.preview_focus)
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.preview_focus.focus(window, cx);
                                        shell.open(Child::Case(id, CaseTab::Overview), window, cx);
                                    })),
                            ),
                    )
                    .child(div().child(summary))
                    .child(
                        details([
                            first_detail,
                            ("Đối tượng", case.party_names()),
                            ("Ngày vi phạm", case.period.display()),
                            ("Lĩnh vực", case.sector.clone()),
                            (
                                "Biên bản",
                                case.minutes
                                    .as_ref()
                                    .map_or(String::new(), |m| m.number.clone()),
                            ),
                            (
                                "Quyết định",
                                case.decision().map_or(String::new(), |d| d.number.clone()),
                            ),
                            (
                                "Hình thức chính",
                                case.decision().map_or(String::new(), |d| {
                                    d.main
                                        .kind
                                        .map_or("", crate::domain::SanctionKind::label)
                                        .into()
                                }),
                            ),
                            (
                                "Tiền phạt",
                                if case.fine() == 0 {
                                    "—".into()
                                } else {
                                    format!("{} ₫", money(case.fine()))
                                },
                            ),
                        ])
                        .label_width(rems(8.0)),
                    )
                    .when_some(self.preview_documents(case, cx), |body, documents| {
                        body.child(documents)
                    })
                    .when(trash, |body| body.child(self.trash_commands(id, cx)))
                    .into_any_element()
            }
            None => {
                placeholder("Chưa có hồ sơ", "Chọn một vụ việc trong danh sách.").into_any_element()
            }
        };

        self.lookup_preview(
            if trash {
                "trash-preview"
            } else {
                "case-preview"
            },
            Button::new(if trash {
                "hide-trash-preview"
            } else {
                "hide-case-preview"
            })
            .on_click(cx.listener(move |shell, _, window, cx| {
                if trash {
                    shell.set_trash_preview(false, window, cx);
                } else {
                    shell.hide_case_preview(window, cx);
                }
            })),
            body,
            cx,
        )
    }

    fn lookup_preview(
        &self,
        id: &'static str,
        hide: Button,
        body: AnyElement,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        self.lookup_preview_frame(
            id,
            hide,
            div()
                .flex_1()
                .min_h_0()
                .child(div().p_3().pr(Scrollbar::width()).child(body))
                .overflow_y_scrollbar(),
            cx,
        )
    }

    fn lookup_preview_frame(
        &self,
        id: &'static str,
        hide: Button,
        body: impl IntoElement,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .id(id)
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .text_sm()
            .child(
                h_flex()
                    .h_8()
                    .px_3()
                    .gap_2()
                    .justify_between()
                    .flex_none()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Xem nhanh"))
                    .child(
                        h_flex()
                            .gap_1()
                            .when(id == "case-preview", |bar| {
                                bar.when_some(self.selected_case, |bar, target| {
                                    bar.child(
                                        Button::new("preview-edit-case")
                                            .small()
                                            .ghost()
                                            .icon(IconName::Pencil)
                                            .tooltip("Sửa vụ việc")
                                            .accessibility_label("Sửa vụ việc")
                                            .on_click(cx.listener(move |shell, _, window, cx| {
                                                shell.open(Child::EditCase(target), window, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("preview-delete-case")
                                            .small()
                                            .ghost()
                                            .icon(IconName::Trash)
                                            .tooltip("Xóa vụ việc")
                                            .accessibility_label("Xóa vụ việc")
                                            .on_click(cx.listener(move |shell, _, window, cx| {
                                                shell.confirm_delete_case(target, window, cx)
                                            })),
                                    )
                                })
                            })
                            .when(id == "subject-preview", |bar| {
                                bar.when_some(self.selected_subject, |bar, target| {
                                    bar.child(
                                        Button::new("preview-edit-subject")
                                            .small()
                                            .ghost()
                                            .icon(IconName::Pencil)
                                            .tooltip("Sửa đối tượng")
                                            .accessibility_label("Sửa đối tượng")
                                            .on_click(cx.listener(move |shell, _, window, cx| {
                                                shell.open(Child::EditSubject(target), window, cx)
                                            })),
                                    )
                                    .child(
                                        Button::new("preview-delete-subject")
                                            .small()
                                            .ghost()
                                            .icon(IconName::Trash)
                                            .tooltip("Xóa đối tượng")
                                            .accessibility_label("Xóa đối tượng")
                                            .on_click(cx.listener(move |shell, _, window, cx| {
                                                shell.confirm_delete_subject(target, window, cx)
                                            })),
                                    )
                                })
                            })
                            .child(
                                hide.small()
                                    .ghost()
                                    .icon(IconName::ChevronRight)
                                    .accessibility_label("Ẩn xem nhanh")
                                    .tooltip("Ẩn xem nhanh (Esc)"),
                            ),
                    ),
            )
            .child(body)
    }

    fn lookup_workspace(&self, page: Page, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let title = match page {
            Page::Cases => "Danh sách vụ việc",
            Page::Trash => "Danh sách vụ việc đã xóa",
            Page::Subjects => "Danh sách đối tượng",
            _ => "Biện pháp theo quyết định",
        };
        let list = self.lookup_results(page, title, cx);
        let (open, panes, preview) = match page {
            Page::Cases => (
                self.case_preview_open,
                &self.case_panes,
                self.case_preview(page, cx).into_any_element(),
            ),
            Page::Trash => (
                self.trash_preview_open && self.selected_trash.is_some(),
                &self.trash_panes,
                self.case_preview(page, cx).into_any_element(),
            ),
            Page::Subjects => (
                self.subject_preview_open,
                &self.subject_panes,
                self.subject_preview(cx),
            ),
            _ => return list.into_any_element(),
        };
        Self::preview_workspace(page, width, list, open, panes, preview, cx)
    }

    fn preview_workspace(
        page: Page,
        width: Pixels,
        list: impl IntoElement,
        open: bool,
        panes: &Entity<ResizableState>,
        preview: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let rem = cx.theme().font_size;
        let table_min = rem * LIST_MIN_REM;
        let preview_max = preview_max_width(width, rem);
        let docked = preview_max >= rem * PREVIEW_MIN_REM;
        let panes_id = format!("{}-panes", page.id());
        div()
            .id("lookup-workspace")
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .map(|workspace| {
                if docked {
                    workspace.child(
                        h_resizable(panes_id)
                            .with_state(panes)
                            .child(
                                resizable_panel().size_range(table_min..Pixels::MAX).child(
                                    div()
                                        .size_full()
                                        .flex()
                                        .when(open, |pane| pane.pr_2())
                                        .child(list),
                                ),
                            )
                            .child(
                                resizable_panel()
                                    .visible(open)
                                    .size((rem * 21.0).min(preview_max))
                                    .size_range(rem * PREVIEW_MIN_REM..preview_max)
                                    .fixed()
                                    .child(preview),
                            ),
                    )
                } else {
                    workspace.child(list).when(open, |workspace| {
                        let uncovered = rem * 2.0;
                        let overlay_max = (width - uncovered).clamp(px(0.0), rem * 28.0);
                        let overlay_min = (rem * PREVIEW_MIN_REM).min(overlay_max * 0.8);
                        workspace.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top_0()
                                .bottom_0()
                                .child(
                                    h_resizable(panes_id)
                                        .with_state(panes)
                                        .child(resizable_panel().size_range(uncovered..Pixels::MAX))
                                        .child(
                                            resizable_panel()
                                                .size(
                                                    (width * 0.9).min(rem * 24.0).min(overlay_max),
                                                )
                                                .size_range(overlay_min..overlay_max)
                                                .fixed()
                                                .child(
                                                    div()
                                                        .id("compact-preview")
                                                        .size_full()
                                                        .bg(cx.theme().background)
                                                        .occlude()
                                                        .child(preview),
                                                ),
                                        ),
                                ),
                        )
                    })
                }
            })
            .into_any_element()
    }

    fn show_subject_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_subject.is_some() {
            self.subject_preview_open = true;
            self.subjects
                .table
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
            cx.notify();
        }
    }

    fn hide_subject_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.subject_preview_open = false;
        self.subjects
            .table
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    fn available_workspace_width(&self, viewport: Pixels, cx: &gpui_kit::App) -> Pixels {
        let rem = cx.theme().font_size;
        if compact_sidebar(viewport, rem) || self.sidebar_collapsed == Some(true) {
            (viewport - ICON_RAIL_WIDTH - rem).max(px(0.0))
        } else {
            let sidebar_width = sidebar_panel_width(self.sidebar_panes.read(cx), rem);
            (viewport - sidebar_width - rem * 2.0).max(px(0.0))
        }
    }

    fn root_page(&self, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let page = self.navigation.page();
        if page == Page::Dashboard {
            return self.render_dashboard(width, cx);
        }
        if page == Page::Settings {
            return self.render_settings(width, cx);
        }
        if page == Page::NumberedDocuments {
            return self.render_numbered_documents(width, cx);
        }
        let header = scene_header(page.label(), cx)
            .when(page == Page::Cases, |header| {
                header.child(
                    Button::new("record-case")
                        .icon(IconName::Plus)
                        .label("Ghi sổ vụ việc")
                        .track_focus(&self.record_focus)
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.record_focus.focus(window, cx);
                            shell.open(Child::Record, window, cx);
                        })),
                )
            })
            .when(page == Page::Subjects, |header| {
                header.child(
                    Button::new("add-subject")
                        .icon(IconName::Plus)
                        .label("Thêm đối tượng")
                        .track_focus(&self.add_subject_focus)
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.add_subject_focus.focus(window, cx);
                            shell.open(Child::AddSubject, window, cx);
                        })),
                )
            });
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(
                match page {
                    Page::Cases => self.case_preview_open,
                    Page::Trash => self.trash_preview_open && self.selected_trash.is_some(),
                    Page::Subjects => self.subject_preview_open,
                    _ => false,
                },
                |view| {
                    view.key_context("LookupPreviewOpen").on_action(cx.listener(
                        move |shell, _: &HideLookupPreview, window, cx| match page {
                            Page::Cases => shell.hide_case_preview(window, cx),
                            Page::Trash => shell.set_trash_preview(false, window, cx),
                            Page::Subjects => shell.hide_subject_preview(window, cx),
                            _ => {}
                        },
                    ))
                },
            )
            .child(header)
            .child(self.lookup_toolbar(page, width < cx.theme().font_size * 26.0, cx))
            .child(self.lookup_workspace(page, width, cx))
            .into_any_element()
    }

    fn child_page(&self, child: Child, width: Pixels, cx: &Context<Self>) -> impl IntoElement {
        let columns = if width < cx.theme().font_size * 37.0 {
            1
        } else {
            2
        };
        let compact = width < cx.theme().font_size * 26.0;
        let (body, actions) = match child {
            Child::Record | Child::EditCase(_) => self.render_record(columns, compact, cx),
            Child::AddSubject | Child::EditSubject(_) => {
                let (body, submit) = self.render_add_subject(columns, cx);
                (body, vec![submit])
            }
            Child::NumberDocument | Child::EditNumberedDocument => {
                let (body, submit) = self.render_numbering_form(columns, cx);
                (body, vec![submit])
            }
            Child::Subject(id) => (self.render_subject(id, width, cx), Vec::new()),
            Child::Case(id, tab) => (self.render_case_detail(id, tab, width, cx), Vec::new()),
        };
        let is_form = !actions.is_empty();
        let busy = self.form_busy();
        let header = widgets::scene_bar(cx)
            .when(is_form, |header| header.flex_nowrap())
            .child(
                Button::new("back")
                    .ghost()
                    .compact()
                    .icon(IconName::ArrowLeft)
                    .accessibility_label("Quay lại")
                    .tooltip(format!("Quay lại {}", self.navigation.parent_label()))
                    .disabled(busy)
                    .on_click(
                        cx.listener(|shell, _, window, cx| shell.request_leave(None, window, cx)),
                    ),
            )
            .child(
                widgets::scene_title(match child {
                    Child::Case(id, _) => self
                        .ledger
                        .case(id)
                        .map_or(child.label().to_owned(), |case| {
                            case.display_name().to_owned()
                        }),
                    Child::Subject(id) => self
                        .ledger
                        .subject(id)
                        .map_or(child.label().to_owned(), |subject| {
                            subject.name().to_owned()
                        }),
                    _ => child.label().to_owned(),
                })
                .when(is_form, |title| title.flex_basis(rems(0.0))),
            )
            .children(
                actions
                    .into_iter()
                    .map(|button| button.flex_none().when(compact, |button| button.small())),
            )
            .when_some(
                match child {
                    Child::Case(id, _) => self.case_commands(id, cx),
                    Child::Subject(id) => self.subject_commands(id, cx),
                    _ => None,
                },
                |header, commands| header.child(commands),
            );
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(header)
            .when_some(
                match child {
                    Child::Case(id, _) => self.ledger.case(id).map(|case| {
                        format!(
                            "{}{}",
                            case.code,
                            if case.trashed { " · Thùng rác" } else { "" }
                        )
                    }),
                    Child::Subject(id) => self
                        .ledger
                        .subject(id)
                        .map(|subject| format!("{} · {}", subject.code, subject.kind().label())),
                    _ => None,
                },
                |view, subtitle| view.child(caption(subtitle, cx)),
            )
            .when_some(
                match child {
                    Child::Case(_, tab) => Some(tab),
                    _ => None,
                },
                |view, tab| view.child(self.case_tabs(tab, cx)),
            )
            .child(widgets::scene_body(&self.scroll, body))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.navigation.page();
        let viewport = window.viewport_size();
        let rem = cx.theme().font_size;
        let narrow_window = compact_sidebar(viewport.width, rem);
        let collapsed = self.sidebar_collapsed.unwrap_or(narrow_window);
        let overlay = narrow_window && !collapsed;
        let short = viewport.height < rem * 31.0;
        let width = self.available_workspace_width(viewport.width, cx);
        let sidebar_width = sidebar_panel_width(self.sidebar_panes.read(cx), rem);
        let title = self.navigation.child().map_or(page.label(), Child::label);
        let content = match self.navigation.child() {
            Some(child) => self.child_page(child, width, cx).into_any_element(),
            None => self.root_page(width, cx),
        };
        let sidebar = self.sidebar(collapsed, window, cx).into_any_element();
        let workspace = div().id("workspace").flex_1().min_w_0().h_full().child(
            v_flex()
                .size_full()
                .min_h_0()
                .child(
                    v_flex()
                        .id("page-content")
                        .test_support()
                        .aria_label(title)
                        .track_focus(&self.content_focus)
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .when(collapsed || overlay, |page| page.p_2())
                        .when(!collapsed && !overlay, |page| page.p_4())
                        .when(short, |page| page.py_2())
                        .gap_2()
                        .when(self.file_cleanup_pending, |view| {
                            view.child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child("Còn tệp chưa xóa được khỏi thư mục lưu trữ.")
                                    .child(
                                        Button::new("retry-file-cleanup")
                                            .label("Thử lại")
                                            .on_click(cx.listener(|shell, _, window, cx| {
                                                shell.retry_file_cleanup(window, cx)
                                            })),
                                    ),
                            )
                        })
                        .when_some(self.banner.clone(), |this, banner| {
                            this.child(gpui_kit::component::alert::Alert::error(
                                "route-error",
                                banner,
                            ))
                        })
                        .child(content),
                )
                .child(self.render_status_bar(cx)),
        );
        let main_regions = if overlay {
            h_flex()
                .relative()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(div().w(ICON_RAIL_WIDTH).flex_none())
                .child(workspace)
                .child(div().absolute().inset_0().occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, window, cx| {
                        shell.close_sidebar_overlay(window, cx);
                    }),
                ))
                .child(
                    div()
                        .id("sidebar-overlay")
                        .test_support()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(sidebar_width.min(viewport.width - rem * 2.0))
                        .occlude()
                        .child(sidebar)
                        .focus_trap("sidebar-overlay", &self.sidebar_overlay_focus),
                )
                .into_any_element()
        } else if collapsed {
            h_flex()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(sidebar)
                .child(workspace)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    h_resizable("shell-panes")
                        .with_state(&self.sidebar_panes)
                        .child(
                            resizable_panel()
                                .size(rem * 14.0)
                                .size_range(rem * 11.0..rem * 18.0)
                                .fixed()
                                .child(sidebar),
                        )
                        .child(
                            resizable_panel()
                                .size_range(rem * 32.0..Pixels::MAX)
                                .child(workspace),
                        ),
                )
                .into_any_element()
        };
        v_flex()
            .id("desktop-shell")
            .key_context("LedgerShell")
            .size_full()
            .text_color(cx.theme().foreground)
            .bg(cx.theme().background)
            .on_action(cx.listener(|shell, _: &GoBack, window, cx| {
                if shell.sidebar_overlay_open(window, cx) {
                    shell.close_sidebar_overlay(window, cx);
                } else {
                    shell.request_leave(None, window, cx);
                }
            }))
            .child(main_regions)
    }
}
