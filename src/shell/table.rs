use crate::domain::Id;
use gpui_kit::component::{
    ActiveTheme, Sizable,
    button::Button,
    h_flex,
    table::{Column, TableDelegate, TableState},
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, IntoElement, SharedString, Stateful, Window, div};
use std::rc::Rc;

#[derive(Clone)]
pub struct Row {
    pub target: Id,
    pub key: SharedString,
    pub cells: Vec<SharedString>,
}

pub struct Header(pub &'static str, pub &'static str, pub f32, pub bool);

pub(super) type ActivateRow = Rc<dyn Fn(Id, &mut Window, &mut App)>;

pub struct LedgerTable {
    columns: &'static [Header],
    pub rows: Vec<Row>,
    activate: Option<ActivateRow>,
    activate_column: Option<usize>,
}

impl LedgerTable {
    pub fn new(
        columns: &'static [Header],
        activate: Option<ActivateRow>,
        activate_column: Option<usize>,
    ) -> Self {
        Self {
            columns,
            rows: Vec::new(),
            activate,
            activate_column,
        }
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
        div().id(self.rows[row].key.clone())
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row_data = &self.rows[row];
        let label = row_data.cells[col].clone();
        if let Some(activate) = self
            .activate
            .as_ref()
            .filter(|_| self.activate_column == Some(col))
        {
            let activate = activate.clone();
            let target = row_data.target;
            h_flex()
                .min_w_0()
                .child(
                    Button::new(format!("open-{}", row_data.key))
                        .small()
                        .outline()
                        .compact()
                        .max_w_full()
                        .accessibility_label(label.clone())
                        .label(label)
                        .on_click(move |_, window, cx| activate(target, window, cx)),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .overflow_hidden()
                .text_ellipsis()
                .child(label)
                .into_any_element()
        }
    }
}
