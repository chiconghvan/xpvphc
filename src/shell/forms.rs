use crate::domain::{FieldError, money, parse_date};
use chrono::NaiveDate;
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath,
    calendar::Date,
    date_picker::{DatePicker, DatePickerState},
    form::{Field, Form},
    h_flex,
    input::{
        Input, InputEvent, InputGroup, InputGroupAddon, InputGroupAddonAlignment, InputGroupButton,
        InputState, Textarea, TextareaState,
    },
    select::{Select, SelectState},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Focusable, ScrollHandle, SharedString, Window, div, rems,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub(super) fn money_input(
    initial: &str,
    window: &mut Window,
    cx: &mut Context<InputState>,
) -> InputState {
    let initial = crate::domain::parse_money(initial).map_or_else(|| initial.to_owned(), money);
    let entity = cx.entity();
    // Kit 0.13 treats dots as decimals when validating its number mask.
    // Keep the Kit text input and group its digits after each edit.
    cx.subscribe_in(
        &entity,
        window,
        |input, _, event: &InputEvent, window, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let value = input.value();
            let digits = value.replace('.', "");
            let Ok(amount) = digits.parse() else { return };
            let formatted = money(amount);
            if formatted == value.as_ref() {
                return;
            }
            let offset = |position| {
                let digits = value
                    .bytes()
                    .take(position)
                    .filter(u8::is_ascii_digit)
                    .count();
                if digits == 0 {
                    return 0;
                }
                formatted
                    .bytes()
                    .enumerate()
                    .filter(|(_, byte)| byte.is_ascii_digit())
                    .nth(digits - 1)
                    .map_or(formatted.len(), |(index, _)| index + 1)
            };
            let selections = input
                .selections()
                .into_iter()
                .map(|(range, reversed)| (offset(range.start)..offset(range.end), reversed))
                .collect();
            input.replace_all(formatted, window, cx);
            input.set_selections(selections, cx);
        },
    )
    .detach();
    InputState::new(window, cx)
        .default_value(initial)
        .validate(|value, _| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
                && (value.is_empty() || value.replace('.', "").parse::<i64>().is_ok())
        })
}

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    Long,
    Date,
    Money,
    Select(&'static [&'static str]),
}

#[derive(Clone, Copy)]
pub struct FieldSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub wide: bool,
    width: Option<f32>,
    placeholder: Option<&'static str>,
}

impl FieldSpec {
    pub const fn new(key: &'static str, label: &'static str, kind: Kind) -> Self {
        Self {
            key,
            label,
            kind,
            required: false,
            wide: false,
            width: None,
            placeholder: None,
        }
    }

    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub const fn compact(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub const fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub const fn placeholder(mut self, placeholder: &'static str) -> Self {
        self.placeholder = Some(placeholder);
        self
    }
}

enum Control {
    Text(Entity<InputState>),
    Long(Entity<TextareaState>),
    Date(Entity<DatePickerState>),
    Select(Entity<SelectState<Vec<SharedString>>>),
}

pub struct Fields {
    controls: HashMap<&'static str, (FieldSpec, Control)>,
    reveal: Rc<RefCell<Option<(&'static str, ScrollHandle)>>>,
}

impl Fields {
    pub fn new(
        specs: impl IntoIterator<Item = FieldSpec>,
        initial: &[(&str, &str)],
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self::new_with_select_overrides(specs, initial, &[], window, cx)
    }

    pub fn new_with_select_overrides(
        specs: impl IntoIterator<Item = FieldSpec>,
        initial: &[(&str, &str)],
        overrides: &[(&str, Vec<String>)],
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let controls = specs
            .into_iter()
            .map(|spec| {
                let value = initial
                    .iter()
                    .find(|(key, _)| *key == spec.key)
                    .map(|(_, value)| *value);
                let control = match spec.kind {
                    Kind::Text => {
                        Control::Text(cx.new(|cx| {
                            InputState::new(window, cx).default_value(value.unwrap_or(""))
                        }))
                    }
                    Kind::Long => Control::Long(cx.new(|cx| {
                        TextareaState::new(window, cx)
                            .default_value(value.unwrap_or(""))
                            .rows(3)
                    })),
                    Kind::Date => Control::Date(cx.new(|cx| {
                        let mut state = DatePickerState::new(window, cx).date_format("%d/%m/%Y");
                        if let Some(date) = value.and_then(|value| value.parse().ok()) {
                            state.set_date(Date::Single(Some(date)), window, cx);
                        }
                        state
                    })),
                    Kind::Money => {
                        Control::Text(cx.new(|cx| money_input(value.unwrap_or(""), window, cx)))
                    }
                    Kind::Select(items) => Control::Select(cx.new(|cx| {
                        let options = overrides
                            .iter()
                            .find(|(key, _)| *key == spec.key)
                            .map(|(_, values)| {
                                values
                                    .iter()
                                    .cloned()
                                    .map(Into::into)
                                    .collect::<Vec<SharedString>>()
                            })
                            .unwrap_or_else(|| items.iter().copied().map(Into::into).collect());
                        let selected = value
                            .and_then(|value| {
                                options.iter().position(|item| item.as_ref() == value)
                            })
                            .map(IndexPath::new);
                        SelectState::new(options, selected, window, cx)
                    })),
                };
                (spec.key, (spec, control))
            })
            .collect();
        Self {
            controls,
            reveal: Rc::default(),
        }
    }

