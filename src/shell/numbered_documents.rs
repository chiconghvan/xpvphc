mod import;
mod scan_bundle;

use super::files::{FileSource, FileTarget};
use super::forms::{FieldSpec, Fields, Kind};
use super::navigation::{CaseTab, Child, Page};
use super::table::{Header, LedgerTable, Row};
use super::widgets::{caption, details, placeholder, scene_header};
use super::{
    CasePickerOption, Shell, SubjectPickerOption, case_picker_options, subject_picker_options,
};
use crate::domain::{
    DocumentBook, FieldError, Id, NumberedDocument, NumberedDocumentKind, lookup_key,
};
use crate::{HideLookupPreview, OpenSelectedRecord, ShowLookupPreview};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, Selectable, Sizable, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    dialog::{DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    form::{Field, Form},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    notification::Notification,
    resizable::ResizableState,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, ExternalPaths, FocusHandle, Focusable, FontWeight,
    InputEvent as PlatformInputEvent, Pixels, SharedString, Subscription, TestSupportExt, Window,
    div, rems,
};
use import::AttachmentImport;
use std::path::{Path, PathBuf};

const COLUMNS: &[Header] = &[
    Header("number", "Số văn bản", 7.0, false),
    Header("kind", "Loại văn bản", 9.0, false),
    Header("book", "Sổ văn bản", 12.0, false),
    Header("date", "Ngày ban hành", 9.0, false),
    Header("case", "Vụ việc", 17.0, false),
    Header("summary", "Trích yếu", 19.0, false),
];

const DOCUMENT_KIND_LABELS: &[&str] = &[
    NumberedDocumentKind::Minutes.label(),
    NumberedDocumentKind::Decision.label(),
    NumberedDocumentKind::ViolationMinutes.label(),
    NumberedDocumentKind::SanctionDecision.label(),
    NumberedDocumentKind::Other.label(),
];

const KIND_FIELD: FieldSpec = FieldSpec::new(
    "numbering-kind",
    "Loại văn bản",
    Kind::Select(DOCUMENT_KIND_LABELS),
)
.required();

const FIELDS: [FieldSpec; 6] = [
    FieldSpec::new("case-name", "Tên vụ việc", Kind::Text).required(),
    FieldSpec::new("number", "Số chính", Kind::Text)
        .compact(8.0)
        .required(),
    FieldSpec::new("suffix", "Số phụ", Kind::Text).compact(8.0),
    FieldSpec::new("date", "Ngày ban hành", Kind::Date).required(),
    FieldSpec::new("summary", "Trích yếu", Kind::Text)
        .required()
        .wide(),
    FieldSpec::new("notes", "Ghi chú", Kind::Long).wide(),
];

pub(super) struct NumberedDocuments {
    table: Entity<TableState<LedgerTable>>,
    search: Entity<InputState>,
    documents: Vec<NumberedDocument>,
    book_filter: Option<Id>,
    kind_filter: Option<NumberedDocumentKind>,
    pub(super) books: Vec<DocumentBook>,
    pub(super) book_error: Option<SharedString>,
    error: Option<SharedString>,
    create_focus: FocusHandle,
    preview_open: bool,
    panes: Entity<ResizableState>,
}

impl NumberedDocuments {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        Self {
            table: cx.new(|cx| {
                TableState::new(LedgerTable::new(COLUMNS), window, cx).row_selectable(true)
            }),
            search: cx.new(|cx| {
                InputState::new(window, cx).placeholder("Tìm số, loại, sổ, trích yếu hoặc vụ việc")
            }),
            documents: Vec::new(),
            book_filter: None,
            kind_filter: None,
            books: Vec::new(),
            book_error: None,
            error: None,
            create_focus: cx.focus_handle().tab_stop(true),
            preview_open: false,
            panes: cx.new(|_| ResizableState::default()),
        }
    }

    fn selected(&self, cx: &gpui_kit::App) -> Option<Id> {
        let table = self.table.read(cx);
        table
            .selected_row()
            .and_then(|ix| table.delegate().rows.get(ix))
            .map(|row| row.target)
    }
}

impl SelectItem for DocumentBook {
    type Value = Id;

    fn title(&self) -> SharedString {
        document_book_label(self).into()
    }

    fn value(&self) -> &Id {
        &self.id
    }
}

fn document_book_label(book: &DocumentBook) -> String {
    format!("{} · {}", book.code, book.name)
}

type BookSelect = SearchableVec<DocumentBook>;

pub(super) struct NumberingDraft {
    id: Id,
    book: Entity<SelectState<BookSelect>>,
    suggested_book_id: Id,
    _book_subscription: Subscription,
    _import_subscriptions: Vec<Subscription>,
    case: Entity<SelectState<SearchableVec<CasePickerOption>>>,
    pub(super) case_subject: Entity<SelectState<SearchableVec<SubjectPickerOption>>>,
    quick_case: bool,
    fields: Fields,
    errors: Vec<FieldError>,
    file: Option<PathBuf>,
    prepared_file: Option<tempfile::TempPath>,
    selected_files: Vec<PathBuf>,
    preparing_file: bool,
    attachment_import: AttachmentImport,
    choosing_file: bool,
    pub(super) busy: bool,
    file_focus: FocusHandle,
    pub(super) editing: Option<NumberedDocument>,
}

impl NumberingDraft {
    pub(super) fn snapshot(&self, cx: &gpui_kit::App) -> Vec<String> {
        let mut snapshot = self.fields.snapshot(cx);
        snapshot.extend([
            self.book
                .read(cx)
                .selected_value()
                .map(ToString::to_string)
                .unwrap_or_default(),
            self.case
                .read(cx)
                .selected_value()
                .map(ToString::to_string)
                .unwrap_or_default(),
            self.case_subject
                .read(cx)
                .selected_value()
                .map(ToString::to_string)
                .unwrap_or_default(),
            self.quick_case.to_string(),
            self.file
                .as_ref()
                .map(|file| file.to_string_lossy().into_owned())
                .unwrap_or_default(),
            self.selected_files.len().to_string(),
        ]);
        snapshot
    }
}

