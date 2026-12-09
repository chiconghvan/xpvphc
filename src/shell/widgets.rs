use gpui_kit::component::{
    ActiveTheme,
    description_list::{DescriptionItem, DescriptionList},
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    label::Label,
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, SharedString, Stateful, Styled, div, rems};

#[track_caller]
pub fn heading(title: impl Into<SharedString>, subtitle: impl Into<SharedString>, cx: &App) -> Div {
    let subtitle = subtitle.into();
    v_flex()
        .gap_1()
        .min_w_0()
        .child(
            Label::new(title)
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD),
        )
        .when(!subtitle.is_empty(), |el| el.child(caption(subtitle, cx)))
}

#[track_caller]
pub fn caption(text: impl Into<SharedString>, cx: &App) -> Label {
    Label::new(text)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
}

#[track_caller]
pub fn section(title: impl Into<SharedString>, content: impl IntoElement) -> Div {
    v_flex()
        .w_full()
        .gap_2()
        .child(Label::new(title).font_weight(FontWeight::SEMIBOLD))
        .child(content)
}

pub fn details<const N: usize>(values: [(&'static str, String); N]) -> DescriptionList {
    DescriptionList::horizontal()
        .columns(1)
        .label_width(rems(10.0))
        .bordered(false)
        .children(values.into_iter().map(|(label, value)| {
            DescriptionItem::new(label).value(if value.is_empty() {
                "—".into()
            } else {
                value
            })
        }))
}

pub fn placeholder(title: &'static str, description: &'static str) -> Empty {
    Empty::new().w_full().child(
        EmptyHeader::new()
            .title(EmptyTitle::new().child(title))
            .description(EmptyDescription::new().child(description)),
    )
}

pub fn metric(id: &'static str, label: &'static str, value: String, cx: &App) -> Stateful<Div> {
    v_flex()
        .id(id)
        .gap_1()
        .flex_1()
        .min_w_0()
        .child(
            Label::new(value)
                .id("value")
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(caption(label, cx).id("caption"))
}

pub fn small_table(
    headers: &[(&'static str, bool)],
    rows: Vec<Vec<AnyElement>>,
    cx: &App,
) -> Table {
    Table::new()
        .child(
            TableHeader::new().child(
                TableRow::new().children(
                    std::iter::once(("STT", true))
                        .chain(headers.iter().copied())
                        .map(|(name, numeric)| {
                            let head = TableHead::new()
                                .text_color(cx.theme().muted_foreground)
                                .child(name);
                            if numeric { head.text_right() } else { head }
                        }),
                ),
            ),
        )
        .child(
            TableBody::new().children(rows.into_iter().enumerate().map(|(row_index, cells)| {
                let ordinal = text_cell((row_index + 1).to_string());
                TableRow::new().children(std::iter::once(ordinal).chain(cells).enumerate().map(
                    |(index, cell)| {
                        let cell = TableCell::new().child(cell);
                        if index == 0 || headers[index - 1].1 {
                            cell.text_right()
                        } else {
                            cell
                        }
                    },
                ))
            })),
        )
}

pub fn text_cell(text: impl Into<SharedString>) -> AnyElement {
    div().child(text.into()).into_any_element()
}
