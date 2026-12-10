use crate::domain::{FieldError, parse_date};
use chrono::NaiveDate;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, IndexPath,
    calendar::Date,
    date_picker::{DatePicker, DatePickerState},
    form::{Field, Form},
    input::{
        Input, InputGroup, InputGroupAddon, InputGroupAddonAlignment, InputGroupButton, InputState,
        NumberInput, Textarea, TextareaState,
    },
    select::{Select, SelectState},
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Entity, Focusable, SharedString, Window, div};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    Long,
    Date,
    Number,
    Select(&'static [&'static str]),
}

#[derive(Clone, Copy)]
pub struct FieldSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub wide: bool,
}

impl FieldSpec {
    pub const fn new(key: &'static str, label: &'static str, kind: Kind) -> Self {
        Self {
            key,
            label,
            kind,
            required: false,
            wide: false,
        }
    }

    pub const fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub const fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
}

enum Control {
    Text(Entity<InputState>),
    Long(Entity<TextareaState>),
    Date(Entity<DatePickerState>),
    Number(Entity<InputState>),
    Select(Entity<SelectState<Vec<SharedString>>>),
}

pub struct Fields {
    controls: HashMap<&'static str, (FieldSpec, Control)>,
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
                let control =
                    match spec.kind {
                        Kind::Text => Control::Text(cx.new(|cx| {
                            InputState::new(window, cx).default_value(value.unwrap_or(""))
                        })),
                        Kind::Long => Control::Long(cx.new(|cx| {
                            TextareaState::new(window, cx)
                                .default_value(value.unwrap_or(""))
                                .rows(3)
                        })),
                        Kind::Date => Control::Date(cx.new(|cx| {
                            let mut state =
                                DatePickerState::new(window, cx).date_format("%d/%m/%Y");
                            if let Some(date) = value.and_then(|value| value.parse().ok()) {
                                state.set_date(Date::Single(Some(date)), window, cx);
                            }
                            state
                        })),
                        Kind::Number => Control::Number(cx.new(|cx| {
                            InputState::new(window, cx).default_value(value.unwrap_or(""))
                        })),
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
        Self { controls }
    }

    pub fn value(&self, key: &str, cx: &App) -> String {
        match &self.controls[key].1 {
            Control::Text(state) | Control::Number(state) => state.read(cx).value().trim().into(),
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
            Control::Text(state) | Control::Number(state) => {
                state.read(cx).focus_handle(cx).focus(window, cx)
            }
            Control::Long(state) => state.read(cx).focus_handle(cx).focus(window, cx),
            Control::Date(state) => state.read(cx).focus_handle(cx).focus(window, cx),
            Control::Select(state) => {
                let state = state.clone();
                state.read(cx).focus_handle(cx).focus(window, cx);
            }
        }
    }

    pub fn grid(
        &self,
        keys: impl IntoIterator<Item = &'static str>,
        columns: usize,
        errors: &[FieldError],
    ) -> Form {
        Form::vertical().columns(columns).w_full().children(
            keys.into_iter()
                .map(|key| self.field(key, None, columns, errors)),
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
            Control::Number(state) => NumberInput::new(state)
                .accessibility_label(label)
                .disabled(disabled)
                .w_full()
                .into_any_element(),
            Control::Select(state) => Select::new(state)
                .id(spec.key)
                .accessibility_label(label)
                .placeholder("Chọn…")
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
