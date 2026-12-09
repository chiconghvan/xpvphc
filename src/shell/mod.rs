mod case_detail;
mod forms;
pub mod navigation;
mod record;
pub mod settings;
mod subjects;
mod table;
pub mod theme;
pub(crate) mod widgets;

use crate::domain::{Id, Ledger, MeasureGroup, lookup_key, money};
use crate::store::LocalStore;
use crate::{GoBack, HideLookupPreview, OpenSelectedRecord, ShowLookupPreview};
use chrono::{FixedOffset, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    dialog::{DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    h_flex,
    resizable::{ResizableState, h_resizable, resizable_panel},
    scroll::ScrollableElement,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    sidebar::{Sidebar, SidebarHeader, SidebarItem, SidebarMenu, SidebarMenuItem},
    status_bar::StatusBar,
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, Focusable, FontWeight, Pixels, ScrollHandle,
    SharedString, Subscription, TestSupportExt, Window, div, px, rems,
};
use navigation::{CaseTab, Child, Navigation, Page};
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

struct NumberingDraft {
    case: Entity<SelectState<SearchableVec<CasePickerOption>>>,
    case_subject: Entity<SelectState<SearchableVec<SubjectPickerOption>>>,
    quick_case: bool,
    case_name: Entity<InputState>,
    number: Entity<InputState>,
    suffix: Entity<InputState>,
    date: Entity<InputState>,
    summary: Entity<InputState>,
    notes: Entity<InputState>,
    file: Option<std::path::PathBuf>,
    editing: Option<crate::domain::NumberedDocument>,
}

pub struct Shell {
    ledger: Ledger,
    local_store: Option<LocalStore>,
    settings: settings::AppSettings,
    settings_tab: usize,
    sector_input: Entity<InputState>,
    new_sector_input: Entity<InputState>,
    editing_sector: Option<usize>,
    ledger_generation: u64,
    record: Option<record::RecordDraft>,
    document_draft: Option<case_detail::DocumentDraft>,
    numbering: NumberingDraft,
    subject_draft: Option<subjects::SubjectDraft>,
    navigation: Navigation,
    selected_case: Option<Id>,
    selected_subject: Option<Id>,
    case_preview_open: bool,
    subject_preview_open: bool,
    case_panes: Entity<ResizableState>,
    subject_panes: Entity<ResizableState>,
    sidebar_panes: Entity<ResizableState>,
    cases: Lookup,
    subjects: Lookup,
    measures: Lookup,
    back_focus: Vec<FocusHandle>,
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
                if matches!(page, Page::Cases | Page::Subjects) {
                    delegate.on_click_row(move |cx| {
                        let _ = owner.update(cx, |shell, cx| {
                            let preview = match page {
                                Page::Cases => &mut shell.case_preview_open,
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

        let sector_input = cx.new(|cx| InputState::new(window, cx));
        let new_sector_input = cx.new(|cx| InputState::new(window, cx));
        let suggested_number = local_store
            .as_ref()
            .and_then(|store| store.next_document_number().ok())
            .unwrap_or(1);
        let numbering = NumberingDraft {
            case: cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(case_picker_options(&ledger)),
                    None,
                    window,
                    cx,
                )
                .searchable(true)
            }),
            case_subject: cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(subject_picker_options(&ledger)),
                    None,
                    window,
                    cx,
                )
                .searchable(true)
            }),
            quick_case: false,
            case_name: cx.new(|cx| InputState::new(window, cx).placeholder("Tên vụ việc mới")),
            number: cx
                .new(|cx| InputState::new(window, cx).default_value(suggested_number.to_string())),
            suffix: cx.new(|cx| InputState::new(window, cx)),
            date: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(chrono::Local::now().format("%Y-%m-%d").to_string())
            }),
            summary: cx.new(|cx| InputState::new(window, cx).placeholder("Trích yếu văn bản")),
            notes: cx.new(|cx| InputState::new(window, cx).placeholder("Ghi chú")),
            file: None,
            editing: None,
        };
        let rem = cx.theme().font_size;
        let docked = preview_max_width(workspace_width(window.viewport_size().width, rem), rem)
            >= rem * PREVIEW_MIN_REM;
        let mut shell = Self {
            selected_case: ledger.cases.first().map(|case| case.id),
            selected_subject: ledger.subjects.first().map(|subject| subject.id),
            case_preview_open: docked && !ledger.cases.is_empty(),
            subject_preview_open: docked && !ledger.subjects.is_empty(),
            case_panes: cx.new(|_| ResizableState::default()),
            subject_panes: cx.new(|_| ResizableState::default()),
            sidebar_panes: cx.new(|_| ResizableState::default()),
            ledger,
            local_store,
            settings,
            settings_tab: 0,
            sector_input,
            new_sector_input,
            editing_sector: None,
            ledger_generation: 0,
            record: None,
            document_draft: None,
            numbering,
            subject_draft: None,
            navigation: Navigation::default(),
            cases,
            subjects,
            measures,
            demo,
            banner: None,
            back_focus: Vec::new(),
            content_focus: cx.focus_handle(),
            preview_focus: cx.focus_handle().tab_stop(true),
            record_focus: cx.focus_handle().tab_stop(true),
            add_subject_focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            subscriptions: Vec::new(),
        };
        shell.subscribe(window, cx);
        for page in [Page::Cases, Page::Subjects, Page::Measures] {
            shell.refresh_table(page, cx);
        }
        shell
    }

    fn subscribe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for input in [self.numbering.number.clone(), self.numbering.suffix.clone()] {
            self.subscriptions.push(cx.subscribe_in(
                &input,
                window,
                |_, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                },
            ));
        }
        for page in [Page::Cases, Page::Subjects, Page::Measures] {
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
        for page in [Page::Cases, Page::Subjects, Page::Measures] {
            let table = self.lookup(page).table.clone();
            self.subscriptions.push(cx.subscribe_in(
                &table,
                window,
                move |shell, state, event: &TableEvent, window, cx| {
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
        let selected = self.selected_case;
        table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            if page == Page::Cases || page == Page::Subjects {
                let target = if page == Page::Cases {
                    selected
                } else {
                    self.selected_subject
                };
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
            Page::Cases => self
                .ledger
                .cases
                .iter()
                .filter(|case| {
                    !case.trashed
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
            Page::Cases => self.open(Child::Case(id, CaseTab::Overview), window, cx),
            Page::Subjects => self.open(Child::Subject(id), window, cx),
            Page::Measures => self.open(Child::Case(id, CaseTab::Decision), window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn refresh_lookups(&mut self, cx: &mut Context<Self>) {
        for page in [Page::Cases, Page::Subjects, Page::Measures] {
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
                    _ => self.ledger.subjects.first().map(|subject| subject.id),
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
        self.navigation.open(child);
        self.banner = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.content_focus.focus(window, cx);
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form_busy() {
            return;
        }

        if let Some(closed) = self.navigation.back() {
            match closed {
                Child::Record | Child::EditCase(_) => self.record = None,
                Child::AddSubject => self.subject_draft = None,
                Child::EditSubject(_) => self.subject_draft = None,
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
        self.record.as_ref().is_some_and(|draft| draft.busy)
            || self.subject_draft.as_ref().is_some_and(|draft| draft.busy)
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
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.navigation.select(page);
                    shell.back_focus.clear();
                    shell.record = None;
                    shell.subject_draft = None;
                    shell.banner = None;
                    shell.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
                    cx.notify();
                }))
        };
        Sidebar::new("sidebar")
            .w_full()
            .min_w_0()
            .h_full()
            .flex_none()
            .collapsed(compact)
            .when(!compact, |sidebar| {
                sidebar.header(
                    SidebarHeader::new().child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Quản lý XP VPHC"),
                            )
                            .child(caption(format!("v{}", env!("CARGO_PKG_VERSION")), cx)),
                    ),
                )
            })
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

    fn lookup_toolbar(&self, page: Page, narrow: bool, cx: &Context<Self>) -> impl IntoElement {
        let lookup = self.lookup(page);
        let filter_label = match page {
            Page::Cases => "Lĩnh vực",
            Page::Subjects => "Loại đối tượng",
            _ => "Nhóm biện pháp",
        };
        h_flex()
            .gap_2()
            .when(narrow, |toolbar| toolbar.flex_wrap())
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(narrow, |el| el.flex_basis(gpui_kit::relative(1.0)))
                    .child(
                        Input::new(&lookup.search)
                            .small()
                            .id(format!("lookup-input-{}", page.id()))
                            .aria_label(match page {
                                Page::Cases => "Tìm vụ việc",
                                Page::Subjects => "Tìm đối tượng",
                                _ => "Tìm biện pháp",
                            }),
                    ),
            )
            .child(
                div().max_w_full().w_48().child(
                    Select::new(&lookup.filter)
                        .small()
                        .w_full()
                        .accessibility_label(filter_label),
                ),
            )
            .when(page == Page::Cases && !self.case_preview_open, |toolbar| {
                toolbar.child(
                    Button::new("show-case-preview")
                        .small()
                        .outline()
                        .label("Xem nhanh")
                        .disabled(self.selected_case.is_none())
                        .on_click(
                            cx.listener(|shell, _, window, cx| shell.show_case_preview(window, cx)),
                        ),
                )
            })
            .when(
                page == Page::Subjects && !self.subject_preview_open,
                |toolbar| {
                    toolbar.child(
                        Button::new("show-subject-preview")
                            .small()
                            .outline()
                            .label("Xem nhanh")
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
        let name = match page {
            Page::Cases => "vụ việc",
            Page::Subjects => "đối tượng",
            _ => "biện pháp",
        };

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
                            Page::Subjects => shell.show_subject_preview(window, cx),
                            _ => {}
                        }),
                    )
                    .child(if count == 0 {
                        placeholder(
                            "Không có kết quả",
                            "Thay đổi từ khóa hoặc bộ lọc để tìm lại.",
                        )
                        .into_any_element()
                    } else {
                        DataTable::new(&lookup.table)
                            .accessibility_label(title)
                            .into_any_element()
                    }),
            )
            .child(caption(format!("{count} {name}"), cx))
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

    fn case_preview(&self, cx: &Context<Self>) -> impl IntoElement {
        let body = match self.selected_case.and_then(|id| self.ledger.case(id)) {
            Some(case) => {
                let id = case.id;
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(case.code.clone()),
                            )
                            .child(
                                Button::new("preview-edit-case")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Pencil)
                                    .accessibility_label("Sửa vụ việc")
                                    .tooltip("Sửa vụ việc")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.open(Child::EditCase(id), window, cx)
                                    })),
                            )
                            .child(
                                Button::new("preview-delete-case")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Trash)
                                    .accessibility_label("Xóa vụ việc")
                                    .tooltip("Xóa vụ việc")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.confirm_delete_case(id, window, cx)
                                    })),
                            ),
                    )
                    .child(
                        Button::new("open-case")
                            .small()
                            .self_start()
                            .label("Mở hồ sơ")
                            .track_focus(&self.preview_focus)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.preview_focus.focus(window, cx);
                                shell.open(Child::Case(id, CaseTab::Overview), window, cx);
                            })),
                    )
                    .child(div().child(if case.behavior.is_empty() {
                        case.outcome.label().to_owned()
                    } else {
                        case.behavior.clone()
                    }))
                    .child(
                        details([
                            ("Tên vụ việc", case.display_name().to_owned()),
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
                                case.decision()
                                    .map_or(String::new(), |d| d.main.kind.label().into()),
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
                    .into_any_element()
            }
            None => {
                placeholder("Chưa có hồ sơ", "Chọn một vụ việc trong danh sách.").into_any_element()
            }
        };

        v_flex()
            .id("case-preview")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(
                h_flex()
                    .h_8()
                    .px_3()
                    .gap_2()
                    .justify_between()
                    .flex_none()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Xem nhanh"),
                    )
                    .child(
                        Button::new("hide-case-preview")
                            .small()
                            .ghost()
                            .icon(IconName::ChevronRight)
                            .accessibility_label("Ẩn xem nhanh")
                            .tooltip("Ẩn xem nhanh (Esc)")
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.hide_case_preview(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(div().p_3().child(body))
                    .overflow_y_scrollbar(),
            )
    }

    fn lookup_workspace(&self, page: Page, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let title = match page {
            Page::Cases => "Danh sách vụ việc",
            Page::Subjects => "Danh sách đối tượng",
            _ => "Biện pháp theo quyết định",
        };
        let list = self.lookup_results(page, title, cx);
        let (open, panes, preview) = match page {
            Page::Cases => (
                self.case_preview_open,
                &self.case_panes,
                self.case_preview(cx).into_any_element(),
            ),
            Page::Subjects => (
                self.subject_preview_open,
                &self.subject_panes,
                self.subject_preview(cx),
            ),
            _ => return list.into_any_element(),
        };
        let rem = cx.theme().font_size;
        let table_min = rem * LIST_MIN_REM;
        let preview_max = preview_max_width(width, rem);
        let docked = preview_max >= rem * PREVIEW_MIN_REM;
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
                        h_resizable(format!("{}-panes", page.id()))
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
                        workspace.child(
                            div()
                                .id("compact-preview")
                                .absolute()
                                .right_0()
                                .top_0()
                                .bottom_0()
                                .w((width * 0.9).min(rem * 24.0))
                                .bg(cx.theme().background)
                                .border_l_1()
                                .border_color(cx.theme().border)
                                .occlude()
                                .child(preview),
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

    fn root_page(&self, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let page = self.navigation.page();
        if page == Page::Settings {
            return self.render_settings(cx);
        }
        if matches!(page, Page::NumberedDocuments | Page::Trash) {
            return v_flex()
                .gap_2()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(scene_header(page.label(), cx))
                .child(widgets::scene_body(
                    &self.scroll,
                    self.document_workspace(page, cx),
                ))
                .into_any_element();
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
                    Page::Subjects => self.subject_preview_open,
                    _ => false,
                },
                |view| {
                    view.key_context("LookupPreviewOpen").on_action(cx.listener(
                        move |shell, _: &HideLookupPreview, window, cx| match page {
                            Page::Cases => shell.hide_case_preview(window, cx),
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

    fn document_workspace(&self, page: Page, cx: &Context<Self>) -> AnyElement {
        match page {
            Page::NumberedDocuments => {
                let documents = self
                    .local_store
                    .as_ref()
                    .and_then(|store| store.numbered_documents().ok())
                    .unwrap_or_default();
                let case_picker = Select::new(&self.numbering.case)
                    .w_full()
                    .placeholder("Chọn vụ việc");
                let entered_number = self
                    .numbering
                    .number
                    .read(cx)
                    .value()
                    .parse::<u64>()
                    .unwrap_or(0);
                let entered_suffix = self.numbering.suffix.read(cx).value().trim().chars().next();
                let duplicate_number = self.local_store.as_ref().is_some_and(|store| {
                    !store
                        .document_number_available(
                            entered_number,
                            entered_suffix,
                            self.numbering.editing.as_ref().map(|document| document.id),
                        )
                        .unwrap_or(false)
                });
                v_flex()
                    .gap_4()
                    .flex_1()
                    .min_h_0()
                    .child(
                        Checkbox::new("quick-create-case")
                            .checked(self.numbering.quick_case)
                            .label("Tạo nhanh vụ việc mới")
                            .on_click(cx.listener(|shell, checked: &bool, _, cx| {
                                shell.numbering.quick_case = *checked;
                                cx.notify();
                            })),
                    )
                    .when(self.numbering.quick_case, |view| {
                        view.child(
                            v_flex()
                                .gap_1()
                                .child("Tên vụ việc *")
                                .child(Input::new(&self.numbering.case_name).w_full()),
                        )
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .items_end()
                                .child(
                                    div().flex_1().min_w_0().child(
                                        v_flex().gap_1().child("Đối tượng liên quan").child(
                                            Select::new(&self.numbering.case_subject)
                                                .id("numbering-case-subject")
                                                .w_full()
                                                .placeholder("Tìm và chọn đối tượng…"),
                                        ),
                                    ),
                                )
                                .child(
                                    Button::new("numbering-add-subject")
                                        .icon(IconName::Plus)
                                        .label("Thêm đối tượng…")
                                        .track_focus(&self.add_subject_focus)
                                        .on_click(cx.listener(|shell, _, window, cx| {
                                            shell.add_subject_focus.focus(window, cx);
                                            shell.open(Child::AddSubject, window, cx);
                                        })),
                                ),
                        )
                    })
                    .when(!self.numbering.quick_case, |view| {
                        view.child(v_flex().gap_1().child("Vụ việc *").child(case_picker))
                    })
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex().flex_wrap().gap_3().children([
                                    v_flex()
                                        .gap_1()
                                        .child("Số chính *")
                                        .child(Input::new(&self.numbering.number).w(rems(8.0))),
                                    v_flex()
                                        .gap_1()
                                        .child("Số phụ")
                                        .child(Input::new(&self.numbering.suffix).w(rems(7.0))),
                                    v_flex()
                                        .gap_1()
                                        .child("Ngày lập/ban hành * (YYYY-MM-DD)")
                                        .child(Input::new(&self.numbering.date).w(rems(14.0))),
                                ]),
                            )
                            .when(duplicate_number, |view| {
                                view.child(
                                    div().text_color(cx.theme().danger).child(
                                        "Số này đã được cấp. Nhập số khác hoặc thêm số phụ.",
                                    ),
                                )
                            }),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child("Trích yếu *")
                            .child(Input::new(&self.numbering.summary).w_full()),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child("Ghi chú")
                            .child(Input::new(&self.numbering.notes).w_full()),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("numbered-file")
                                    .label(
                                        self.numbering
                                            .file
                                            .as_ref()
                                            .and_then(|path| path.file_name())
                                            .map(|name| name.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| "Chọn tệp văn bản…".into()),
                                    )
                                    .on_click(cx.listener(|shell, _, window, cx| {
                                        shell.choose_numbered_file(window, cx)
                                    })),
                            )
                            .child(
                                Button::new("issue-numbered-document")
                                    .primary()
                                    .label(if self.numbering.editing.is_some() {
                                        "Lưu thay đổi"
                                    } else {
                                        "Cấp số"
                                    })
                                    .on_click(cx.listener(|shell, _, window, cx| {
                                        shell.issue_numbered_document(window, cx)
                                    })),
                            ),
                    )
                    .child(if documents.is_empty() {
                        placeholder(
                            "Chưa có văn bản được cấp số",
                            "Các văn bản đã cấp số sẽ xuất hiện tại đây.",
                        )
                        .into_any_element()
                    } else {
                        v_flex()
                            .gap_2()
                            .children(documents.into_iter().map(|document| {
                                let case = self.ledger.case(document.case_id);
                                let case_name = case
                                    .map(|case| format!("{} · {}", case.code, case.display_name()))
                                    .unwrap_or_default();
                                let case_id = document.case_id;
                                let document_id = document.id;
                                let editable = document.clone();
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .justify_between()
                                    .child(format!(
                                        "{}{} · {} · {} · {}",
                                        document.number,
                                        document
                                            .suffix
                                            .map(|suffix| format!("/{suffix}"))
                                            .unwrap_or_default(),
                                        document.issue_date.format("%d/%m/%Y"),
                                        document.summary,
                                        case_name
                                    ))
                                    .child(
                                        Button::new(format!("open-numbered-case-{document_id}"))
                                            .label("Mở vụ việc")
                                            .on_click(cx.listener(move |shell, _, window, cx| {
                                                shell.open(
                                                    Child::Case(case_id, CaseTab::Overview),
                                                    window,
                                                    cx,
                                                )
                                            })),
                                    )
                                    .child(
                                        Button::new(format!(
                                            "edit-numbered-document-{document_id}"
                                        ))
                                        .label("Sửa")
                                        .on_click(
                                            cx.listener(move |shell, _, window, cx| {
                                                shell.edit_numbered_document(
                                                    editable.clone(),
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                    .child(
                                        Button::new(format!(
                                            "export-numbered-document-{document_id}"
                                        ))
                                        .label("Lưu tệp…")
                                        .on_click(
                                            cx.listener(move |shell, _, window, cx| {
                                                shell.export_numbered_document(
                                                    document_id,
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                    .child(
                                        Button::new(format!(
                                            "delete-numbered-document-{document_id}"
                                        ))
                                        .danger()
                                        .label("Xóa số")
                                        .on_click(
                                            cx.listener(move |shell, _, window, cx| {
                                                shell.confirm_delete_numbered_document(
                                                    document_id,
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                            }))
                            .into_any_element()
                    })
                    .into_any_element()
            }
            Page::Trash => v_flex()
                .gap_3()
                .flex_1()
                .children(
                    self.ledger
                        .cases
                        .iter()
                        .filter(|case| case.trashed)
                        .map(|case| {
                            let id = case.id;
                            h_flex()
                                .flex_wrap()
                                .justify_between()
                                .child(format!("{} · {}", case.code, case.display_name()))
                                .child(
                                    Button::new(format!("restore-case-{id}"))
                                        .label("Khôi phục")
                                        .on_click(cx.listener(move |shell, _, window, cx| {
                                            shell.restore_case(id, window, cx)
                                        })),
                                )
                        }),
                )
                .into_any_element(),
            _ => unreachable!("only document and trash pages have this workspace"),
        }
    }

    fn restore_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(store) = &self.local_store {
            if let Err(error) = store.set_case_trashed(id, false) {
                self.show_error(error.to_string(), window, cx);
                return;
            }
        }
        if let Some(case) = self.ledger.cases.iter_mut().find(|case| case.id == id) {
            case.trashed = false;
        }
        self.refresh_lookups(cx);
        cx.notify();
    }

    fn choose_numbered_file(&mut self, window: &Window, cx: &Context<Self>) {
        let prompt = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn tệp văn bản".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(paths))) = prompt.await else {
                return;
            };
            owner
                .update_in(cx, |shell, _, cx| {
                    shell.numbering.file = paths.into_iter().next();
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn issue_numbered_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.local_store.clone() else {
            self.show_error("Cấp số cần kho dữ liệu cục bộ.", window, cx);
            return;
        };
        let Some(path) = self.numbering.file.clone().or_else(|| {
            self.numbering.editing.as_ref().map(|document| {
                self.local_store
                    .as_ref()
                    .unwrap()
                    .path()
                    .parent()
                    .unwrap()
                    .join(&document.relative_path)
            })
        }) else {
            self.show_error("Chọn tệp văn bản cần đính kèm.", window, cx);
            return;
        };
        let Some(number) = self
            .numbering
            .number
            .read(cx)
            .value()
            .parse::<u64>()
            .ok()
            .filter(|number| *number > 0)
        else {
            self.show_error("Số văn bản phải là số nguyên dương.", window, cx);
            return;
        };
        let suffix_text = self
            .numbering
            .suffix
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        if suffix_text.chars().count() > 1
            || suffix_text
                .chars()
                .any(|value| !value.is_ascii_alphabetic())
        {
            self.show_error("Số phụ chỉ nhận một chữ cái a–z.", window, cx);
            return;
        }
        let suffix = suffix_text.chars().next();
        let Some(issue_date) = chrono::NaiveDate::parse_from_str(
            self.numbering.date.read(cx).value().trim(),
            "%Y-%m-%d",
        )
        .ok() else {
            self.show_error(
                "Ngày ban hành không hợp lệ. Dùng dạng YYYY-MM-DD.",
                window,
                cx,
            );
            return;
        };
        let summary = self.numbering.summary.read(cx).value().trim().to_owned();
        if summary.is_empty() {
            self.show_error("Nhập trích yếu văn bản.", window, cx);
            return;
        }
        if !self.numbering.editing.is_some()
            && !store
                .document_number_available(number, suffix, None)
                .unwrap_or(false)
        {
            self.show_error("Số văn bản đã được sử dụng.", window, cx);
            return;
        }
        if self.numbering.file.as_ref().is_some_and(|path| {
            std::fs::metadata(path).map_or(true, |metadata| {
                metadata.len() == 0 || metadata.len() > 32 * 1024 * 1024
            })
        }) {
            self.show_error("Tệp cần có dung lượng từ 1 byte đến 32 MB.", window, cx);
            return;
        }
        if self.numbering.editing.is_none()
            && ![
                "pdf", "doc", "docx", "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff",
            ]
            .contains(
                &path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
            )
        {
            self.show_error("Tệp chỉ nhận ảnh, Word hoặc PDF.", window, cx);
            return;
        }
        let case_id = if let Some(editing) = &self.numbering.editing {
            editing.case_id
        } else if self.numbering.quick_case {
            let name = self.numbering.case_name.read(cx).value().trim().to_owned();
            let subject_id = self
                .numbering
                .case_subject
                .read(cx)
                .selected_value()
                .copied();
            match store.create_incomplete_case(&name, subject_id, &self.ledger) {
                Ok(case) => {
                    let id = case.id;
                    self.ledger.cases.push(case);
                    id
                }
                Err(error) => {
                    self.show_error(error.to_string(), window, cx);
                    return;
                }
            }
        } else {
            let selected = self.numbering.case.read(cx).selected_value().copied();
            let Some(case) = self
                .ledger
                .cases
                .iter()
                .find(|case| Some(case.id) == selected && !case.trashed)
                .cloned()
            else {
                self.show_error("Chọn vụ việc trước khi cấp số.", window, cx);
                return;
            };
            case.id
        };
        let document = crate::domain::NumberedDocument {
            id: self
                .numbering
                .editing
                .as_ref()
                .map_or_else(Id::new_v4, |document| document.id),
            case_id,
            number,
            suffix,
            issue_date,
            summary,
            notes: self.numbering.notes.read(cx).value().trim().to_owned(),
            file_name: String::new(),
            relative_path: String::new(),
        };
        if self.numbering.editing.is_some() {
            match store.update_numbered_document(&document, self.numbering.file.as_deref()) {
                Ok(()) => {
                    self.numbering.editing = None;
                    self.numbering.file = None;
                    if let Ok(ledger) = store.load() {
                        self.ledger = ledger;
                        self.refresh_numbering_cases(case_id, window, cx);
                    }
                    self.banner = Some("Đã cập nhật thông tin văn bản.".into());
                    cx.notify();
                }
                Err(error) => self.show_error(error.to_string(), window, cx),
            }
            return;
        }
        match store.save_numbered_document(document, &path) {
            Ok(_) => {
                self.numbering.file = None;
                self.numbering.quick_case = false;
                if let Ok(next_number) = store.next_document_number() {
                    self.numbering.number.update(cx, |state, cx| {
                        state.set_value(next_number.to_string(), window, cx)
                    });
                }
                self.numbering
                    .suffix
                    .update(cx, |state, cx| state.set_value(String::new(), window, cx));
                self.numbering
                    .summary
                    .update(cx, |state, cx| state.set_value(String::new(), window, cx));
                self.numbering
                    .notes
                    .update(cx, |state, cx| state.set_value(String::new(), window, cx));
                if let Ok(ledger) = store.load() {
                    self.ledger = ledger;
                    self.refresh_lookups(cx);
                    self.refresh_numbering_cases(case_id, window, cx);
                }
                self.banner = Some("Đã cấp số văn bản và lưu tệp vào hồ sơ vụ việc.".into());
                cx.notify();
            }
            Err(error) => {
                if self.numbering.quick_case {
                    let _ = store.discard_incomplete_case(case_id);
                    self.ledger.cases.retain(|case| case.id != case_id);
                }
                self.show_error(error.to_string(), window, cx)
            }
        }
    }

    fn edit_numbered_document(
        &mut self,
        document: crate::domain::NumberedDocument,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.numbering.editing = Some(document.clone());
        self.numbering.number.update(cx, |state, cx| {
            state.set_value(document.number.to_string(), window, cx)
        });
        self.numbering.suffix.update(cx, |state, cx| {
            state.set_value(
                document
                    .suffix
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                window,
                cx,
            )
        });
        self.numbering.date.update(cx, |state, cx| {
            state.set_value(document.issue_date.to_string(), window, cx)
        });
        self.numbering.summary.update(cx, |state, cx| {
            state.set_value(document.summary, window, cx)
        });
        self.numbering
            .notes
            .update(cx, |state, cx| state.set_value(document.notes, window, cx));
        cx.notify();
    }

    fn refresh_numbering_cases(
        &mut self,
        selected_case: Id,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = case_picker_options(&self.ledger);
        self.numbering.case.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(items), window, cx);
            state.set_selected_value(&selected_case, window, cx);
        });
        self.numbering.case_subject.update(cx, |state, cx| {
            state.set_items(
                SearchableVec::new(subject_picker_options(&self.ledger)),
                window,
                cx,
            );
        });
    }

    fn delete_numbered_document(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.local_store.clone() else {
            return;
        };
        match store.delete_numbered_document(id) {
            Ok(()) => {
                if let Ok(ledger) = store.load() {
                    self.ledger = ledger;
                    self.refresh_lookups(cx);
                }
                self.banner = Some("Đã xóa lần cấp số và tệp liên quan.".into());
                cx.notify();
            }
            Err(error) => self.show_error(error.to_string(), window, cx),
        }
    }

    fn confirm_delete_numbered_document(
        &self,
        id: Id,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child("Xóa lần cấp số này?"))
                        .child(DialogDescription::new().child(
                            "Số sẽ được giải phóng và tệp văn bản gắn với lần cấp số sẽ bị xóa.",
                        )),
                )
                .child(DialogContent::new())
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("cancel-delete-numbered-document")
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete-numbered-document")
                                .danger()
                                .label("Xóa số và tệp")
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        window.close_dialog(cx);
                                        owner
                                            .update(cx, |shell, cx| {
                                                shell.delete_numbered_document(id, window, cx)
                                            })
                                            .ok();
                                    }
                                }),
                        ),
                )
        });
    }

    fn export_numbered_document(&mut self, id: Id, window: &Window, cx: &Context<Self>) {
        let Some(store) = self.local_store.clone() else {
            return;
        };
        let Some(document) = store
            .numbered_documents()
            .ok()
            .and_then(|documents| documents.into_iter().find(|document| document.id == id))
        else {
            return;
        };
        let source = store
            .path()
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join(&document.relative_path);
        let destination =
            cx.prompt_for_new_path(std::path::Path::new("."), Some(&document.file_name));
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(path))) = destination.await else {
                return;
            };
            let result = std::fs::copy(source, path).map(|_| ());
            owner
                .update_in(cx, |shell, window, cx| match result {
                    Ok(()) => {
                        shell.banner = Some("Đã lưu bản sao tệp văn bản.".into());
                        cx.notify();
                    }
                    Err(error) => shell.show_error(error.to_string(), window, cx),
                })
                .ok();
        })
        .detach();
    }

    fn child_page(&self, child: Child, width: Pixels, cx: &Context<Self>) -> impl IntoElement {
        let columns = if width < cx.theme().font_size * 37.0 {
            1
        } else {
            2
        };
        let (body, footer) = match child {
            Child::Record | Child::EditCase(_) => {
                let (body, footer) = self.render_record(columns, cx);
                (body, Some(footer))
            }
            Child::AddSubject | Child::EditSubject(_) => {
                let (body, footer) = self.render_add_subject(columns, cx);
                (body, Some(footer))
            }
            Child::Subject(id) => (self.render_subject(id, cx), None),
            Child::Case(id, tab) => (self.render_case_detail(id, tab, cx), None),
        };
        let busy = self.form_busy();
        let header = widgets::scene_bar(cx)
            .child(
                Button::new("back")
                    .ghost()
                    .compact()
                    .icon(IconName::ArrowLeft)
                    .accessibility_label("Quay lại")
                    .tooltip(format!("Quay lại {}", self.navigation.parent_label()))
                    .disabled(busy)
                    .on_click(cx.listener(|shell, _, window, cx| shell.back(window, cx))),
            )
            .child(widgets::scene_title(child.label()))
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
            .child(widgets::scene_body(&self.scroll, body))
            .when_some(footer, |view, footer| view.child(footer))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.navigation.page();
        let viewport = window.viewport_size();
        let rem = cx.theme().font_size;
        let compact_sidebar = compact_sidebar(viewport.width, rem);
        let short = viewport.height < rem * 31.0;
        let sidebar_width = sidebar_panel_width(self.sidebar_panes.read(cx), rem);
        let width = if compact_sidebar {
            workspace_width(viewport.width, rem)
        } else {
            (viewport.width - sidebar_width - rem * 2.0).max(px(0.0))
        };
        let title = self.navigation.child().map_or(page.label(), Child::label);
        let content = match self.navigation.child() {
            Some(child) => self.child_page(child, width, cx).into_any_element(),
            None => self.root_page(width, cx),
        };
        let sidebar = self.sidebar(compact_sidebar, window, cx).into_any_element();
        let workspace = div().id("workspace").flex_1().min_w_0().h_full().child(
            v_flex()
                .id("page-content")
                .test_support()
                .aria_label(title)
                .track_focus(&self.content_focus)
                .size_full()
                .min_h_0()
                .min_w_0()
                .when(compact_sidebar, |page| page.p_2())
                .when(!compact_sidebar, |page| page.p_4())
                .when(short, |page| page.py_2())
                .gap_2()
                .when_some(self.banner.clone(), |this, banner| {
                    this.child(gpui_kit::component::alert::Alert::error(
                        "route-error",
                        banner,
                    ))
                })
                .child(content),
        );
        let main_regions = if compact_sidebar {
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
        let local_time =
            Utc::now().with_timezone(&FixedOffset::east_opt(7 * 3600).expect("valid offset"));
        v_flex()
            .id("desktop-shell")
            .key_context("LedgerShell")
            .size_full()
            .text_color(cx.theme().foreground)
            .bg(cx.theme().background)
            .on_action(cx.listener(|shell, _: &GoBack, window, cx| shell.back(window, cx)))
            .child(main_regions)
            .when(!short, |shell| {
                shell.child(
                    StatusBar::new()
                        .flex_none()
                        .left(
                            div()
                                .id("data-mode")
                                .test_support()
                                .aria_label("Cơ sở dữ liệu cục bộ")
                                .child("Cơ sở dữ liệu cục bộ"),
                        )
                        .right(caption(
                            format!("Ngoại tuyến  ·  {}", local_time.format("%d/%m/%Y")),
                            cx,
                        )),
                )
            })
    }
}
