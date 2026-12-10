use super::{Shell, widgets::placeholder};
use crate::domain::{DEFAULT_DOCUMENT_BOOK_ID, Id};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    form::{Field, Form},
    h_flex,
    input::{Input, InputState},
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Stateful, WeakEntity, Window, div,
};

#[derive(Clone)]
enum Item {
    Sector(String),
    Book(Id),
}

struct CatalogRow {
    item: Item,
    name: String,
    code: String,
    delete_reason: Option<&'static str>,
}

struct CatalogTable {
    books: bool,
    owner: WeakEntity<Shell>,
    rows: Vec<CatalogRow>,
}

impl TableDelegate for CatalogTable {
    fn columns_count(&self, _: &App) -> usize {
        if self.books { 3 } else { 2 }
    }
    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, cx: &App) -> Column {
        let (id, title, width) = match (self.books, col) {
            (true, 0) => ("catalog-code", "Mã sổ", 6.),
            (true, 1) => ("catalog-name", "Tên sổ", 20.),
            (false, 0) => ("catalog-name", "Tên lĩnh vực", 18.),
            _ => ("catalog-actions", "Thao tác", 7.),
        };
        let column = Column::new(id, title).width(cx.theme().font_size * width);
        if id == "catalog-actions" {
            column.fixed_right().resizable(false)
        } else {
            column
        }
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<gpui_kit::Div> {
        div().id(match &self.rows[row].item {
            Item::Sector(name) => SharedString::from(format!("sector-{name}")),
            Item::Book(id) => SharedString::from(format!("book-{id}")),
        })
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        let row = self.rows.get(row)?;
        match (self.books, col) {
            (true, 0) => Some(row.code.clone().into()),
            (true, 1) | (false, 0) => Some(row.name.clone().into()),
            _ => row.delete_reason.map(Into::into),
        }
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let item = &self.rows[row];
        let owner = self.owner.clone();
        let edit = item.item.clone();
        let delete = item.item.clone();
        let name = item.name.clone();
        let label = if self.books { "sổ" } else { "lĩnh vực" };
        match (self.books, col) {
            (true, 0) => div().child(item.code.clone()).into_any_element(),
            (true, 1) | (false, 0) => div().truncate().child(name).into_any_element(),
            _ => {
                let delete_owner = owner.clone();
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("catalog-edit")
                            .small()
                            .outline()
                            .icon(IconName::Pencil)
                            .accessibility_label(format!("Sửa {label} {name}"))
                            .tooltip(format!("Sửa {label}"))
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |shell, cx| {
                                    shell.edit_catalog(Some(edit.clone()), None, window, cx)
                                });
                            }),
                    )
                    .child(
                        Button::new("catalog-delete")
                            .small()
                            .outline()
                            .icon(IconName::Trash)
                            .accessibility_label(format!("Xóa {label} {name}"))
                            .tooltip(
                                item.delete_reason
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| format!("Xóa {label}")),
                            )
                            .disabled(item.delete_reason.is_some())
                            .on_click(move |_, window, cx| {
                                let _ = delete_owner.update(cx, |shell, cx| {
                                    shell.confirm_catalog_delete(delete.clone(), window, cx)
                                });
                            }),
                    )
                    .into_any_element()
            }
        }
    }
}

pub(super) struct Catalogs {
    sectors: Entity<TableState<CatalogTable>>,
    books: Entity<TableState<CatalogTable>>,
    input: Entity<InputState>,
    error: Option<SharedString>,
}

impl Catalogs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        let owner = cx.weak_entity();
        let mut table = |books| {
            cx.new(|cx| {
                TableState::new(
                    CatalogTable {
                        books,
                        owner: owner.clone(),
                        rows: Vec::new(),
                    },
                    window,
                    cx,
                )
            })
        };
        let sectors = table(false);
        let books = table(true);
        Self {
            sectors,
            books,
            input: cx.new(|cx| InputState::new(window, cx)),
            error: None,
        }
    }
}

