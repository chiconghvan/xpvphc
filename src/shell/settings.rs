use super::Shell;
use super::widgets::{scene_body, scene_header};
use crate::domain::{DEFAULT_DOCUMENT_BOOK_ID, SECTORS};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    radio::{Radio, RadioGroup},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, ExternalPaths, PathPromptOptions, SharedString, TestSupportExt, Window,
    div, rems,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub(super) const DOCUMENT_BOOKS_TAB: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub storage_directory: PathBuf,
    #[serde(default)]
    pub active_database_file: Option<PathBuf>,
    pub sectors: Vec<String>,
    pub dark_theme: bool,
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let storage_directory = directories::ProjectDirs::from("vn", "SoXuPhat", "QuanLyXPVPHC")
            .map(|dirs| dirs.data_local_dir().to_path_buf())
            .unwrap_or_else(std::env::temp_dir);
        Self {
            storage_directory,
            active_database_file: None,
            sectors: SECTORS.iter().map(|value| (*value).to_owned()).collect(),
            dark_theme: false,
            window_size: None,
        }
    }
}

impl AppSettings {
    pub(super) fn remember_window_size(&mut self, width: f32, height: f32) -> bool {
        if !width.is_finite() || !height.is_finite() || width < 320.0 || height < 240.0 {
            return false;
        }

        let size = [width, height];
        if self.window_size == Some(size) {
            return false;
        }

        self.window_size = Some(size);
        true
    }
}

impl AppSettings {
    fn config_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("vn", "SoXuPhat", "QuanLyXPVPHC")
            .map(|dirs| dirs.config_dir().join("settings.json"))
    }

    pub fn load() -> Self {
        Self::config_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            path,
            serde_json::to_vec_pretty(self).expect("settings serialize"),
        )
    }
}

