use gpui_kit::App;
use gpui_kit::component::{Theme, ThemeMode};

pub const MIN_WIDTH: f32 = 1024.0;
pub const MIN_HEIGHT: f32 = 720.0;

pub fn apply(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
}
