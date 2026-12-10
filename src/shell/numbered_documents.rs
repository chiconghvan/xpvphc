use super::forms::{FieldSpec, Fields, Kind};
use super::navigation::{CaseTab, Child};
use super::table::{Header, LedgerTable, Row};
use super::widgets::{caption, form_footer, placeholder, scene_header};
use super::{
    CasePickerOption, Shell, SubjectPickerOption, case_picker_options, subject_picker_options,
};
use crate::OpenSelectedRecord;
use crate::domain::{DocumentBook, FieldError, Id, NumberedDocument, lookup_key};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    dialog::{DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    form::{Field, Form},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    notification::Notification,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, ExternalPaths, FocusHandle, Focusable,
    InputEvent as PlatformInputEvent, SharedString, Subscription, TestSupportExt, Window, div,
};
use std::path::{Path, PathBuf};

const COLUMNS: &[Header] = &[
    Header("number", "Số văn bản", 8.0, false),
    Header("book", "Sổ văn bản", 15.0, false),
    Header("date", "Ngày ban hành", 10.0, false),
    Header("summary", "Trích yếu", 24.0, false),
    Header("case", "Vụ việc", 22.0, false),
];

const FIELDS: [FieldSpec; 6] = [
    FieldSpec::new("case-name", "Tên vụ việc", Kind::Text).required(),
    FieldSpec::new("number", "Số chính", Kind::Text).required(),
    FieldSpec::new("suffix", "Số phụ", Kind::Text),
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
    books: Vec<DocumentBook>,
    book_name: Entity<InputState>,
    book_error: Option<SharedString>,
    error: Option<SharedString>,
    create_focus: FocusHandle,
}

impl NumberedDocuments {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        Self {
            table: cx.new(|cx| {
                TableState::new(LedgerTable::new(COLUMNS), window, cx).row_selectable(true)
            }),
            search: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Tìm số văn bản, sổ, trích yếu hoặc vụ việc")
            }),
            documents: Vec::new(),
            books: Vec::new(),
            book_name: cx.new(|cx| InputState::new(window, cx)),
            book_error: None,
            error: None,
            create_focus: cx.focus_handle().tab_stop(true),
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
    case: Entity<SelectState<SearchableVec<CasePickerOption>>>,
    pub(super) case_subject: Entity<SelectState<SearchableVec<SubjectPickerOption>>>,
    quick_case: bool,
    fields: Fields,
    errors: Vec<FieldError>,
    file: Option<PathBuf>,
    choosing_file: bool,
    pub(super) busy: bool,
    file_focus: FocusHandle,
    editing: Option<NumberedDocument>,
}