impl Shell {
    pub(super) fn render_settings(&self, cx: &Context<Self>) -> AnyElement {
        let dark = cx.theme().is_dark();
        let storage_directory = self.settings.storage_directory.display().to_string();
        let database_file = self
            .settings
            .active_database_file
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| {
                self.settings
                    .storage_directory
                    .join("quan-ly-xp-vphc.sqlite3")
                    .display()
                    .to_string()
            });
        let tab = match self.settings_tab {
            0 => v_flex()
                .gap_3()
                .child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .flex_wrap()
                        .child(div().w(rems(9.)).child("Tệp đang dùng"))
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .flex_basis(rems(14.))
                                .gap_2()
                                .child(div().min_w_0().child(database_file))
                                .child(
                                    super::widgets::file_drop_zone(
                                        "database-drop",
                                        "Một tệp cơ sở dữ liệu Sổ xử phạt",
                                        cx,
                                    )
                                    .on_drop(cx.listener(
                                        |shell, paths: &ExternalPaths, window, cx| {
                                            shell.confirm_database_drop(paths.paths(), window, cx)
                                        },
                                    ))
                                    .child(
                                        Button::new("import-database-file")
                                            .outline()
                                            .icon(IconName::FolderOpen)
                                            .label("Mở tệp SQLite…")
                                            .on_click(cx.listener(|shell, _, window, cx| {
                                                shell.choose_database_file(window, cx)
                                            })),
                                    ),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .flex_wrap()
                        .child(div().w(rems(9.)).child("Thư mục lưu trữ"))
                        .child(
                            div()
                                .flex_1()
                                .flex_basis(rems(14.))
                                .min_w_0()
                                .child(storage_directory),
                        )
                        .child(
                            Button::new("choose-storage-directory")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("Chọn thư mục…")
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.choose_storage_directory(window, cx)
                                })),
                        ),
                )
                .into_any_element(),
            1 => h_flex()
                .gap_2()
                .flex_wrap()
                .child(div().w(rems(9.)).child("Chế độ hiển thị"))
                .child(
                    div().id("settings-theme").test_support().child(
                        RadioGroup::horizontal("settings-theme-options")
                            .selected_index(Some(usize::from(dark)))
                            .child(Radio::new("settings-theme-light").label("Sáng"))
                            .child(Radio::new("settings-theme-dark").label("Tối"))
                            .on_change(cx.listener(|shell, index: &usize, _, cx| {
                                if (*index != 0) != cx.theme().is_dark() {
                                    shell.toggle_theme(cx);
                                }
                            })),
                    ),
                )
                .into_any_element(),
            2 => self.render_catalog(false, cx),
            _ => self.render_catalog(true, cx),
        };
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(scene_header("Cài đặt", cx))
            .child(
                TabBar::new("settings-tabs")
                    .menu(true)
                    .underline()
                    .selected_index(self.settings_tab)
                    .children(
                        ["Lưu trữ", "Giao diện", "Lĩnh vực xử phạt", "Sổ văn bản"]
                            .map(|label| Tab::new().label(label)),
                    )
                    .on_click(cx.listener(|shell, tab: &usize, window, cx| {
                        shell.settings_tab = *tab;
                        if *tab == DOCUMENT_BOOKS_TAB {
                            shell.reload_document_books(cx);
                        }
                        shell.refresh_catalogs(cx);
                        shell.scroll_to_top(window, cx);
                    })),
            )
            .child(if self.settings_tab >= 2 {
                tab
            } else {
                scene_body(&self.scroll, tab).into_any_element()
            })
            .into_any_element()
    }

    pub(super) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.dark_theme = !cx.theme().is_dark();
        super::theme::apply(
            if self.settings.dark_theme {
                gpui_kit::component::ThemeMode::Dark
            } else {
                gpui_kit::component::ThemeMode::Light
            },
            cx,
        );
        self.persist_settings(cx);
    }

    fn choose_storage_directory(&mut self, window: &Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Chọn thư mục lưu cơ sở dữ liệu".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            owner
                .update_in(cx, |shell, window, cx| {
                    shell.switch_storage_directory(path, window, cx)
                })
                .ok();
        })
        .detach();
    }

    fn confirm_database_drop(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let [path] = paths else {
            self.show_error("Chọn một tệp SQLite mỗi lần.", window, cx);
            return;
        };
        if !path.is_file() {
            self.show_error("Chọn tệp cơ sở dữ liệu SQLite.", window, cx);
            return;
        }
        let path = path.clone();
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let path = path.clone();
            dialog
                .title("Mở cơ sở dữ liệu này?")
                .child(name.clone())
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            Button::new("cancel-database-drop")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("accept-database-drop")
                                .primary()
                                .label("Mở tệp")
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = owner.update(cx, |shell, cx| {
                                        shell.open_database_file(path.clone(), window, cx)
                                    });
                                }),
                        ),
                )
        });
    }

    fn choose_database_file(&mut self, window: &Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn file database Quản lý XP VPHC".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            owner
                .update_in(cx, |shell, window, cx| {
                    shell.open_database_file(path, window, cx)
                })
                .ok();
        })
        .detach();
    }

    fn open_database_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match crate::store::LocalStore::open_file(&path).and_then(|store| {
            let ledger = store.load()?;
            Ok((store, ledger))
        }) {
            Ok((store, ledger)) => {
                self.file_cleanup_pending = store.retry_case_file_cleanup().is_err();
                self.local_store = Some(store);
                self.ledger_generation = self.ledger_generation.wrapping_add(1);
                self.subject_file_busy = None;
                self.deleting_file = None;
                self.trash_purge_busy = None;
                self.subject_file_error = None;
                self.ledger = ledger;
                self.banner = None;
                self.settings.active_database_file = Some(path);
                self.persist_settings(cx);
                self.refresh_lookups(cx);
                window.push_notification(
                    gpui_kit::component::notification::Notification::success(
                        "Đã mở cơ sở dữ liệu có sẵn.",
                    ),
                    cx,
                );
            }
            Err(error) => self.show_error(error.to_string(), window, cx),
        }
    }

    fn switch_storage_directory(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = crate::store::LocalStore::open(&path).and_then(|mut store| {
            let mut ledger = store.load()?;
            if ledger.subjects.is_empty()
                && ledger.cases.is_empty()
                && store
                    .document_books()?
                    .iter()
                    .all(|book| book.id == DEFAULT_DOCUMENT_BOOK_ID)
            {
                if let Some(current) = self
                    .local_store
                    .as_ref()
                    .filter(|current| current.path() != store.path())
                {
                    store = current.copy_to_directory(&path)?;
                    ledger = store.load()?;
                }
            }
            Ok((store, ledger))
        });
        match result {
            Ok((store, ledger)) => {
                self.file_cleanup_pending = store.retry_case_file_cleanup().is_err();
                self.local_store = Some(store);
                self.ledger_generation = self.ledger_generation.wrapping_add(1);
                self.subject_file_busy = None;
                self.deleting_file = None;
                self.trash_purge_busy = None;
                self.subject_file_error = None;
                self.ledger = ledger;
                self.banner = None;
                self.settings.storage_directory = path;
                self.settings.active_database_file = None;
                self.persist_settings(cx);
                self.refresh_lookups(cx);
                window.push_notification(
                    gpui_kit::component::notification::Notification::success(
                        "Đã đổi thư mục cơ sở dữ liệu.",
                    ),
                    cx,
                );
            }
            Err(error) => self.show_error(error.to_string(), window, cx),
        }
    }

    fn persist_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.settings.save() {
            self.banner = Some(error.to_string().into());
        }
        cx.notify();
    }

    pub(super) fn refresh_sector_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut values = vec![SharedString::from("Tất cả lĩnh vực")];
        values.extend(self.settings.sectors.iter().cloned().map(Into::into));
        for page in [
            super::navigation::Page::Cases,
            super::navigation::Page::Trash,
        ] {
            self.lookup(page).filter.update(cx, |filter, cx| {
                filter.set_items(values.clone(), window, cx)
            });
            self.refresh_table(page, cx);
        }
    }
}
