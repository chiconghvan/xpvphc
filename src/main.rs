#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use gpui_kit::TaskExt;
use gpui_kit::component::ThemeMode;
use so_xu_phat::shell::{settings::AppSettings, theme};
use so_xu_phat::{build_view_with_store, init, store::LocalStore, window_options_with_size};

fn main() {
    gpui_kit::application()
        .with_assets(so_xu_phat::assets::LedgerAssets)
        .run(move |cx| {
            init(cx);
            let mut settings = AppSettings::load();
            if settings.dark_theme {
                theme::apply(ThemeMode::Dark, cx);
            }
            let store = settings
                .active_database_file
                .as_deref()
                .and_then(|path| LocalStore::open_file(path).ok())
                .unwrap_or_else(|| {
                    if settings.active_database_file.take().is_some() {
                        let _ = settings.save();
                    }
                    LocalStore::open(&settings.storage_directory).expect("open local database")
                });
            let ledger = store.load().expect("load local database");
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = window_options_with_size(1440.0, 900.0, settings.window_size, cx);
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.activate(true);
                build_view_with_store(ledger.clone(), store.clone(), settings.clone(), window, cx)
            })
            .detach_and_log_err(cx);
        });
}
