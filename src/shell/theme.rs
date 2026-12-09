use gpui_kit::App;
use gpui_kit::component::{Theme, ThemeMode};

pub fn apply(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
}
