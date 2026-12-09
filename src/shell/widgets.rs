use gpui_kit::component::{
    ActiveTheme,
    description_list::{DescriptionItem, DescriptionList},
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    label::Label,
    scroll::ScrollableElement,
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, FontWeight, ScrollHandle, SharedString, Styled, div, rems};

pub(super) fn scene_bar(cx: &App) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap_2()
        .pb_2()
        .border_b_1()
        .border_color(cx.theme().border)
}

pub(super) fn scene_title(title: impl Into<SharedString>) -> impl IntoElement {
    let title = title.into();
    div()
        .id("scene-title")
        .role(gpui_kit::Role::Heading)
        .aria_label(title.clone())
        .flex_1()
        .flex_basis(rems(9.0))
        .min_w_0()
        .text_xl()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

pub(super) fn scene_header(title: impl Into<SharedString>, cx: &App) -> Div {
    scene_bar(cx).child(scene_title(title))
}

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
        .when(!subtitle.is_empty(), |view| {
            view.child(caption(subtitle, cx))
        })
}

pub(super) fn scene_body(scroll: &ScrollHandle, content: impl IntoElement) -> impl IntoElement {
    div()
        .id("page-scroll")
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .vertical_scrollbar(scroll)
        .child(div().min_w_0().pb_2().child(content))
}

pub(super) fn form_footer(cx: &App) -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .flex_wrap()
        .justify_end()
        .gap_2()
        .py_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted)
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
                        if index == 0 || headers.get(index - 1).is_some_and(|header| header.1) {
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
