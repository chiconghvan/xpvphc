use crate::domain::Id;
use gpui_kit::component::{
    ActiveTheme,
    table::{Column, TableDelegate, TableState},
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, IntoElement, SharedString, Stateful, Window, div};

use std::rc::Rc;

type RowClick = Rc<dyn Fn(&mut App)>;

#[derive(Clone)]
pub struct Row {
    pub target: Id,
    pub key: SharedString,
    pub cells: Vec<SharedString>,
}

pub struct Header(pub &'static str, pub &'static str, pub f32, pub bool);

pub struct LedgerTable {
    columns: &'static [Header],
    pub rows: Vec<Row>,
    on_click: Option<RowClick>,
}

impl LedgerTable {
    pub fn new(columns: &'static [Header]) -> Self {
        Self {
            columns,
            rows: Vec::new(),
            on_click: None,
        }
    }
    pub(super) fn set_rows(&mut self, columns: &'static [Header], rows: Vec<Row>) {
        self.columns = columns;
        self.rows = rows;
    }

    pub fn on_click_row(&mut self, handler: impl Fn(&mut App) + 'static) {
        self.on_click = Some(Rc::new(handler));
    }
}

impl TableDelegate for LedgerTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, cx: &App) -> Column {
        let Header(id, title, width, numeric) = self.columns[col];
        let column = Column::new(id, title).width(cx.theme().font_size * width);
        if numeric { column.text_right() } else { column }
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        self.rows.get(row)?.cells.get(col).cloned()
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        div()
            .id(self.rows[row].key.clone())
            .when_some(self.on_click.clone(), |row, open| {
                row.on_click(move |event, _, cx| {
                    if event.standard_click() && event.click_count() == 1 {
                        open(cx);
                    }
                })
            })
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .truncate()
            .child(self.rows[row].cells[col].clone())
    }
}