impl Shell {
    pub(super) fn refresh_catalogs(&mut self, cx: &mut Context<Self>) {
        let sectors = self
            .settings
            .sectors
            .iter()
            .map(|name| CatalogRow {
                item: Item::Sector(name.clone()),
                name: name.clone(),
                code: String::new(),
                delete_reason: None,
            })
            .collect();
        let books = self
            .numbered_documents
            .books
            .iter()
            .map(|book| CatalogRow {
                item: Item::Book(book.id),
                name: book.name.clone(),
                code: book.code.clone(),
                delete_reason: if book.id == DEFAULT_DOCUMENT_BOOK_ID {
                    Some("Sổ mặc định được giữ để lưu văn bản cũ.")
                } else {
                    match self
                        .local_store
                        .as_ref()
                        .map(|store| store.can_delete_document_book(book.id))
                    {
                        Some(Ok(true)) => None,
                        Some(Ok(false)) => Some("Sổ đã có văn bản cấp số."),
                        _ => Some("Chưa xác minh được trạng thái của sổ."),
                    }
                },
            })
            .collect();
        for (table, rows) in [
            (&self.catalogs.sectors, sectors),
            (&self.catalogs.books, books),
        ] {
            table.update(cx, |table, cx| {
                table.delegate_mut().rows = rows;
                table.refresh(cx);
            });
        }
    }

    pub(super) fn render_catalog(&self, books: bool, cx: &Context<Self>) -> AnyElement {
        if books && self.local_store.is_none() {
            return placeholder(
                "Chưa kết nối kho dữ liệu",
                "Mở kho dữ liệu cục bộ để quản lý sổ văn bản.",
            )
            .into_any_element();
        }
        let (title, add, table) = if books {
            ("Sổ văn bản", "Tạo sổ văn bản", &self.catalogs.books)
        } else {
            ("Lĩnh vực xử phạt", "Thêm lĩnh vực", &self.catalogs.sectors)
        };
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                h_flex().justify_end().child(
                    Button::new(if books {
                        "add-document-book"
                    } else {
                        "add-sector"
                    })
                    .icon(IconName::Plus)
                    .accessibility_label(add)
                    .tooltip(add)
                    .on_click(cx.listener(move |shell, _, window, cx| {
                        shell.edit_catalog(None, Some(books), window, cx)
                    })),
                ),
            )
            .when_some(
                books
                    .then(|| self.numbered_documents.book_error.clone())
                    .flatten(),
                |view, error| view.child(Alert::error("document-books-error", error)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(DataTable::new(table).accessibility_label(title)),
            )
            .into_any_element()
    }

    fn catalog_name(&self, item: &Item) -> Option<String> {
        match item {
            Item::Sector(name) => self
                .settings
                .sectors
                .iter()
                .find(|sector| *sector == name)
                .cloned(),
            Item::Book(id) => self
                .numbered_documents
                .books
                .iter()
                .find(|book| book.id == *id)
                .map(|book| book.name.clone()),
        }
    }

