pub mod assets;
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
        OpenSelectedRecord,
        ShowLookupPreview,
        HideLookupPreview
    ]
);

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    shell::theme::apply(ThemeMode::Light, cx);
    cx.bind_keys([
        KeyBinding::new("escape", GoBack, Some("LedgerShell")),
        KeyBinding::new(
            "enter",
            OpenSelectedRecord,
            Some("LedgerLookup > DataTable"),
        ),
        KeyBinding::new("space", ShowLookupPreview, Some("LedgerLookup > DataTable")),
        KeyBinding::new("enter", OpenSelectedRecord, Some("CaseLookup > DataTable")),
        KeyBinding::new("space", ShowLookupPreview, Some("CaseLookup > DataTable")),
        KeyBinding::new(
            "escape",
            HideLookupPreview,
            Some("LookupPreviewOpen || (LookupPreviewOpen > LedgerLookup) || (LookupPreviewOpen > LedgerLookup > DataTable)"),
        ),
        KeyBinding::new(
            "escape",
            HideLookupPreview,
            Some("CasePreviewOpen > CaseLookup > DataTable"),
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
    window_options_with_size(width, height, None, cx)
}

pub fn window_options_with_size(
    width: f32,
    height: f32,
    saved_size: Option<[f32; 2]>,
    cx: &App,
) -> WindowOptions {
    let requested = saved_size
        .filter(|size| {
            size[0].is_finite() && size[1].is_finite() && size[0] >= 320.0 && size[1] >= 240.0
        })
        .unwrap_or([width, height]);
    let default_size = size(px(width), px(height));
    let display_size = cx
        .primary_display()
        .map(|display| display.visible_bounds().size)
        .unwrap_or(default_size);
    let restored_size = size(
        px(requested[0].clamp(320.0, display_size.width.as_f32().max(320.0))),
        px(requested[1].clamp(240.0, display_size.height.as_f32().max(240.0))),
    );
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Quản lý XP VPHC".into()),
            ..Default::default()
        }),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            restored_size,
            cx,
        ))),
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