    pub fn value(&self, key: &str, cx: &App) -> String {
        match &self.controls[key].1 {
            Control::Text(state) => state.read(cx).value().trim().into(),
            Control::Long(state) => state.read(cx).value().trim().into(),
            Control::Select(state) => state
                .read(cx)
                .selected_value()
                .map_or(String::new(), |value| value.to_string()),
            Control::Date(_) => self
                .date(key, cx)
                .map_or(String::new(), |date| date.to_string()),
        }
    }

    pub fn date(&self, key: &str, cx: &App) -> Option<NaiveDate> {
        self.selected_date(key, cx)
            .and_then(|date| parse_date(&date.to_string()))
    }

    pub fn selected_date(&self, key: &str, cx: &App) -> Option<NaiveDate> {
        let Control::Date(state) = &self.controls[key].1 else {
            return None;
        };
        match state.read(cx).date() {
            Date::Single(Some(date)) => date.to_string().parse().ok(),
            _ => None,
        }
    }

    pub fn index(&self, key: &str, cx: &App) -> Option<usize> {
        let Control::Select(state) = &self.controls[key].1 else {
            return None;
        };
        state.read(cx).selected_index(cx).map(|path| path.row)
    }

    pub fn select(&self, key: &str) -> Entity<SelectState<Vec<SharedString>>> {
        let Control::Select(state) = &self.controls[key].1 else {
            unreachable!("not a select field")
        };
        state.clone()
    }

    pub fn set_text(&self, key: &str, value: String, window: &mut Window, cx: &mut App) {
        if let Control::Text(state) = &self.controls[key].1 {
            state.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }

    pub fn focus(&self, key: &str, window: &mut Window, cx: &mut App) {
        let Some((_, control)) = self.controls.get(key) else {
            return;
        };
        match control {
            Control::Text(state) => state.read(cx).focus_handle(cx).focus(window, cx),
            Control::Long(state) => state.read(cx).focus_handle(cx).focus(window, cx),
            Control::Date(state) => state.read(cx).focus_handle(cx).focus(window, cx),
            Control::Select(state) => {
                let state = state.clone();
                state.read(cx).focus_handle(cx).focus(window, cx);
            }
        }
    }

    pub fn focus_error(
        &self,
        key: &'static str,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.controls.contains_key(key) {
            *self.reveal.borrow_mut() = Some((key, scroll.clone()));
            self.focus(key, window, cx);
        }
    }

    pub fn snapshot(&self, cx: &App) -> Vec<String> {
        let mut keys = self.controls.keys().copied().collect::<Vec<_>>();
        keys.sort_unstable();
        keys.into_iter().map(|key| self.value(key, cx)).collect()
    }

    pub fn grid(
        &self,
        keys: impl IntoIterator<Item = &'static str>,
        columns: usize,
        errors: &[FieldError],
    ) -> Div {
        self.grid_with_disabled(keys, columns, errors, false)
    }

    pub fn grid_with_disabled(
        &self,
        keys: impl IntoIterator<Item = &'static str>,
        columns: usize,
        errors: &[FieldError],
        disabled: bool,
    ) -> Div {
        self.layout(
            keys.into_iter().map(|key| (key, None)),
            columns,
            errors,
            disabled,
        )
    }