fn display_number(document: &NumberedDocument) -> String {
    match document.suffix {
        Some(suffix) => format!("{}/{suffix}", document.number),
        None => document.number.to_string(),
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
                if let TableEvent::DoubleClickedRow(ix) = event
                    && let Some(id) = table
                        .read(cx)
                        .delegate()
                        .rows
                        .get(*ix)
                        .map(|row| row.target)
                {
                    shell.open_numbered_case(id, window, cx);
                }
                cx.notify();
            },
        ));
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

    fn refresh_numbered_rows(&mut self, selected: Option<Id>, cx: &mut Context<Self>) {
        let list = &self.numbered_documents;
        let query = lookup_key(list.search.read(cx).value().as_ref());
        let rows: Vec<_> = list
            .documents
            .iter()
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
                let number = display_number(document);
                if !lookup_key(&format!(
                    "{number} {book_label} {} {case_label}",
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
                        book_label.into(),
                        document.issue_date.format("%d/%m/%Y").to_string().into(),
                        document.summary.clone().into(),
                        case_label.into(),
                    ],
                })
            })
            .collect();
        let selected = rows.iter().position(|row| Some(row.target) == selected);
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

    fn numbered_document(&self, id: Id) -> Option<&NumberedDocument> {
        self.numbered_documents
            .documents
            .iter()
            .find(|document| document.id == id)
    }

    fn open_numbered_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(document) = self.numbered_document(id)
            && self.ledger.case(document.case_id).is_some()
        {
            self.open(Child::Case(document.case_id, CaseTab::Overview), window, cx);
        }
    }

    pub(super) fn render_numbered_documents(&self, cx: &Context<Self>) -> AnyElement {
        let list = &self.numbered_documents;
        let selected = list.selected(cx).and_then(|id| self.numbered_document(id));
        let count = list.table.read(cx).delegate().rows.len();
        let error = list.error.as_ref().or(list.book_error.as_ref());
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap_2()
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
                v_flex()
                    .gap_2()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        Input::new(&list.search)
                            .id("numbered-document-search")
                            .aria_label("Tìm văn bản")
                            .w_full(),
                    )
                    .child(self.numbered_document_commands(selected, cx))
                    .child(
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
                            .child(if count == 0 {
                                placeholder("Không có kết quả", "Thay đổi từ khóa để tìm lại.")
                                    .into_any_element()
                            } else {
                                DataTable::new(&list.table)
                                    .accessibility_label("Danh sách văn bản đã cấp số")
                                    .into_any_element()
                            }),
                    )
                    .child(caption(format!("{count} văn bản"), cx))
                    .into_any_element()
            })
            .into_any_element()
    }

    fn numbered_document_commands(
        &self,
        selected: Option<&NumberedDocument>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let id = selected.map(|document| document.id);
        let owner = cx.weak_entity();
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("open-numbered-case")
                    .label("Mở vụ việc")
                    .disabled(
                        selected
                            .is_none_or(|document| self.ledger.case(document.case_id).is_none()),
                    )
                    .on_click(cx.listener(move |shell, _, window, cx| {
                        if let Some(id) = id {
                            shell.open_numbered_case(id, window, cx);
                        }
                    })),
            )
            .child(
                Button::new("numbered-document-actions")
                    .outline()
                    .label("Thao tác")
                    .icon(IconName::ChevronDown)
                    .disabled(id.is_none())
                    .dropdown_menu(move |menu, _, _| {
                        let Some(id) = id else { return menu };
                        let edit_owner = owner.clone();
                        let export_owner = owner.clone();
                        let delete_owner = owner.clone();
                        menu.item(PopupMenuItem::new("Sửa thông tin").on_click(
                            move |_, window, cx| {
                                let _ = edit_owner.update(cx, |shell, cx| {
                                    shell
                                        .numbered_documents
                                        .table
                                        .read(cx)
                                        .focus_handle(cx)
                                        .focus(window, cx);
                                    shell.start_numbering(Some(id), window, cx);
                                });
                            },
                        ))
                        .item(
                            PopupMenuItem::new("Lưu tệp…").on_click(move |_, window, cx| {
                                let _ = export_owner.update(cx, |shell, cx| {
                                    shell.export_numbered_document(id, window, cx)
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Xóa số…").danger().on_click(
                                move |_, window, cx| {
                                    let _ = delete_owner.update(cx, |shell, cx| {
                                        shell.confirm_delete_numbered_document(id, window, cx)
                                    });
                                },
                            ),
                        )
                    }),
            )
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
                chrono::Local::now().date_naive().to_string(),
                String::new(),
                String::new(),
            )
        };
        let fields = Fields::new(
            FIELDS,
            &[
                ("number", &number),
                ("suffix", &suffix),
                ("date", &date),
                ("summary", &summary),
                ("notes", &notes),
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
        self.numbering = Some(NumberingDraft {
            id: Id::new_v4(),
            book,
            suggested_book_id: book_id,
            _book_subscription: book_subscription,
            case: cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(case_picker_options(&self.ledger)),
                    None,
                    window,
                    cx,
                )
                .searchable(true)
            }),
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

    pub(super) fn render_document_books(&self, cx: &Context<Self>) -> AnyElement {
        if self.local_store.is_none() {
            return placeholder(
                "Chưa kết nối kho dữ liệu",
                "Mở kho dữ liệu cục bộ để tạo sổ văn bản.",
            )
            .into_any_element();
        }
        let list = &self.numbered_documents;
        v_flex()
            .gap_4()
            .w_full()
            .child(
                Form::vertical().child(
                    Field::new().label("Tên sổ văn bản").required(true).child(
                        Input::new(&list.book_name)
                            .id("new-document-book-name")
                            .aria_label("Tên sổ văn bản")
                            .w_full(),
                    ),
                ),
            )
            .child(
                div().child(
                    Button::new("create-document-book")
                        .icon(IconName::Plus)
                        .label("Tạo sổ văn bản")
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.create_document_book(window, cx)
                        })),
                ),
            )
            .when_some(list.book_error.clone(), |view, error| {
                view.child(Alert::error("document-books-error", error))
            })
            .children(list.books.iter().map(|book| {
                v_flex()
                    .id(book.id.to_string())
                    .w_full()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(document_book_label(book))
            }))
            .into_any_element()
    }

    fn create_document_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = &self.local_store else {
            return;
        };
        let name = self.numbered_documents.book_name.read(cx).value();
        match store.create_document_book(&name) {
            Ok(book) => {
                self.banner = None;
                self.numbered_documents.book_name.update(cx, |state, cx| {
                    state.set_value(String::new(), window, cx);
                });
                self.reload_document_books(cx);
                window.push_notification(
                    Notification::success(format!("Đã tạo sổ {}.", document_book_label(&book))),
                    cx,
                );
            }
            Err(error) => {
                self.show_error(error.to_string(), window, cx);
                self.numbered_documents
                    .book_name
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
            }
        }
    }

    pub(super) fn render_numbering_form(
        &self,
        columns: usize,
        cx: &Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let draft = self.numbering.as_ref().expect("numbering form has a draft");
        let editing = draft.editing.is_some();
        let field = |key| {
            draft
                .fields
                .field_with_disabled(key, None, columns, &draft.errors, draft.busy)
        };
        let case = if let Some(document) = &draft.editing {
            let label = self
                .ledger
                .case(document.case_id)
                .map(|case| format!("{} — {}", case.code, case.display_name()))
                .unwrap_or_else(|| "Không tìm thấy vụ việc".into());
            Form::vertical()
                .child(Field::new().label("Vụ việc").child(div().child(label)))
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
                Form::vertical().w_full().child(
                    Field::new()
                        .label("Sổ văn bản")
                        .required(!editing)
                        .child(if editing {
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
                        }),
                ),
            )
            .when(!editing, |view| {
                view.child(
                    Checkbox::new("quick-create-case")
                        .checked(draft.quick_case)
                        .label("Tạo nhanh vụ việc mới")
                        .disabled(draft.busy)
                        .on_click(cx.listener(|shell, checked: &bool, _, cx| {
                            if let Some(draft) = &mut shell.numbering {
                                draft.quick_case = *checked;
                            }
                            cx.notify();
                        })),
                )
            })
            .child(case)
            .child(
                Form::vertical().columns(columns).w_full().children(
                    ["number", "suffix", "date", "summary", "notes"]
                        .into_iter()
                        .map(field),
                ),
            )
            .child(self.numbering_attachment(draft, cx));
        let footer = form_footer(cx)
            .child(
                Button::new("cancel-numbered-document")
                    .outline()
                    .label("Hủy")
                    .disabled(draft.busy)
                    .on_click(cx.listener(|shell, _, window, cx| shell.back(window, cx))),
            )
            .child(
                Button::new("issue-numbered-document")
                    .primary()
                    .label(if editing {
                        "Lưu thay đổi"
                    } else {
                        "Cấp số"
                    })
                    .disabled(draft.choosing_file)
                    .loading(draft.busy)
                    .on_click(cx.listener(|shell, _, window, cx| {
                        shell.issue_numbered_document(window, cx)
                    })),
            );
        (body.into_any_element(), footer.into_any_element())
    }

    fn numbering_attachment(&self, draft: &NumberingDraft, cx: &Context<Self>) -> impl IntoElement {
        let file_name = draft
            .file
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| {
                draft
                    .editing
                    .as_ref()
                    .map(|document| document.file_name.clone())
            });
        let replacement = draft.file.is_some();
        let hint = if draft.editing.is_some() {
            "Tối đa 32 MB."
        } else {
            "PDF, Word hoặc ảnh. Tối đa 32 MB."
        };
        Form::vertical().w_full().child(
            Field::new()
                .label("Tệp văn bản")
                .required(draft.editing.is_none())
                .child(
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
                        .on_drop(cx.listener(|shell, paths: &ExternalPaths, _, cx| {
                            shell.accept_numbered_file(paths.paths(), cx)
                        }))
                        .child(caption(
                            if file_name.is_some() {
                                "Thả tệp để thay thế"
                            } else {
                                "Thả tệp vào đây"
                            },
                            cx,
                        ))
                        .child(caption(hint, cx))
                        .when_some(file_name.clone(), |view, name| {
                            view.child(div().min_w_0().child(name))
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
                                            "Đổi tệp…"
                                        } else {
                                            "Chọn tệp…"
                                        })
                                        .track_focus(&draft.file_focus)
                                        .disabled(draft.busy)
                                        .loading(draft.choosing_file)
                                        .on_click(cx.listener(|shell, _, window, cx| {
                                            shell.choose_numbered_file(window, cx)
                                        })),
                                )
                                .when(replacement, |row| {
                                    row.child(
                                        Button::new("remove-numbered-file")
                                            .outline()
                                            .label("Bỏ tệp đã chọn")
                                            .disabled(draft.busy)
                                            .on_click(cx.listener(|shell, _, _, cx| {
                                                if let Some(draft) = &mut shell.numbering {
                                                    draft.file = None;
                                                    draft.errors.retain(|error| {
                                                        error.field != "attachment"
                                                    });
                                                }
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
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

    fn accept_numbered_file(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let Some(draft) = &mut self.numbering else {
            return;
        };
        if draft.busy {
            return;
        }
        draft.errors.retain(|error| error.field != "attachment");
        let error = match paths {
            [path] => match file_error(path, draft.editing.is_some()) {
                None => {
                    draft.file = Some(path.clone());
                    None
                }
                error => error,
            },
            _ => Some("Chọn một tệp văn bản mỗi lần."),
        };
        if let Some(message) = error {
            draft.errors.push(FieldError {
                field: "attachment",
                message,
            });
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
            multiple: false,
            prompt: Some("Chọn tệp văn bản".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let result = prompt.await;
            let _ = owner.update_in(cx, |shell, _, cx| {
                let Some(draft) = shell
                    .numbering
                    .as_mut()
                    .filter(|draft| draft.id == draft_id)
                else {
                    return;
                };
                draft.choosing_file = false;
                match result {
                    Ok(Ok(Some(paths))) => shell.accept_numbered_file(&paths, cx),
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
        if draft.choosing_file || draft.busy {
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
        let case_name = draft.fields.value("case-name", cx);
        let selected_case = draft
            .case
            .read(cx)
            .selected_value()
            .copied()
            .filter(|id| self.ledger.case(*id).is_some_and(|case| !case.trashed));
        let mut validation = crate::domain::Validation::default();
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
        validation.require(
            "attachment",
            editing.is_some() || draft.file.is_some(),
            "Chọn tệp văn bản.",
        );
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
                field => draft.fields.focus(field, window, cx),
            }
            cx.notify();
            return;
        }
        let quick_case = draft.quick_case;
        let subject = draft.case_subject.read(cx).selected_value().copied();
        let is_editing = editing.is_some();
        let id = editing.map_or_else(Id::new_v4, |document| document.id);
        let mut document = NumberedDocument {
            id,
            book_id,
            case_id: editing
                .map(|document| document.case_id)
                .or(selected_case)
                .unwrap_or_default(),
            number: number.expect("validated number"),
            suffix,
            issue_date: issue_date.expect("validated date"),
            summary,
            notes: draft.fields.value("notes", cx),
            file_name: String::new(),
            relative_path: String::new(),
        };
        let ledger = self.ledger.clone();
        let file = draft.file.clone();
        let numbered = display_number(&document);
        let book_label = self
            .numbered_documents
            .books
            .iter()
            .find(|book| book.id == book_id)
            .map(document_book_label)
            .unwrap_or_default();
        draft.busy = true;
        self.run_job(
            move || {
                if quick_case {
                    document.case_id = store
                        .create_incomplete_case(&case_name, subject, &ledger)?
                        .id;
                }
                let saved = if is_editing {
                    store.update_numbered_document(&document, file.as_deref())
                } else {
                    store
                        .save_numbered_document(
                            document.clone(),
                            file.as_deref().expect("validated file"),
                        )
                        .map(|_| ())
                };
                if saved.is_err() && quick_case {
                    store.discard_incomplete_case(document.case_id)?;
                }
                saved.map(|_| store.load())
            },
            move |shell, result, window, cx| {
                if let Some(draft) = &mut shell.numbering {
                    draft.busy = false;
                }
                match result {
                    Ok(reloaded) => {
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
                        if !is_editing && shell.numbered_documents.selected(cx) != Some(id) {
                            shell.numbered_documents.search.update(cx, |state, cx| {
                                state.set_value(String::new(), window, cx);
                            });
                            shell.refresh_numbered_rows(Some(id), cx);
                        }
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
                    Err(error) => shell.show_error(error.to_string(), window, cx),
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
        match store.delete_numbered_document(id) {
            Ok(()) => {
                if let Ok(ledger) = store.load() {
                    self.ledger = ledger;
                    self.refresh_lookups(cx);
                }
                self.reload_numbered_documents(None, cx);
                window.push_notification(
                    Notification::success("Đã xóa lần cấp số và tệp liên quan."),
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
        let title = format!("Xóa số văn bản {}?", display_number(document));
        let description = self
            .numbered_documents
            .books
            .iter()
            .find(|book| book.id == document.book_id)
            .map(|book| {
                format!(
                    "Số sẽ được giải phóng trong sổ {} và tệp gắn với lần cấp số sẽ bị xóa.",
                    document_book_label(book)
                )
            })
            .unwrap_or_else(|| "Số sẽ được giải phóng và tệp gắn với lần cấp số sẽ bị xóa.".into());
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
        let Some(document) = self.numbered_document(id) else {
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
                        window.push_notification(
                            Notification::success("Đã lưu bản sao tệp văn bản."),
                            cx,
                        );
                    }
                    Err(error) => shell.show_error(error.to_string(), window, cx),
                })
                .ok();
        })
        .detach();
    }
}
