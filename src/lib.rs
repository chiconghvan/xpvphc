pub mod demo;
pub mod domain;
pub mod shell;
pub mod store;

use domain::Ledger;
use gpui_kit::component::ThemeMode;
use gpui_kit::{
    App, AppContext, Bounds, Entity, KeyBinding, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};

gpui_kit::actions!(
    ledger,
    [
        GoBack,
        Quit,
        OpenSelectedCase,
        ShowCasePreview,
        HideCasePreview
    ]
);

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    shell::theme::apply(ThemeMode::Light, cx);
    cx.bind_keys([
        KeyBinding::new("escape", GoBack, Some("LedgerShell")),
        KeyBinding::new("enter", OpenSelectedCase, Some("CaseLookup > DataTable")),
        KeyBinding::new("space", ShowCasePreview, Some("CaseLookup > DataTable")),
        KeyBinding::new(
            "escape",
            HideCasePreview,
            Some("CasePreviewOpen || (CasePreviewOpen > DataTable)"),
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-q"
            } else {
                "ctrl-q"
            },
            Quit,
            None,
        ),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
}

pub fn window_options(width: f32, height: f32, cx: &App) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Quản lý XP VPHC".into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        ))),
        window_min_size: Some(size(
            px(shell::theme::MIN_WIDTH),
            px(shell::theme::MIN_HEIGHT),
        )),
        app_id: Some("vn.quanlyxp.vphc.desktop".into()),
        ..WindowOptions::default()
    }
}

pub fn build_view(
    ledger: Ledger,
    demo: bool,
    window: &mut Window,
    cx: &mut App,
) -> Entity<shell::Shell> {
    cx.new(|cx| shell::Shell::new(ledger, demo, window, cx))
}

pub fn build_view_with_store(
    ledger: Ledger,
    store: store::LocalStore,
    settings: shell::settings::AppSettings,
    window: &mut Window,
    cx: &mut App,
) -> Entity<shell::Shell> {
    cx.new(|cx| shell::Shell::configured(ledger, false, Some(store), settings, window, cx))
}

pub fn now_in_vietnam() -> chrono::DateTime<chrono::FixedOffset> {
    chrono::Utc::now()
        .with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).expect("valid UTC offset"))
}