    pub fn layout(
        &self,
        keys: impl IntoIterator<Item = (&'static str, Option<&'static str>)>,
        columns: usize,
        errors: &[FieldError],
        disabled: bool,
    ) -> Div {
        v_flex().gap_3().w_full().child(
            h_flex()
                .items_start()
                .flex_wrap()
                .gap_3()
                .w_full()
                .children(keys.into_iter().map(|(key, label)| {
                    let spec = self.controls[key].0;
                    let width = spec.width.or(match spec.kind {
                        Kind::Date | Kind::Money => Some(12.0),
                        _ => None,
                    });
                    let field = self.wrap_for_reveal(
                        key,
                        Form::vertical()
                            .child(self.field_with_disabled(key, label, 1, errors, disabled)),
                    );
                    if columns == 1 || spec.wide {
                        div().w_full().min_w_0().child(
                            div()
                                .max_w_full()
                                .when_some(width, |wrapper, width| wrapper.w(rems(width)))
                                .child(field),
                        )
                    } else if let Some(width) = width {
                        div().flex_none().max_w_full().w(rems(width)).child(field)
                    } else {
                        div().flex_1().flex_basis(rems(13.0)).min_w_0().child(field)
                    }
                })),
        )
    }

    pub fn wrap_for_reveal(&self, key: &'static str, field: impl IntoElement) -> Div {
        let reveal = self.reveal.clone();
        div().relative().w_full().child(field).when(
            reveal
                .borrow()
                .as_ref()
                .is_some_and(|(target, _)| *target == key),
            |wrapper| {
                let reveal = self.reveal.clone();
                wrapper.on_prepaint(move |field, window, _| {
                    if let Some((_, scroll)) = reveal.borrow_mut().take() {
                        window.on_next_frame(move |window, _| {
                            let viewport = scroll.bounds();
                            let offset = scroll.offset();
                            let shift = if field.top() < viewport.top() {
                                viewport.top() - field.top()
                            } else if field.bottom() > viewport.bottom() {
                                viewport.bottom() - field.bottom()
                            } else {
                                return;
                            };
                            scroll.set_offset(gpui_kit::point(offset.x, offset.y + shift));
                            window.refresh();
                        });
                    }
                })
            },
        )
    }

    pub fn field(
        &self,
        key: &str,
        label: Option<&'static str>,
        columns: usize,
        errors: &[FieldError],
    ) -> Field {
        self.field_with_disabled(key, label, columns, errors, false)
    }

    pub fn field_with_disabled(
        &self,
        key: &str,
        label: Option<&'static str>,
        columns: usize,
        errors: &[FieldError],
        disabled: bool,
    ) -> Field {
        let (spec, control) = &self.controls[key];
        let label = label.unwrap_or(spec.label);
        let error = errors.iter().find(|error| error.field == key);
        let input: AnyElement = match control {
            Control::Text(state) => {
                let input = Input::new(state)
                    .id(spec.key)
                    .aria_label(label)
                    .disabled(disabled)
                    .w_full();
                if error.is_some() {
                    let message = error.expect("invalid input has a field error").message;
                    InputGroup::new(format!("{}-validation", spec.key))
                        .w_full()
                        .invalid(true)
                        .input(input)
                        .addon(
                            InputGroupAddon::new(format!("{}-error-addon", spec.key))
                                .align(InputGroupAddonAlignment::InlineEnd)
                                .child(
                                    InputGroupButton::new(format!("{}-error-tooltip", spec.key))
                                        .icon(IconName::CircleAlert)
                                        .accessibility_label("Chi tiết lỗi trường nhập")
                                        .tooltip(message),
                                ),
                        )
                        .into_any_element()
                } else {
                    input.into_any_element()
                }
            }
            Control::Long(state) => Textarea::new(state)
                .accessibility_id(spec.key)
                .aria_label(label)
                .disabled(disabled)
                .w_full()
                .into_any_element(),
            Control::Date(state) => DatePicker::new(state)
                .placeholder("dd/mm/yyyy")
                .cleanable(true)
                .disabled(disabled)
                .w_full()
                .into_any_element(),
            Control::Select(state) => Select::new(state)
                .id(spec.key)
                .accessibility_label(label)
                .cleanable(!spec.required)
                .placeholder(spec.placeholder.unwrap_or("Chọn…"))
                .disabled(disabled)
                .w_full()
                .into_any_element(),
        };
        Field::new()
            .label(label)
            .required(spec.required)
            .col_span(if spec.wide { columns as u16 } else { 1 })
            .child(input)
            .when_some(error, |field, error| {
                let message = error.message;
                field
                    .description_fn(move |_, cx| div().text_color(cx.theme().danger).child(message))
            })
    }
}