    fn edit_catalog(
        &mut self,
        item: Option<Item>,
        new_books: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let books = new_books.unwrap_or_else(|| matches!(item, Some(Item::Book(_))));
        let existing_name = item.as_ref().and_then(|item| self.catalog_name(item));
        if item.is_some() && existing_name.is_none() {
            return;
        }
        let title = match (item.is_some(), books) {
            (true, true) => "Sửa sổ văn bản",
            (true, false) => "Sửa lĩnh vực",
            (false, true) => "Tạo sổ văn bản",
            (false, false) => "Thêm lĩnh vực",
        };
        let label = if books {
            "Tên sổ văn bản"
        } else {
            "Tên lĩnh vực"
        };
        self.catalogs.error = None;
        let input = self.catalogs.input.clone();
        input.update(cx, |state, cx| {
            state.set_value(existing_name.unwrap_or_default(), window, cx)
        });
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let error = owner
                .upgrade()
                .and_then(|shell| shell.read(cx).catalogs.error.clone());
            let submit_item = item.clone();
            let submit_owner = owner.clone();
            dialog
                .title(title)
                .child(
                    Form::vertical().child(
                        Field::new().label(label).required(true).child(
                            Input::new(&input)
                                .id("catalog-name")
                                .aria_label(label)
                                .w_full(),
                        ),
                    ),
                )
                .when_some(error, |dialog, error| {
                    dialog.child(Alert::error("catalog-error", error))
                })
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            Button::new("catalog-cancel")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("catalog-save")
                                .primary()
                                .label(if item.is_some() {
                                    "Lưu thay đổi"
                                } else {
                                    title
                                })
                                .on_click(move |_, window, cx| {
                                    let _ = submit_owner.update(cx, |shell, cx| {
                                        shell.save_catalog(submit_item.as_ref(), books, window, cx)
                                    });
                                }),
                        ),
                )
        });
        window.focus(&self.catalogs.input.read(cx).focus_handle(cx), cx);
    }

    fn save_catalog(
        &mut self,
        item: Option<&Item>,
        books: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = self.catalogs.input.read(cx).value().trim().to_owned();
        let result = if books {
            let Some(store) = self.local_store.as_ref() else {
                return;
            };
            match item {
                Some(Item::Book(id)) => store.rename_document_book(*id, &value),
                _ => store.create_document_book(&value).map(|_| ()),
            }
            .map_err(|error| error.to_string())
        } else if value.is_empty() {
            Err("Nhập tên lĩnh vực.".into())
        } else if self.settings.sectors.iter().any(|name| {
            name.to_lowercase() == value.to_lowercase()
                && !matches!(item, Some(Item::Sector(old)) if old == name)
        }) {
            Err("Tên lĩnh vực này đã được sử dụng.".into())
        } else {
            let mut settings = self.settings.clone();
            if let Some(Item::Sector(old)) = item {
                let Some(name) = settings.sectors.iter_mut().find(|name| *name == old) else {
                    return;
                };
                *name = value;
            } else {
                settings.sectors.push(value);
            }
            settings
                .save()
                .map(|()| self.settings = settings)
                .map_err(|error| error.to_string())
        };
        match result {
            Ok(()) => {
                window.close_dialog(cx);
                self.refresh_after_catalog_change(books, window, cx);
            }
            Err(error) => {
                self.catalogs.error = Some(error.into());
                self.catalogs
                    .input
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
                cx.notify();
                window.refresh();
            }
        }
    }

    fn confirm_catalog_delete(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.catalog_name(&item) else {
            return;
        };
        let title = format!("Xóa “{name}”?");
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let item = item.clone();
            dialog.title(title.clone()).footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("catalog-cancel")
                            .outline()
                            .label("Hủy")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("catalog-confirm-delete")
                            .danger()
                            .label("Xóa")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = owner.update(cx, |shell, cx| {
                                    shell.delete_catalog(&item, window, cx)
                                });
                            }),
                    ),
            )
        });
    }

    fn delete_catalog(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let books = matches!(item, Item::Book(_));
        let result = match item {
            Item::Book(id) => {
                let Some(store) = self.local_store.as_ref() else {
                    return;
                };
                store
                    .delete_document_book(*id)
                    .map_err(|error| error.to_string())
            }
            Item::Sector(name) => {
                let mut settings = self.settings.clone();
                settings.sectors.retain(|sector| sector != name);
                if settings.sectors.is_empty() {
                    settings.sectors.push("Khác".into());
                }
                settings
                    .save()
                    .map(|()| self.settings = settings)
                    .map_err(|error| error.to_string())
            }
        };
        match result {
            Ok(()) => self.refresh_after_catalog_change(books, window, cx),
            Err(error) => self.show_error(error, window, cx),
        }
    }

    fn refresh_after_catalog_change(
        &mut self,
        books: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if books {
            self.reload_numbered_documents(None, cx);
        } else {
            self.refresh_sector_options(window, cx);
        }
        self.refresh_catalogs(cx);
        self.banner = None;
        cx.notify();
    }
}
