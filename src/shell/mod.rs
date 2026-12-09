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
use crate::{GoBack, HideCasePreview, OpenSelectedCase, ShowCasePreview};
use chrono::{FixedOffset, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    dialog::{DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    h_flex,
    resizable::{ResizableState, h_resizable, resizable_panel},
    scroll::ScrollableElement,
    select::{Select, SelectEvent, SelectState},
    sidebar::{Sidebar, SidebarFooter, SidebarHeader, SidebarMenu, SidebarMenuItem},
    status_bar::StatusBar,
    table::{DataTable, TableEvent, TableState},
    toolbar::Toolbar,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, Focusable, FontWeight, Pixels, ScrollHandle,
    SharedString, Subscription, TestSupportExt, Window, div, px, rems,
};
use navigation::{CaseTab, Child, Navigation, Page};
use std::collections::HashSet;
use std::rc::Rc;
use table::{Header, LedgerTable, Row};
use widgets::{caption, details, heading, metric, placeholder};

const CASE_COLS: &[Header] = &[
    Header("ordinal", "STT", 4.0, true),
    Header("code", "Mã vụ việc", 10.0, false),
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
    Header("subject_code", "Mã đối tượng", 10.0, false),
    Header("decision", "Quyết định nguồn", 13.0, false),
    Header("party", "Đối tượng", 15.0, false),
    Header("measure", "Biện pháp", 20.0, false),
    Header("group", "Nhóm", 12.0, false),
];

type SelectEntity = Entity<SelectState<Vec<SharedString>>>;

struct Lookup {
    search: Entity<InputState>,
    filter: SelectEntity,
    table: Entity<TableState<LedgerTable>>,
}

pub struct Shell {
    ledger: Ledger,
    local_store: Option<LocalStore>,
    settings: settings::AppSettings,
    sector_input: Entity<InputState>,
    new_sector_input: Entity<InputState>,
    editing_sector: Option<usize>,
    ledger_generation: u64,
    record: Option<record::RecordDraft>,
    document_draft: Option<case_detail::DocumentDraft>,
    subject_draft: Option<subjects::SubjectDraft>,
    navigation: Navigation,
    selected_case: Option<Id>,
    selected_subject: Option<Id>,
    case_preview_open: bool,
    subject_preview_open: bool,
    case_panes: Entity<ResizableState>,
    subject_panes: Entity<ResizableState>,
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
        let weak = cx.entity().downgrade();
        let lookup = |kind: Page,
                      titles: &'static [Header],
                      search_hint,
                      filters: Vec<SharedString>,
                      window: &mut Window,
                      cx: &mut Context<Self>| {
            let owner = weak.clone();
            let table = cx.new(|cx| {
                let activate_column = match kind {
                    Page::Subjects => Some(1),
                    Page::Measures => Some(2),
                    _ => None,
                };
                let activate = activate_column.map(|_| {
                    let activate: table::ActivateRow = Rc::new(move |id, window, cx| {
                        owner
                            .update(cx, |shell, cx| shell.activate_row(kind, id, window, cx))
                            .ok();
                    });
                    activate
                });
                TableState::new(
                    LedgerTable::new(titles, activate, activate_column),
                    window,
                    cx,
                )
                .row_selectable(true)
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
            "Tìm số biên bản, số quyết định hoặc đối tượng",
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
        let mut shell = Self {
            selected_case: ledger.cases.first().map(|case| case.id),
            selected_subject: ledger.subjects.first().map(|subject| subject.id),
            case_preview_open: true,
            subject_preview_open: true,
            case_panes: cx.new(|_| ResizableState::default()),
            subject_panes: cx.new(|_| ResizableState::default()),
            ledger,
            local_store,
            settings,
            sector_input,
            new_sector_input,
            editing_sector: None,
            ledger_generation: 0,
            record: None,
            document_draft: None,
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
        self.subscriptions.push(cx.subscribe_in(
            &self.cases.table,
            window,
            |shell, state, event: &TableEvent, window, cx| {
                let row = match event {
                    TableEvent::SelectRow(row) | TableEvent::DoubleClickedRow(row) => *row,
                    _ => return,
                };
                if let Some(row) = state.read(cx).delegate().rows.get(row) {
                    let id = row.target;
                    if shell.selected_case != Some(id) {
                        shell.case_preview_open = true;
                        shell.selected_case = Some(id);
                    }
                    if matches!(event, TableEvent::DoubleClickedRow(_)) {
                        shell.open(Child::Case(id, CaseTab::Overview), window, cx);
                    }
                    cx.notify();
                }
            },
        ));
        self.subscriptions.push(cx.subscribe_in(
            &self.subjects.table,
            window,
            |shell, state, event: &TableEvent, window, cx| {
                let row = match event {
                    TableEvent::SelectRow(row) | TableEvent::DoubleClickedRow(row) => *row,
                    _ => return,
                };
                if let Some(row) = state.read(cx).delegate().rows.get(row) {
                    let id = row.target;
                    shell.selected_subject = Some(id);
                    shell.subject_preview_open = true;
                    if matches!(event, TableEvent::DoubleClickedRow(_)) {
                        shell.open(Child::Subject(id), window, cx);
                    }
                    cx.notify();
                }
            },
        ));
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
                    (filter == 0
                        || self
                            .settings
                            .sectors
                            .get(filter - 1)
                            .is_some_and(|sector| sector == &case.sector))
                        && matches(&format!(
                            "{} {} {} {} {}",
                            case.code,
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
                            case.party_names(),
                            case.period.display(),
                            if case.fine() == 0 {
                                "—".into()
                            } else {
                                format!("{} ₫", money(case.fine()))
                            },
                            case.outcome.label().into(),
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
                                "{} {} {} {} {}",
                                case.code,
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

    fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let items = Page::ALL.into_iter().map(|page| {
            SidebarMenuItem::new(page.label())
                .id(page.id())
                .icon(page.icon())
                .active(page == self.navigation.page())
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.navigation.select(page);
                    shell.back_focus.clear();
                    shell.record = None;
                    shell.subject_draft = None;
                    shell.banner = None;
                    shell.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
                    cx.notify();
                }))
        });
        Sidebar::new("sidebar")
            .w_56()
            .h_full()
            .flex_none()
            .header(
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
            .child(SidebarMenu::new().children(items))
            .footer(
                SidebarFooter::new().child(
                    Button::new(Page::Settings.id())
                        .label(Page::Settings.label())
                        .icon(Page::Settings.icon())
                        .on_click(cx.listener(|shell, _, _, cx| {
                            shell.navigation.select(Page::Settings);
                            shell.back_focus.clear();
                            shell.record = None;
                            shell.subject_draft = None;
                            shell.banner = None;
                            shell.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
                            cx.notify();
                        })),
                ),
            )
    }

    fn lookup_toolbar(&self, page: Page, cx: &Context<Self>) -> Toolbar {
        let lookup = self.lookup(page);
        let filter_label = match page {
            Page::Cases => "Lĩnh vực",
            Page::Subjects => "Loại đối tượng",
            _ => "Nhóm biện pháp",
        };
        Toolbar::new(format!("lookup-toolbar-{}", page.id()))
            .small()
            .w_full()
            .content(
                div().flex_1().min_w_0().child(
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
            .content(
                div().w_48().child(
                    Select::new(&lookup.filter)
                        .small()
                        .w_full()
                        .accessibility_label(filter_label),
                ),
            )
            .when(page == Page::Cases && !self.case_preview_open, |toolbar| {
                toolbar.child(
                    Button::new("show-case-preview")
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
                    .when(page == Page::Cases, |table| {
                        table
                            .key_context("CaseLookup")
                            .on_action(cx.listener(|shell, _: &OpenSelectedCase, window, cx| {
                                if let Some(id) = shell.selected_case {
                                    shell.open(Child::Case(id, CaseTab::Overview), window, cx);
                                }
                            }))
                            .on_action(cx.listener(|shell, _: &ShowCasePreview, window, cx| {
                                shell.show_case_preview(window, cx);
                            }))
                    })
                    .child(if count == 0 {
                        placeholder(
                            "Không có kết quả",
                            "Thay đổi từ khóa hoặc bộ lọc để tìm lại.",
                        )
                        .into_any_element()
                    } else {
                        DataTable::new(&lookup.table)
                            .small()
                            .accessibility_label(title)
                            .into_any_element()
                    }),
            )
            .child(caption(format!("{count} {name}"), cx))
    }

    fn lookup_panel(
        &self,
        page: Page,
        title: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .child(self.lookup_toolbar(page, cx))
            .child(self.lookup_results(page, title, cx))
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
                        .child(DialogTitle::new().child(format!("Xóa vụ việc của {name}?")))
                        .child(
                            DialogDescription::new()
                                .child("Hồ sơ vụ việc và tài liệu đính kèm sẽ bị xóa."),
                        ),
                )
                .child(DialogContent::new())
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("cancel-delete-case")
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete-case")
                                .danger()
                                .label("Xóa")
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
        let Some(code) = self.ledger.case(id).map(|case| case.code.clone()) else {
            return;
        };
        if let Some(store) = &self.local_store {
            if let Err(error) = store.delete_case_by_code(&code) {
                self.show_error(error.to_string(), window, cx);
                return;
            }
        }
        self.ledger.cases.retain(|case| case.id != id);
        self.selected_case = self.ledger.cases.first().map(|case| case.id);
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
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(case.party_names()),
                            )
                            .child(
                                Button::new("open-case")
                                    .small()
                                    .label("Mở hồ sơ")
                                    .flex_none()
                                    .track_focus(&self.preview_focus)
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.preview_focus.focus(window, cx);
                                        shell.open(Child::Case(id, CaseTab::Overview), window, cx);
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("preview-edit-case")
                                    .outline()
                                    .label("Sửa")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.open(Child::EditCase(id), window, cx)
                                    })),
                            )
                            .child(
                                Button::new("preview-delete-case")
                                    .danger()
                                    .label("Xóa")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.confirm_delete_case(id, window, cx)
                                    })),
                            ),
                    )
                    .child(div().child(if case.behavior.is_empty() {
                        case.outcome.label().to_owned()
                    } else {
                        case.behavior.clone()
                    }))
                    .child(
                        details([
                            ("Mã vụ việc", case.code.clone()),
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
                            .outline()
                            .label("Ẩn")
                            .accessibility_label("Ẩn xem nhanh")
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

    fn cases_page(&self, cx: &Context<Self>) -> impl IntoElement {
        let total = self.ledger.cases.iter().map(|case| case.fine()).sum();
        let parties = self
            .ledger
            .cases
            .iter()
            .flat_map(|case| case.parties.iter().map(|party| party.id))
            .collect::<HashSet<_>>()
            .len();
        let decisions = self
            .ledger
            .cases
            .iter()
            .filter(|case| case.decision().is_some())
            .count();
        let summary = h_flex()
            .gap_3()
            .w_full()
            .items_stretch()
            .child(metric(
                "total-cases",
                "Vụ việc đã ghi sổ",
                self.ledger.cases.len().to_string(),
                cx,
            ))
            .child(metric(
                "total-subjects",
                "Đối tượng trong sổ",
                parties.to_string(),
                cx,
            ))
            .child(metric(
                "total-decisions",
                "Quyết định xử phạt",
                decisions.to_string(),
                cx,
            ))
            .child(metric(
                "total-fine",
                "Tiền phạt theo quyết định",
                format!("{} ₫", money(total)),
                cx,
            ));
        let rem = cx.theme().font_size;
        v_flex()
            .gap_3()
            .w_full()
            .flex_1()
            .min_h_0()
            .when(self.case_preview_open, |el| {
                el.key_context("CasePreviewOpen").on_action(cx.listener(
                    |shell, _: &HideCasePreview, window, cx| {
                        shell.hide_case_preview(window, cx);
                    },
                ))
            })
            .child(
                h_flex()
                    .justify_between()
                    .gap_4()
                    .child(heading(
                        "Sổ vụ việc",
                        "Tra cứu và ghi nhận hồ sơ vi phạm hành chính đã xử lý xong.",
                        cx,
                    ))
                    .child(
                        Button::new("record-case")
                            .icon(IconName::Plus)
                            .label("Ghi sổ vụ việc")
                            .track_focus(&self.record_focus)
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.record_focus.focus(window, cx);
                                shell.open(Child::Record, window, cx);
                            })),
                    ),
            )
            .child(summary)
            .child(gpui_kit::component::separator::Separator::horizontal())
            .child(self.lookup_toolbar(Page::Cases, cx))
            .child(
                div().flex_1().min_h_0().min_w_0().child(
                    h_resizable("case-panes")
                        .with_state(&self.case_panes)
                        .child(
                            resizable_panel().size_range(rem * 27.0..Pixels::MAX).child(
                                div()
                                    .size_full()
                                    .flex()
                                    .when(self.case_preview_open, |pane| pane.pr_2())
                                    .child(self.lookup_results(
                                        Page::Cases,
                                        "Danh sách vụ việc",
                                        cx,
                                    )),
                            ),
                        )
                        .child(
                            resizable_panel()
                                .visible(self.case_preview_open)
                                .size(rem * 21.0)
                                .size_range(rem * 17.0..rem * 28.0)
                                .fixed()
                                .child(self.case_preview(cx)),
                        ),
                ),
            )
    }

    fn subjects_workspace(&self, cx: &Context<Self>) -> impl IntoElement {
        let rem = cx.theme().font_size;
        div().flex_1().min_w_0().min_h_0().child(
            h_resizable("subject-panes")
                .with_state(&self.subject_panes)
                .child(
                    resizable_panel().size_range(rem * 27.0..Pixels::MAX).child(
                        div()
                            .size_full()
                            .flex()
                            .when(self.subject_preview_open, |pane| pane.pr_2())
                            .child(self.lookup_results(Page::Subjects, "Danh sách đối tượng", cx)),
                    ),
                )
                .child(
                    resizable_panel()
                        .visible(self.subject_preview_open)
                        .size(rem * 21.0)
                        .size_range(rem * 17.0..rem * 28.0)
                        .fixed()
                        .child(self.subject_preview(cx)),
                ),
        )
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

    fn root_page(&self, cx: &Context<Self>) -> AnyElement {
        match self.navigation.page() {
            Page::Cases => self.cases_page(cx).into_any_element(),
            Page::Subjects => v_flex()
                .gap_4()
                .flex_1()
                .min_h_0()
                .child(
                    h_flex()
                        .justify_between()
                        .gap_4()
                        .child(heading(
                            "Đối tượng",
                            "Hồ sơ cá nhân và tổ chức có liên quan đến các vụ việc đã ghi sổ.",
                            cx,
                        ))
                        .child(
                            Button::new("add-subject")
                                .icon(IconName::Plus)
                                .label("Thêm đối tượng")
                                .track_focus(&self.add_subject_focus)
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.add_subject_focus.focus(window, cx);
                                    shell.open(Child::AddSubject, window, cx);
                                })),
                        ),
                )
                .child(self.subjects_workspace(cx))
                .into_any_element(),
            Page::Measures => v_flex()
                .gap_4()
                .flex_1()
                .min_h_0()
                .child(heading(
                    "Biện pháp áp dụng",
                    "Tra đối tượng, biện pháp và quyết định xử phạt nguồn.",
                    cx,
                ))
                .child(self.lookup_panel(Page::Measures, "Biện pháp theo quyết định", cx))
                .into_any_element(),
            Page::Settings => self.render_settings(cx),
        }
    }

    fn child_page(&self, child: Child, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .w_full()
            .child(
                Button::new("back")
                    .outline()
                    .self_start()
                    .icon(IconName::ArrowLeft)
                    .label(self.navigation.parent_label())
                    .on_click(cx.listener(|shell, _, window, cx| shell.back(window, cx))),
            )
            .child(heading(child.label(), "", cx))
            .when_some(
                match child {
                    Child::Record | Child::EditCase(_) => Some(self.render_record(cx)),
                    Child::AddSubject | Child::EditSubject(_) => Some(self.render_add_subject(cx)),
                    Child::Subject(id) => Some(self.render_subject(id, cx)),
                    Child::Case(id, tab) => Some(self.render_case_detail(id, tab, cx)),
                },
                |view, details| view.child(details),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.navigation.page();
        let table_workspace = self.navigation.child().is_none()
            && matches!(page, Page::Cases | Page::Subjects | Page::Measures);
        let title = self.navigation.child().map_or(page.label(), Child::label);
        let content = match self.navigation.child() {
            Some(child) => self.child_page(child, cx).into_any_element(),
            None => self.root_page(cx),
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
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(self.sidebar(cx))
                    .child(
                        div()
                            .id("page-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .when(!table_workspace, |el| {
                                el.overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .vertical_scrollbar(&self.scroll)
                            })
                            .child(
                                v_flex()
                                    .id("page-content")
                                    .test_support()
                                    .aria_label(title)
                                    .track_focus(&self.content_focus)
                                    .w_full()
                                    .min_w_0()
                                    .when(table_workspace, |el| el.h_full().min_h_0())
                                    .p_4()
                                    .gap_3()
                                    .when_some(self.banner.clone(), |this, banner| {
                                        this.child(gpui_kit::component::alert::Alert::error(
                                            "route-error",
                                            banner,
                                        ))
                                    })
                                    .child(content),
                            ),
                    ),
            )
            .child(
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
    }
}
