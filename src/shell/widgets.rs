use gpui_kit::component::{
    ActiveTheme,
    alert::Alert,
    description_list::{DescriptionItem, DescriptionList},
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    label::Label,
    scroll::Scrollbar,
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, ExternalPaths, FontWeight, ScrollHandle, SharedString, Stateful, Styled,
    TestSupportExt, div, rems,
};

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

pub(super) fn scene_title(title: impl Into<SharedString>) -> Stateful<Div> {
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

pub(super) fn scene_body(scroll: &ScrollHandle, content: impl IntoElement) -> impl IntoElement {
    div()
        .relative()
        .flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .child(
            div()
                .id("page-scroll")
                .test_support()
                .size_full()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(div().min_w_0().pb_2().pr(Scrollbar::width()).child(content)),
        )
        .child(
            div()
                .id("page-scrollbar")
                .test_support()
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .w(Scrollbar::width())
                .child(Scrollbar::vertical(scroll).viewport_from_layout()),
        )
}

pub(super) fn form_errors(errors: &[crate::domain::FieldError]) -> Option<AnyElement> {
    errors.first().map(|error| {
        div()
            .id("form-errors")
            .test_support()
            .child(Alert::error("form-error-message", error.message))
            .into_any_element()
    })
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

pub(super) fn file_drop_zone(id: &'static str, hint: &'static str, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let active_border = theme.primary;
    let active_background = theme.muted;
    v_flex()
        .id(id)
        .w_full()
        .min_w_0()
        .gap_2()
        .p_2()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .drag_over::<ExternalPaths>(move |style, _, _, _| {
            style.border_color(active_border).bg(active_background)
        })
        .child("Kéo thả tệp vào đây")
        .child(caption(hint, cx))
}

pub(super) fn validate_attachment(
    paths: &[std::path::PathBuf],
) -> Result<std::path::PathBuf, &'static str> {
    let [path] = paths else {
        return Err("Chọn một tệp mỗi lần.");
    };
    match path.metadata() {
        Ok(metadata) if metadata.is_file() && (1..=32 * 1024 * 1024).contains(&metadata.len()) => {
            Ok(path.clone())
        }
        Ok(_) => Err("Chọn tệp có dung lượng từ 1 byte đến 32 MB."),
        Err(_) => Err("Không đọc được tệp đã chọn."),
    }
}

pub fn text_cell(text: impl Into<SharedString>) -> AnyElement {
    div().child(text.into()).into_any_element()
}
