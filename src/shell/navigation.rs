use crate::domain::Id;
use gpui_kit::assets::IconName;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Cases,
    Subjects,
    Measures,
    NumberedDocuments,
    Trash,
    Settings,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Dashboard,
        Self::Cases,
        Self::Subjects,
        Self::Measures,
        Self::NumberedDocuments,
        Self::Trash,
    ];

    pub const fn icon(self) -> IconName {
        match self {
            Self::Dashboard => IconName::LayoutDashboard,
            Self::Cases => IconName::BookOpenText,
            Self::Subjects => IconName::Users,
            Self::Measures => IconName::Gavel,
            Self::NumberedDocuments => IconName::FileText,
            Self::Trash => IconName::Trash,
            Self::Settings => IconName::Settings,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "nav-dashboard",
            Self::Cases => "nav-cases",
            Self::Subjects => "nav-subjects",
            Self::Measures => "nav-measures",
            Self::NumberedDocuments => "nav-numbered-documents",
            Self::Trash => "nav-trash",
            Self::Settings => "nav-settings",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Tổng quan",
            Self::Cases => "Sổ vụ việc",
            Self::Subjects => "Đối tượng",
            Self::Measures => "Biện pháp áp dụng",
            Self::NumberedDocuments => "Cấp số văn bản",
            Self::Trash => "Thùng rác",
            Self::Settings => "Cài đặt",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CaseTab {
    #[default]
    Overview,
    Minutes,
    Decision,
    Documents,
}

impl CaseTab {
    pub const ALL: [Self; 4] = [
        Self::Overview,
        Self::Minutes,
        Self::Decision,
        Self::Documents,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Tổng quan",
            Self::Minutes => "BB VPHC",
            Self::Decision => "QĐ XPHC",
            Self::Documents => "Tài liệu",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|tab| *tab == self)
            .expect("valid case tab")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Child {
    Record,
    NumberDocument,
    EditNumberedDocument,
    Case(Id, CaseTab),
    EditCase(Id),
    AddSubject,
    EditSubject(Id),
    Subject(Id),
}

impl Child {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Record => "Ghi sổ vụ việc",
            Self::NumberDocument => "Cấp số mới",
            Self::EditNumberedDocument => "Sửa thông tin cấp số",
            Self::Case(_, _) => "Chi tiết vụ việc",
            Self::EditCase(_) => "Sửa vụ việc",
            Self::AddSubject => "Thêm đối tượng",
            Self::EditSubject(_) => "Sửa đối tượng",
            Self::Subject(_) => "Chi tiết đối tượng",
        }
    }
}

#[derive(Debug, Default)]
pub struct Navigation {
    page: Page,
    children: Vec<Child>,
}

impl Navigation {
    pub fn page(&self) -> Page {
        self.page
    }

    pub(super) fn children(&self) -> &[Child] {
        &self.children
    }

    pub fn child(&self) -> Option<Child> {
        self.children.last().copied()
    }

    pub fn select(&mut self, page: Page) {
        self.page = page;
        self.children.clear();
    }

    pub fn open(&mut self, child: Child) {
        self.children.push(child);
    }

    pub fn back(&mut self) -> Option<Child> {
        self.children.pop()
    }

    pub fn parent_label(&self) -> &'static str {
        self.children
            .iter()
            .rev()
            .nth(1)
            .map_or(self.page.label(), |child| child.label())
    }

    pub fn set_case_tab(&mut self, tab: CaseTab) {
        if let Some(Child::Case(_, selected)) = self.children.last_mut() {
            *selected = tab;
        }
    }
}
