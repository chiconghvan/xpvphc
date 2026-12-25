use crate::domain::Id;
use gpui_kit::component::{
    ActiveTheme,
    table::{Column, TableDelegate, TableState},
    tooltip::Tooltip,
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
    widths: std::collections::HashMap<&'static str, gpui_kit::Pixels>,
    pub rows: Vec<Row>,
    on_click: Option<RowClick>,
}

impl LedgerTable {
    pub fn new(columns: &'static [Header]) -> Self {
        Self {
            columns,
            widths: Default::default(),
            rows: Vec::new(),
            on_click: None,
        }
    }
    pub(super) fn set_rows(&mut self, columns: &'static [Header], rows: Vec<Row>) {
        self.columns = columns;
        self.rows = rows;
    }

    pub(super) fn remember_widths(&mut self, widths: &[gpui_kit::Pixels]) {
        for (column, width) in self.columns.iter().zip(widths) {
            self.widths.insert(column.0, *width);
        }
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
        let width = match id {
            "name" => width.max(20.),
            "fine" => width.max(15.),
            "period" => width.max(21.),
            "outcome" => width.max(18.),
            "number" => width.max(16.),
            "identity" => width.max(15.),
            "summary" => width.max(26.),
            _ => width,
        };
        let column = Column::new(id, title)
            .width(
                self.widths
                    .get(id)
                    .copied()
                    .unwrap_or(cx.theme().font_size * width),
            )
            .min_width(cx.theme().font_size * width.min(9.))
            .max_width(cx.theme().font_size * 48.);
        if numeric { column.text_right() } else { column }
    }

    fn fit_column(
        &mut self,
        col: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Option<gpui_kit::Pixels> {
        let mut font = gpui_kit::Font::default();
        font.family = cx.theme().font_family.clone();
        let measure = |label: SharedString| {
            let run = gpui_kit::TextRun {
                len: label.len(),
                font: font.clone(),
                color: cx.theme().foreground,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(label, cx.theme().font_size, &[run], None)
                .width
        };
        let header = measure(self.columns[col].1.into());
        Some(
            self.rows
                .iter()
                .filter_map(|row| row.cells.get(col))
                .map(|label| measure(label.clone()))
                .fold(header, |a, b| a.max(b)),
        )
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
        let value = self.rows[row].cells[col].clone();
        div()
            .id(("ledger-cell", row * self.columns.len() + col))
            .w_full()
            .min_w_0()
            .truncate()
            .tooltip({
                let value = value.clone();
                move |window, cx| Tooltip::new(value.clone()).build(window, cx)
            })
            .child(value)
    }
}