fn file_error(path: &Path, editing: bool) -> Option<&'static str> {
    match path.metadata() {
        Ok(metadata) if metadata.is_file() && (1..=32 * 1024 * 1024).contains(&metadata.len()) => {}
        Ok(_) => return Some("Chọn một tệp có dung lượng từ 1 byte đến 32 MB."),
        Err(_) => return Some("Không đọc được tệp. Hãy chọn lại tệp văn bản."),
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    (!editing
        && ![
            "pdf", "doc", "docx", "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff",
        ]
        .contains(&extension.as_str()))
    .then_some("Chọn tệp PDF, Word hoặc ảnh.")
}

impl Shell {
    pub(super) fn subscribe_numbered_documents(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.subscriptions.push(cx.subscribe_in(
            &self.numbered_documents.search,
            window,
            |shell, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    shell.refresh_numbered_rows(shell.numbered_documents.selected(cx), cx);
                }
            },
        ));
        self.subscriptions.push(cx.subscribe_in(
            &self.numbered_documents.table,
            window,
            |shell, table, event: &TableEvent, window, cx| {
                if let TableEvent::ColumnWidthsChanged(widths) = event {
                    table.update(cx, |table, _| table.delegate_mut().remember_widths(widths));
                    return;
                }
                match event {
                    // TableState also emits SelectRow when restoring selection after a search.
                    TableEvent::SelectRow(_)
                        if table.read(cx).focus_handle(cx).is_focused(window) =>
                    {
                        shell.numbered_documents.preview_open = true;
                    }
                    TableEvent::DoubleClickedRow(ix) => {
                        if let Some(row) = table.read(cx).delegate().rows.get(*ix) {
                            shell.open_numbered_case(row.target, window, cx);
                        }
                    }
                    _ => return,
                }
                cx.notify();
            },
        ));
    }

    pub(super) fn case_has_linked_numbers(&self, id: Id) -> Option<bool> {
        self.numbered_documents.error.is_none().then(|| {
            self.numbered_documents
                .documents
                .iter()
                .any(|document| document.case_id == id)
        })
    }

    pub(super) fn reload_numbered_documents(
        &mut self,
        selected: Option<Id>,
        cx: &mut Context<Self>,
    ) {
        self.reload_document_books(cx);
        let list = &mut self.numbered_documents;
        match self
            .local_store
            .as_ref()
            .map(|store| store.numbered_documents())
            .transpose()
        {
            Ok(documents) => {
                list.documents = documents.unwrap_or_default();
                list.error = None;
            }
            Err(error) => {
                list.documents.clear();
                list.error = Some(error.to_string().into());
            }
        }
        self.refresh_numbered_rows(selected, cx);
    }

    pub(super) fn reload_document_books(&mut self, cx: &mut Context<Self>) {
        let list = &mut self.numbered_documents;
        match self
            .local_store
            .as_ref()
            .map(|store| store.document_books())
            .transpose()
        {
            Ok(books) => {
                list.books = books.unwrap_or_default();
                list.book_error = None;
            }
            Err(error) => {
                list.books.clear();
                list.book_error = Some(error.to_string().into());
            }
        }
        cx.notify();
    }

    pub(super) fn refresh_numbered_rows(&mut self, selected: Option<Id>, cx: &mut Context<Self>) {
        let list = &mut self.numbered_documents;
        let query = lookup_key(list.search.read(cx).value().as_ref());
        let rows: Vec<_> = list
            .documents
            .iter()
            .filter(|document| {
                list.book_filter.is_none_or(|id| document.book_id == id)
                    && list
                        .kind_filter
                        .is_none_or(|kind| document.kind == Some(kind))
            })
            .filter_map(|document| {
                let case = self.ledger.case(document.case_id);
                let case_label = case
                    .map(|case| format!("{} — {}", case.code, case.display_name()))
                    .unwrap_or_else(|| "Không tìm thấy vụ việc".into());
                let book_label = list
                    .books
                    .iter()
                    .find(|book| book.id == document.book_id)
                    .map(document_book_label)
                    .unwrap_or_else(|| "Không tìm thấy sổ".into());
                let number = document.display_number();
                let kind = document.kind_label();
                if !lookup_key(&format!(
                    "{number} {kind} {book_label} {} {case_label}",
                    document.summary
                ))
                .contains(&query)
                {
                    return None;
                }
                Some(Row {
                    target: document.id,
                    key: format!("numbered-document-{}", document.id).into(),
                    cells: vec![
                        number.into(),
                        kind.into(),
                        book_label.into(),
                        document.issue_date.format("%d/%m/%Y").to_string().into(),
                        case_label.into(),
                        document.summary.clone().into(),
                    ],
                })
            })
            .collect();
        let selected = rows.iter().position(|row| Some(row.target) == selected);
        if selected.is_none() {
            list.preview_open = false;
        }
        list.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            table.refresh(cx);
            if let Some(ix) = selected {
                table.set_selected_row(ix, cx);
            } else {
                table.clear_selection(cx);
            }
        });
        cx.notify();
    }

    pub(super) fn numbered_document(&self, id: Id) -> Option<&NumberedDocument> {
        self.numbered_documents
            .documents
            .iter()
            .find(|document| document.id == id)
    }

    pub(super) fn numbered_documents_for_case(
        &self,
        id: Id,
    ) -> impl Iterator<Item = &NumberedDocument> {
        self.numbered_documents
            .documents
            .iter()
            .filter(move |document| document.case_id == id)
    }

    pub(super) fn numbered_document_for_attachment(
        &self,
        case_id: Id,
        attachment_id: Id,
    ) -> Option<&NumberedDocument> {
        self.numbered_documents_for_case(case_id)
            .find(|document| document.attachment_id == Some(attachment_id))
    }

    pub(super) fn document_book_code(&self, id: Id) -> Option<&str> {
        self.numbered_documents
            .books
            .iter()
            .find(|book| book.id == id)
            .map(|book| book.code.as_str())
    }

    fn open_numbered_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(document) = self.numbered_document(id)
            && self.ledger.case(document.case_id).is_some()
        {
            self.open(Child::Case(document.case_id, CaseTab::Overview), window, cx);
        }
    }

    fn set_numbered_preview(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let list = &mut self.numbered_documents;
        let selected = list.selected(cx).is_some();
        list.preview_open = open && selected;
        if selected {
            list.table.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            list.search.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn render_numbered_documents(
        &self,
        width: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let list = &self.numbered_documents;
        let selected = list.selected(cx).and_then(|id| self.numbered_document(id));
        let open = list.preview_open && selected.is_some();
        let count = list.table.read(cx).delegate().rows.len();
        let error = list.error.as_ref().or(list.book_error.as_ref());
        let compact = width < cx.theme().font_size * 42.;
        let owner = cx.weak_entity();
        let books = list.books.clone();
        let book_filter = Button::new("numbered-book-filter")
            .small()
            .outline()
            .icon(IconName::BookOpenText)
            .tooltip("Lọc theo sổ văn bản")
            .accessibility_label("Lọc theo sổ văn bản")
            .selected(list.book_filter.is_some())
            .when(!compact, |button| button.label("Sổ văn bản"))
            .dropdown_menu(move |menu, _, _| {
                std::iter::once((None, "Tất cả sổ".to_owned()))
                    .chain(
                        books
                            .iter()
                            .map(|book| (Some(book.id), document_book_label(book))),
                    )
                    .fold(menu, |menu, (id, name)| {
                        let owner = owner.clone();
                        menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                            let _ = owner.update(cx, |shell, cx| {
                                shell.numbered_documents.book_filter = id;
                                let selected = shell.numbered_documents.selected(cx);
                                shell.refresh_numbered_rows(selected, cx);
                            });
                        }))
                    })
            });
        let owner = cx.weak_entity();
        let kind_filter = Button::new("numbered-kind-filter")
            .small()
            .outline()
            .icon(IconName::FileText)
            .tooltip("Lọc theo loại văn bản")
            .accessibility_label("Lọc theo loại văn bản")
            .selected(list.kind_filter.is_some())
            .when(!compact, |button| button.label("Loại văn bản"))
            .dropdown_menu(move |menu, _, _| {
                std::iter::once((None, "Tất cả loại văn bản"))
                    .chain(
                        NumberedDocumentKind::ALL
                            .into_iter()
                            .map(|kind| (Some(kind), kind.label())),
                    )
                    .fold(menu, |menu, (kind, name)| {
                        let owner = owner.clone();
                        menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                            let _ = owner.update(cx, |shell, cx| {
                                shell.numbered_documents.kind_filter = kind;
                                let selected = shell.numbered_documents.selected(cx);
                                shell.refresh_numbered_rows(selected, cx);
                            });
                        }))
                    })
            });
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap_2()
            .when(open && error.is_none(), |view| {
                view.key_context("LookupPreviewOpen").on_action(cx.listener(
                    |shell, _: &HideLookupPreview, window, cx| {
                        shell.set_numbered_preview(false, window, cx)
                    },
                ))
            })
            .child(
                scene_header("Cấp số văn bản", cx).child(
                    Button::new("new-numbered-document")
                        .icon(IconName::Plus)
                        .label("Cấp số mới")
                        .track_focus(&list.create_focus)
                        .disabled(self.local_store.is_none() || error.is_some())
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.numbered_documents.create_focus.focus(window, cx);
                            shell.start_numbering(None, window, cx)
                        })),
                ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Input::new(&list.search)
                            .id("numbered-document-search")
                            .aria_label("Tìm văn bản")
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(book_filter)
                    .child(kind_filter)
                    .when(!open && selected.is_some(), |toolbar| {
                        toolbar.child(
                            Button::new("show-numbered-document-preview")
                                .small()
                                .outline()
                                .icon(IconName::ChevronLeft)
                                .tooltip("Xem nhanh")
                                .accessibility_label("Xem nhanh")
                                .when(!compact, |button| button.label("Xem nhanh"))
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.set_numbered_preview(true, window, cx)
                                })),
                        )
                    }),
            )
            .child(if let Some(error) = error {
                v_flex()
                    .gap_2()
                    .child(Alert::error(
                        "numbered-documents-error",
                        format!("Không tải được danh sách. {error}"),
                    ))
                    .child(
                        Button::new("retry-numbered-documents")
                            .label("Thử lại")
                            .on_click(cx.listener(|shell, _, _, cx| {
                                shell.reload_numbered_documents(None, cx)
                            })),
                    )
                    .into_any_element()
            } else if self.local_store.is_none() {
                placeholder(
                    "Chưa kết nối kho dữ liệu",
                    "Mở kho dữ liệu cục bộ trong Cài đặt để cấp số văn bản.",
                )
                .into_any_element()
            } else if list.documents.is_empty() {
                placeholder(
                    "Chưa có văn bản được cấp số",
                    "Chọn Cấp số mới để ghi văn bản đầu tiên.",
                )
                .into_any_element()
            } else {
                let results = v_flex().gap_2().flex_1().min_h_0().min_w_0().child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .key_context("LedgerLookup")
                        .on_action(cx.listener(|shell, _: &OpenSelectedRecord, window, cx| {
                            if let Some(id) = shell.numbered_documents.selected(cx) {
                                shell.open_numbered_case(id, window, cx);
                            }
                        }))
                        .on_action(cx.listener(|shell, _: &ShowLookupPreview, window, cx| {
                            shell.set_numbered_preview(true, window, cx);
                        }))
                        .child(if count == 0 {
                            placeholder("Không có kết quả", "Thay đổi từ khóa để tìm lại.")
                                .into_any_element()
                        } else {
                            DataTable::new(&list.table)
                                .accessibility_label("Danh sách văn bản đã cấp số")
                                .into_any_element()
                        }),
                );
                let preview = selected
                    .filter(|_| open)
                    .map(|document| self.numbered_document_preview(document, cx))
                    .unwrap_or_else(|| div().into_any_element());

                v_flex()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(Self::preview_workspace(
                        Page::NumberedDocuments,
                        width,
                        results,
                        open,
                        &list.panes,
                        preview,
                        cx,
                    ))
                    .into_any_element()
            })
            .into_any_element()
    }

    fn numbered_document_preview(
        &self,
        document: &NumberedDocument,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = document.id;
        let case = self.ledger.case(document.case_id);
        let book = self
            .numbered_documents
            .books
            .iter()
            .find(|book| book.id == document.book_id);
        let body = v_flex()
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
                            .child(format!("Số {}", document.display_number())),
                    )
                    .child(
                        Button::new("preview-edit-numbered-document")
                            .small()
                            .ghost()
                            .icon(IconName::Pencil)
                            .accessibility_label("Sửa thông tin cấp số")
                            .tooltip("Sửa thông tin cấp số")
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell
                                    .numbered_documents
                                    .table
                                    .read(cx)
                                    .focus_handle(cx)
                                    .focus(window, cx);
                                shell.start_numbering(Some(id), window, cx);
                            })),
                    )
                    .child(
                        Button::new("preview-save-numbered-document")
                            .small()
                            .ghost()
                            .icon(IconName::Download)
                            .accessibility_label("Lưu tệp")
                            .tooltip("Lưu tệp…")
                            .disabled(document.relative_path.is_empty())
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.export_numbered_document(id, window, cx)
                            })),
                    )
                    .child(
                        Button::new("preview-delete-numbered-document")
                            .small()
                            .ghost()
                            .icon(IconName::Trash)
                            .accessibility_label("Xóa số văn bản")
                            .tooltip("Xóa số văn bản…")
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.confirm_delete_numbered_document(id, window, cx)
                            })),
                    ),
            )
            .child(
                Button::new("open-numbered-case")
                    .small()
                    .self_start()
                    .label("Mở vụ việc")
                    .track_focus(&self.preview_focus)
                    .disabled(case.is_none())
                    .on_click(cx.listener(move |shell, _, window, cx| {
                        shell.preview_focus.focus(window, cx);
                        shell.open_numbered_case(id, window, cx);
                    })),
            )
            .child(
                details([
                    ("Loại văn bản", document.kind_label().into()),
                    (
                        "Sổ văn bản",
                        book.map_or_else(|| "Không tìm thấy sổ".into(), document_book_label),
                    ),
                    ("Ngày cấp số", document.numbering_date_label()),
                    (
                        "Ngày ban hành",
                        document.issue_date.format("%d/%m/%Y").to_string(),
                    ),
                    ("Trích yếu", document.summary.clone()),
                    (
                        "Vụ việc",
                        case.map_or_else(
                            || "Không tìm thấy vụ việc".into(),
                            |case| format!("{} — {}", case.code, case.display_name()),
                        ),
                    ),
                    (
                        "Tệp văn bản",
                        if document.relative_path.is_empty() {
                            "Chưa có tệp".into()
                        } else {
                            document.file_name.clone()
                        },
                    ),
                    ("Ghi chú", document.notes.clone()),
                ])
                .label_width(rems(8.0)),
            );
        self.lookup_preview(
            "numbered-document-preview",
            Button::new("hide-numbered-document-preview").on_click(
                cx.listener(|shell, _, window, cx| shell.set_numbered_preview(false, window, cx)),
            ),
            body.into_any_element(),
            cx,
        )
        .into_any_element()
    }

    fn start_numbering(&mut self, id: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = &self.local_store else {
            return;
        };
        let editing = id.and_then(|id| self.numbered_document(id)).cloned();
        let book_index = if let Some(document) = &editing {
            self.numbered_documents
                .books
                .iter()
                .position(|book| book.id == document.book_id)
        } else {
            self.numbered_documents.books.first().map(|_| 0)
        };
        let Some(book_index) = book_index else {
            self.show_error("Không tìm thấy sổ văn bản.", window, cx);
            return;
        };
        let book_id = self.numbered_documents.books[book_index].id;
        let (number, suffix, date, summary, notes) = if let Some(document) = &editing {
            (
                document.number.to_string(),
                document
                    .suffix
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                document.issue_date.to_string(),
                document.summary.clone(),
                document.notes.clone(),
            )
        } else {
            let number = match store.next_document_number(book_id) {
                Ok(number) => number,
                Err(error) => {
                    self.show_error(error.to_string(), window, cx);
                    return;
                }
            };
            (
                number.to_string(),
                String::new(),
                crate::now_in_vietnam().date_naive().to_string(),
                String::new(),
                String::new(),
            )
        };
        let kind_placeholder = if editing
            .as_ref()
            .is_some_and(|document| document.kind.is_none())
        {
            "Chưa phân loại"
        } else {
            "Chọn loại văn bản"
        };
        let fields = Fields::new(
            FIELDS
                .into_iter()
                .chain([KIND_FIELD.placeholder(kind_placeholder)]),
            &[
                ("number", &number),
                ("suffix", &suffix),
                ("date", &date),
                ("summary", &summary),
                ("notes", &notes),
                (
                    "numbering-kind",
                    editing.as_ref().map_or("", NumberedDocument::kind_label),
                ),
            ],
            window,
            cx,
        );
        let child = if editing.is_some() {
            Child::EditNumberedDocument
        } else {
            Child::NumberDocument
        };
        let book = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(self.numbered_documents.books.clone()),
                Some(IndexPath::new(book_index)),
                window,
                cx,
            )
        });
        let book_subscription = cx.subscribe_in(
            &book,
            window,
            |shell, _, event: &SelectEvent<BookSelect>, window, cx| {
                if let SelectEvent::Confirm(Some(id)) = event {
                    shell.use_document_book(*id, window, cx);
                }
            },
        );
        let case = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(case_picker_options(&self.ledger)),
                None,
                window,
                cx,
            )
            .searchable(true)
        });
        let kind = fields.select("numbering-kind");
        let import_subscriptions = vec![
            cx.subscribe_in(
                &kind,
                window,
                |shell, _, _: &SelectEvent<Vec<SharedString>>, window, cx| {
                    shell.numbering_import_scope_changed(window, cx);
                },
            ),
            cx.subscribe_in(
                &case,
                window,
                |shell, _, _: &SelectEvent<SearchableVec<CasePickerOption>>, window, cx| {
                    shell.numbering_import_scope_changed(window, cx);
                },
            ),
        ];
        self.numbering = Some(NumberingDraft {
            id: Id::new_v4(),
            book,
            suggested_book_id: book_id,
            _book_subscription: book_subscription,
            _import_subscriptions: import_subscriptions,
            case,
            case_subject: cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(subject_picker_options(&self.ledger)),
                    None,
                    window,
                    cx,
                )
                .searchable(true)
            }),
            quick_case: false,
            fields,
            errors: Vec::new(),
            file: None,
            prepared_file: None,
            selected_files: Vec::new(),
            preparing_file: false,
            attachment_import: AttachmentImport::default(),
            choosing_file: false,
            busy: false,
            file_focus: cx.focus_handle().tab_stop(true),
            editing,
        });
        self.open(child, window, cx);
    }

    fn use_document_book(&mut self, book_id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(store), Some(draft)) = (&self.local_store, &mut self.numbering) else {
            return;
        };
        if draft.suggested_book_id == book_id || draft.busy || draft.editing.is_some() {
            return;
        }
        match store.next_document_number(book_id) {
            Ok(number) => {
                self.banner = None;
                draft.suggested_book_id = book_id;
                draft
                    .fields
                    .set_text("number", number.to_string(), window, cx);
                draft.errors.retain(|error| error.field != "number");
                cx.notify();
            }
            Err(error) => {
                let current = draft.suggested_book_id;
                draft.book.update(cx, |state, cx| {
                    state.set_selected_value(&current, window, cx)
                });
                self.show_error(error.to_string(), window, cx);
            }
        }
    }

    pub(super) fn render_numbering_form(
        &self,
        columns: usize,
        cx: &Context<Self>,
    ) -> (AnyElement, Button) {
        let draft = self.numbering.as_ref().expect("numbering form has a draft");
        let editing = draft.editing.is_some();
        let case = if let Some(document) = &draft.editing {
            let label = self
                .ledger
                .case(document.case_id)
                .map(|case| format!("{} — {}", case.code, case.display_name()))
                .unwrap_or_else(|| "Không tìm thấy vụ việc".into());
            Form::vertical()
                .w_full()
                .columns(columns)
                .child(Field::new().label("Vụ việc").child(div().child(label)))
                .child(
                    Field::new()
                        .label("Ngày cấp số")
                        .child(div().child(document.numbering_date_label())),
                )
                .into_any_element()
        } else if draft.quick_case {
            let related_subject = Field::new().label("Đối tượng liên quan").child(
                Select::new(&draft.case_subject)
                    .id("numbering-case-subject")
                    .accessibility_label("Đối tượng liên quan")
                    .disabled(draft.busy)
                    .placeholder("Tìm và chọn đối tượng…")
                    .w_full(),
            );
            v_flex()
                .gap_2()
                .child(
                    Form::vertical()
                        .columns(columns)
                        .w_full()
                        .child(
                            draft
                                .fields
                                .field("case-name", None, columns, &draft.errors),
                        )
                        .child(related_subject),
                )
                .child(
                    div().child(
                        Button::new("numbering-add-subject")
                            .icon(IconName::Plus)
                            .label("Thêm đối tượng…")
                            .disabled(draft.busy)
                            .track_focus(&self.add_subject_focus)
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.add_subject_focus.focus(window, cx);
                                shell.open(Child::AddSubject, window, cx);
                            })),
                    ),
                )
                .into_any_element()
        } else {
            Form::vertical()
                .w_full()
                .child(
                    Field::new()
                        .label("Vụ việc")
                        .required(true)
                        .child(
                            Select::new(&draft.case)
                                .id("numbering-case")
                                .accessibility_label("Vụ việc")
                                .disabled(draft.busy)
                                .placeholder("Tìm theo mã, tên vụ việc hoặc đối tượng")
                                .w_full(),
                        )
                        .when_some(
                            draft.errors.iter().find(|error| error.field == "case"),
                            |field, error| {
                                let message = error.message;
                                field.description_fn(move |_, cx| {
                                    div().text_color(cx.theme().danger).child(message)
                                })
                            },
                        ),
                )
                .into_any_element()
        };
        let body = v_flex()
            .w_full()
            .gap_4()
            .child(
                draft.fields.wrap_for_reveal(
                    "numbering-kind",
                    Form::vertical()
                        .w_full()
                        .columns(columns)
                        .child(Field::new().label("Sổ văn bản").required(!editing).child(
                            if editing {
                                div()
                                    .child(
                                        draft
                                            .book
                                            .read(cx)
                                            .selected_value()
                                            .and_then(|id| {
                                                self.numbered_documents
                                                    .books
                                                    .iter()
                                                    .find(|book| book.id == *id)
                                            })
                                            .map(document_book_label)
                                            .unwrap_or_else(|| "Không tìm thấy sổ".into()),
                                    )
                                    .into_any_element()
                            } else {
                                Select::new(&draft.book)
                                    .id("numbering-book")
                                    .accessibility_label("Sổ văn bản")
                                    .disabled(draft.busy)
                                    .w_full()
                                    .into_any_element()
                            },
                        ))
                        .child(draft.fields.field_with_disabled(
                            "numbering-kind",
                            None,
                            columns,
                            &draft.errors,
                            draft.busy,
                        )),
                ),
            )
            .when(!editing, |view| {
                view.child(
                    Checkbox::new("quick-create-case")
                        .checked(draft.quick_case)
                        .label("Tạo nhanh vụ việc mới")
                        .disabled(draft.busy)
                        .on_click(cx.listener(|shell, checked: &bool, window, cx| {
                            if let Some(draft) = &mut shell.numbering {
                                draft.quick_case = *checked;
                            }
                            shell.numbering_import_scope_changed(window, cx);
                            cx.notify();
                        })),
                )
            })
            .child(case)
            .child(draft.fields.grid_with_disabled(
                ["number", "suffix", "date", "summary", "notes"],
                columns,
                &draft.errors,
                draft.busy,
            ))
            .child(self.numbering_attachment(draft, cx));
        let submit = Button::new("issue-numbered-document")
            .primary()
            .label(if editing {
                "Lưu thay đổi"
            } else {
                "Cấp số"
            })
            .disabled(
                draft.choosing_file
                    || draft.busy
                    || draft.attachment_import.is_reading()
                    || self.deleting_file.is_some(),
            )
            .loading(draft.busy)
            .on_click(
                cx.listener(|shell, _, window, cx| shell.issue_numbered_document(window, cx)),
            );
        (body.into_any_element(), submit)
    }

    fn numbering_attachment(&self, draft: &NumberingDraft, cx: &Context<Self>) -> impl IntoElement {
        let file_name = (!draft.selected_files.is_empty())
            .then(|| {
                if draft.selected_files.len() == 1 {
                    draft.selected_files[0]
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    format!(
                        "{} ảnh scan · PDF {} trang",
                        draft.selected_files.len(),
                        draft.selected_files.len()
                    )
                }
            })
            .or_else(|| {
                draft
                    .file
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .or_else(|| {
                draft
                    .editing
                    .as_ref()
                    .filter(|document| !document.relative_path.is_empty())
                    .map(|document| document.file_name.clone())
            });
        let replacement = draft.file.is_some();
        let hint = if draft.editing.is_some() {
            "Không bắt buộc. Tối đa 32 MB."
        } else {
            "Không bắt buộc. PDF, Word hoặc nhiều ảnh scan. Tối đa 32 MB sau khi ghép."
        };
        Form::vertical().w_full().child(
            Field::new().label("Tệp văn bản").child(
                v_flex()
                    .id("numbering-file-drop")
                    .test_support()
                    .gap_2()
                    .p_2()
                    .min_w_0()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius)
                    .drag_over::<ExternalPaths>(|style, _, _, cx| {
                        style.bg(cx.theme().accent).border_color(cx.theme().primary)
                    })
                    .on_drag_move::<ExternalPaths>(|drag, window, cx| {
                        // GPUI 0.13 translates Finder events after updating input modality.
                        // Restore pointer hit testing when the user typed before dragging.
                        if window.last_input_was_keyboard() {
                            window.dispatch_event(drag.event.clone().to_platform_input(), cx);
                        }
                    })
                    .on_drop(cx.listener(|shell, paths: &ExternalPaths, window, cx| {
                        shell.accept_numbered_file(paths.paths(), window, cx)
                    }))
                    .child(caption(
                        if file_name.is_some() {
                            "Thả tệp để thay thế"
                        } else if draft.editing.is_some() {
                            "Chưa có tệp · có thể bổ sung sau"
                        } else {
                            "Thả tệp vào đây hoặc cấp số không kèm tệp"
                        },
                        cx,
                    ))
                    .child(caption(hint, cx))
                    .when_some(file_name.clone(), |view, name| {
                        view.child(
                            if let Some(document) = draft.editing.as_ref().filter(|_| !replacement)
                            {
                                self.file_card(
                                    format!("numbered-file-{}", document.id),
                                    name,
                                    None,
                                    self.numbered_file_source(document),
                                    FileTarget::Numbered(document.id),
                                    cx,
                                )
                                .into_any_element()
                            } else {
                                div().min_w_0().child(name).into_any_element()
                            },
                        )
                    })
                    .when(draft.selected_files.len() > 1, |view| {
                        view.child(
                            v_flex()
                                .gap_1()
                                .children(draft.selected_files.iter().enumerate().map(
                                    |(index, path)| {
                                        div().id(format!("numbered-scan-page-{index}")).child(
                                            caption(
                                                format!(
                                                    "Trang {} · {}",
                                                    index + 1,
                                                    path.file_name()
                                                        .unwrap_or_default()
                                                        .to_string_lossy()
                                                ),
                                                cx,
                                            ),
                                        )
                                    },
                                )),
                        )
                    })
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("numbered-file")
                                    .outline()
                                    .icon(IconName::Paperclip)
                                    .label(if file_name.is_some() {
                                        "Chọn tệp thay thế…"
                                    } else {
                                        "Chọn tệp hoặc nhiều ảnh…"
                                    })
                                    .track_focus(&draft.file_focus)
                                    .disabled(draft.busy || draft.preparing_file)
                                    .loading(draft.choosing_file || draft.preparing_file)
                                    .on_click(cx.listener(|shell, _, window, cx| {
                                        shell.choose_numbered_file(window, cx)
                                    })),
                            )
                            .when(replacement, |row| {
                                row.child(
                                    Button::new("remove-numbered-file")
                                        .outline()
                                        .label("Bỏ tệp đã chọn")
                                        .disabled(draft.busy || draft.preparing_file)
                                        .on_click(cx.listener(|shell, _, _, cx| {
                                            if let Some(draft) = &mut shell.numbering {
                                                draft.file = None;
                                                draft.prepared_file = None;
                                                draft.selected_files.clear();
                                                draft.attachment_import.reset();
                                                draft
                                                    .errors
                                                    .retain(|error| error.field != "attachment");
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(self.numbered_import_status(draft, cx))
                    .when_some(
                        draft
                            .errors
                            .iter()
                            .find(|error| error.field == "attachment"),
                        |view, error| {
                            view.child(div().text_color(cx.theme().danger).child(error.message))
                        },
                    ),
            ),
        )
    }

    fn accept_numbered_file(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = &mut self.numbering else {
            return;
        };
        if draft.busy || draft.preparing_file {
            return;
        }
        draft.errors.retain(|error| error.field != "attachment");
        if paths.len() > 1 {
            if paths.len() > 50 || paths.iter().any(|path| !scan_bundle::is_image(path)) {
                draft.errors.push(FieldError {
                    field: "attachment",
                    message: "Chọn tối đa 50 ảnh JPG, PNG, BMP hoặc WebP cho một văn bản.",
                });
                cx.notify();
                return;
            }
            if let Some(message) = paths.iter().find_map(|path| file_error(path, false)) {
                draft.errors.push(FieldError {
                    field: "attachment",
                    message,
                });
                cx.notify();
                return;
            }
            let id = draft.id;
            let paths = paths.to_vec();
            draft.attachment_import.reset();
            draft.preparing_file = true;
            self.run_job(
                { let paths = paths.clone(); move || scan_bundle::combine(&paths) },
                move |shell, result, window, cx| {
                    let Some(draft) = shell.numbering.as_mut().filter(|draft| draft.id == id && draft.preparing_file) else { return; };
                    draft.preparing_file = false;
                    match result {
                        Ok(temp) => {
                            draft.file = Some(temp.to_path_buf());
                            draft.prepared_file = Some(temp);
                            draft.selected_files = paths;
                            shell.start_numbered_import(window, cx);
                        }
                        Err(_) => draft.errors.push(FieldError { field: "attachment", message: "Không ghép được ảnh scan thành PDF. Kiểm tra ảnh và dung lượng 32 MB." }),
                    }
                    cx.notify();
                }, window, cx,
            );
        } else if let [path] = paths {
            match file_error(path, draft.editing.is_some()) {
                None => {
                    draft.file = Some(path.clone());
                    draft.prepared_file = None;
                    draft.selected_files = vec![path.clone()];
                    self.start_numbered_import(window, cx);
                }
                Some(message) => draft.errors.push(FieldError {
                    field: "attachment",
                    message,
                }),
            }
        }
        cx.notify();
    }

    fn choose_numbered_file(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.numbering else {
            return;
        };
        let draft_id = draft.id;
        draft.choosing_file = true;
        let prompt = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Chọn tệp văn bản hoặc nhiều ảnh scan".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let result = prompt.await;
            let _ = owner.update_in(cx, |shell, window, cx| {
                let Some(draft) = shell
                    .numbering
                    .as_mut()
                    .filter(|draft| draft.id == draft_id)
                else {
                    return;
                };
                draft.choosing_file = false;
                match result {
                    Ok(Ok(Some(paths))) => shell.accept_numbered_file(&paths, window, cx),
                    Ok(Ok(None)) => {}
                    _ => {
                        draft.errors.retain(|error| error.field != "attachment");
                        draft.errors.push(FieldError {
                            field: "attachment",
                            message: "Không mở được hộp chọn tệp. Hãy thử lại.",
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn issue_numbered_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(store), Some(draft)) = (self.local_store.clone(), &mut self.numbering) else {
            return;
        };
        if draft.choosing_file
            || draft.preparing_file
            || draft.busy
            || draft.attachment_import.is_reading()
            || self.deleting_file.is_some()
        {
            return;
        }
        self.banner = None;
        let Some(book_id) = draft.book.read(cx).selected_value().copied() else {
            self.show_error("Chọn sổ văn bản.", window, cx);
            return;
        };
        let editing = draft.editing.as_ref();
        let number = draft
            .fields
            .value("number", cx)
            .parse::<u64>()
            .ok()
            .filter(|number| *number > 0);
        let suffix_text = draft.fields.value("suffix", cx).to_ascii_lowercase();
        let suffix = suffix_text.chars().next();
        let issue_date = draft.fields.selected_date("date", cx);
        let summary = draft.fields.value("summary", cx);
        let kind = draft.fields.value("numbering-kind", cx);
        let kind = NumberedDocumentKind::ALL
            .into_iter()
            .find(|value| value.label() == kind);
        let case_name = draft.fields.value("case-name", cx);
        let selected_case = draft
            .case
            .read(cx)
            .selected_value()
            .copied()
            .filter(|id| self.ledger.case(*id).is_some_and(|case| !case.trashed));
        let mut validation = crate::domain::Validation::default();
        validation.require("numbering-kind", kind.is_some(), "Chọn loại văn bản.");
        validation.require(
            "case",
            editing.is_some() || draft.quick_case || selected_case.is_some(),
            "Chọn một vụ việc.",
        );
        validation.require(
            "case-name",
            !draft.quick_case || !case_name.is_empty(),
            "Nhập tên vụ việc.",
        );
        validation.require("number", number.is_some(), "Nhập số nguyên dương.");
        validation.require(
            "suffix",
            suffix_text.len() <= 1 && suffix.is_none_or(|value| value.is_ascii_alphabetic()),
            "Nhập một chữ cái từ a đến z.",
        );
        validation.require("date", issue_date.is_some(), "Chọn ngày ban hành.");
        validation.require("summary", !summary.is_empty(), "Nhập trích yếu văn bản.");
        draft.errors = validation.finish(()).err().unwrap_or_default();
        if let Some(path) = &draft.file
            && let Some(message) = file_error(path, editing.is_some())
        {
            draft.errors.push(FieldError {
                field: "attachment",
                message,
            });
        }
        if let Some(number) = number {
            match store.document_number_available(
                book_id,
                number,
                suffix,
                editing.map(|document| document.id),
            ) {
                Ok(false) => draft.errors.push(FieldError {
                    field: "number",
                    message: "Số này đã được cấp trong sổ. Nhập số khác hoặc thêm số phụ.",
                }),
                Ok(true) => {}
                Err(error) => {
                    self.show_error(error.to_string(), window, cx);
                    return;
                }
            }
        }
        if let Some(error) = draft.errors.first() {
            match error.field {
                "case" => draft.case.read(cx).focus_handle(cx).focus(window, cx),
                "attachment" => draft.file_focus.focus(window, cx),
                field => draft.fields.focus_error(field, &self.scroll, window, cx),
            }
            cx.notify();
            return;
        }
        let quick_case = draft.quick_case;
        let subject = draft.case_subject.read(cx).selected_value().copied();
        let is_editing = editing.is_some();
        let id = editing.map_or_else(Id::new_v4, |document| document.id);
        let document = NumberedDocument {
            id,
            book_id,
            case_id: editing
                .map(|document| document.case_id)
                .or(selected_case)
                .unwrap_or_default(),
            number: number.expect("validated number"),
            suffix,
            issue_date: issue_date.expect("validated date"),
            kind,
            numbered_at: None,
            attachment_id: None,
            summary,
            notes: draft.fields.value("notes", cx),
            file_name: String::new(),
            relative_path: String::new(),
        };
        let ledger = self.ledger.clone();
        let file = draft.file.clone();
        let approved = draft.approved_import(cx).cloned();
        let numbered = document.display_number();
        let book_label = self
            .numbered_documents
            .books
            .iter()
            .find(|book| book.id == book_id)
            .map(document_book_label)
            .unwrap_or_default();
        draft.busy = true;
        let recovery_store = store.clone();
        self.run_job(
            move || {
                if is_editing {
                    store.update_numbered_document(&document, file.as_deref())?;
                } else if let (Some(approved), Some(file)) = (approved.as_ref(), file.as_deref()) {
                    store.issue_document_with_import(
                        document,
                        file,
                        quick_case.then_some((case_name.as_str(), subject, &ledger)),
                        approved,
                    )?;
                } else {
                    if quick_case {
                        if let Some(file) = file.as_deref() {
                            store.save_numbered_document_with_case(
                                document, file, &case_name, subject, &ledger,
                            )?;
                        } else {
                            store.save_numbered_document_with_case_optional(
                                document, None, &case_name, subject, &ledger,
                            )?;
                        }
                    } else {
                        store.save_numbered_document_optional(document, file.as_deref())?;
                    }
                }
                Ok::<_, crate::store::StoreError>((
                    store.load(),
                    store.retry_case_file_cleanup().is_err(),
                ))
            },
            move |shell, result, window, cx| {
                if let Some(draft) = &mut shell.numbering {
                    draft.busy = false;
                }
                match result {
                    Ok((reloaded, cleanup_pending)) => {
                        shell.file_cleanup_pending = cleanup_pending;
                        let reload_error = match reloaded {
                            Ok(ledger) => {
                                shell.ledger = ledger;
                                shell.refresh_lookups(cx);
                                None
                            }
                            Err(error) => Some(error),
                        };
                        shell.back(window, cx);
                        shell.reload_numbered_documents(Some(id), cx);
                        if shell.numbered_documents.selected(cx) != Some(id) {
                            shell.numbered_documents.search.update(cx, |state, cx| {
                                state.set_value(String::new(), window, cx);
                            });
                            shell.refresh_numbered_rows(Some(id), cx);
                        }
                        shell.numbered_documents.preview_open =
                            shell.numbered_documents.selected(cx).is_some();
                        window.push_notification(
                            Notification::success(if is_editing {
                                "Đã cập nhật thông tin văn bản.".into()
                            } else {
                                format!("Đã cấp số {numbered} trong sổ {book_label}.")
                            }),
                            cx,
                        );
                        if let Some(error) = reload_error {
                            shell.show_error(error.to_string(), window, cx);
                        }
                    }
                    Err(error) => {
                        if let Some(draft) = &mut shell.numbering {
                            use crate::store::StoreError;
                            match error {
                                StoreError::ImportSourceChanged => {
                                    draft.attachment_import.source_changed()
                                }
                                StoreError::ImportConflict(_) => {
                                    draft.attachment_import.mark_for_review()
                                }
                                _ => {}
                            }
                        }
                        if matches!(error, crate::store::StoreError::ImportConflict(_)) {
                            shell.run_job(
                                move || recovery_store.load(),
                                |shell, result, _, cx| {
                                    if let Ok(ledger) = result {
                                        shell.ledger = ledger;
                                        shell.refresh_lookups(cx);
                                    }
                                },
                                window,
                                cx,
                            );
                        }
                        shell.show_error(error.to_string(), window, cx)
                    }
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn delete_numbered_document(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.local_store.clone() else {
            return;
        };
        let had_file = self
            .numbered_document(id)
            .is_some_and(|document| !document.relative_path.is_empty());
        match store.delete_numbered_document(id) {
            Ok(()) => {
                self.file_cleanup_pending = store.retry_case_file_cleanup().is_err();
                if let Ok(ledger) = store.load() {
                    self.ledger = ledger;
                    self.refresh_lookups(cx);
                }
                self.reload_numbered_documents(None, cx);
                self.set_numbered_preview(false, window, cx);
                window.push_notification(
                    Notification::success(if had_file && !self.file_cleanup_pending {
                        "Đã xóa lần cấp số và tệp liên quan."
                    } else {
                        "Đã xóa lần cấp số."
                    }),
                    cx,
                );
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
        let Some(document) = self.numbered_document(id) else {
            return;
        };
        let number = document.display_number();
        let title = self.document_book_code(document.book_id).map_or_else(
            || format!("Xóa số {number}?"),
            |book| format!("Xóa số {number} trong sổ {book}?"),
        );
        let has_file = !document.relative_path.is_empty();
        let description = if has_file {
            format!(
                "Số sẽ được giải phóng trong sổ. Tệp «{}» cũng sẽ bị xóa.",
                document.file_name
            )
        } else {
            "Số sẽ được giải phóng trong sổ.".into()
        };
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child(title.clone()))
                        .child(DialogDescription::new().child(description.clone())),
                )
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("cancel-delete-numbered-document")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete-numbered-document")
                                .danger()
                                .label(if has_file {
                                    "Xóa số và tệp"
                                } else {
                                    "Xóa số"
                                })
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

    fn numbered_file_source(&self, document: &NumberedDocument) -> Option<FileSource> {
        let store = self.local_store.as_ref()?;
        if let Some(attachment_id) = document.attachment_id {
            return Some(FileSource::Case(
                store.clone(),
                document.case_id,
                attachment_id,
            ));
        }
        if document.relative_path.is_empty() {
            return None;
        }
        Some(FileSource::Path(
            store
                .path()
                .parent()
                .unwrap_or(Path::new("."))
                .join(&document.relative_path),
        ))
    }

    fn export_numbered_document(&self, id: Id, window: &Window, cx: &Context<Self>) {
        if let Some(document) = self.numbered_document(id)
            && let Some(source) = self.numbered_file_source(document)
        {
            self.save_file(source, &document.file_name, window, cx);
        }
    }
}

impl NumberedDocuments {
    pub(super) fn status_summary(&self, cx: &gpui_kit::App) -> String {
        if let Some(error) = self.error.as_ref().or(self.book_error.as_ref()) {
            return error.to_string();
        }
        format!(
            "{} / {} văn bản · {} sổ văn bản",
            self.table.read(cx).delegate().rows.len(),
            self.documents.len(),
            self.books.len()
        )
    }
}
