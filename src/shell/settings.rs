use super::Shell;
use super::widgets::{caption, scene_body, scene_header, section};
use crate::domain::{DEFAULT_DOCUMENT_BOOK_ID, SECTORS};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, WindowExt,
    button::{Button, ButtonVariants},
    form::{Field, Form},
    h_flex,
    input::Input,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, PathPromptOptions, SharedString, Window, div};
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
        let sectors = self
            .settings
            .sectors
            .iter()
            .enumerate()
            .map(|(index, sector)| {
                if self.editing_sector == Some(index) {
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .w_full()
                        .child(
                            Input::new(&self.sector_input)
                                .id("edit-sector-input")
                                .w_full(),
                        )
                        .child(
                            Button::new("save-sector-edit")
                                .primary()
                                .label("Lưu")
                                .on_click(cx.listener(move |shell, _, window, cx| {
                                    shell.save_sector(Some(index), window, cx)
                                })),
                        )
                        .child(
                            Button::new("cancel-sector-edit")
                                .outline()
                                .label("Hủy")
                                .on_click(cx.listener(|shell, _, _, cx| {
                                    shell.editing_sector = None;
                                    cx.notify();
                                })),
                        )
                        .into_any_element()
                } else {
                    h_flex()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .w_full()
                        .child(div().flex_1().min_w_0().child(sector.clone()))
                        .child(
                            Button::new(format!("edit-sector-{index}"))
                                .outline()
                                .label("Sửa")
                                .on_click(cx.listener(move |shell, _, window, cx| {
                                    shell.edit_sector(index, window, cx)
                                })),
                        )
                        .child(
                            Button::new(format!("delete-sector-{index}"))
                                .outline()
                                .label("Xóa")
                                .on_click(cx.listener(move |shell, _, window, cx| {
                                    shell.delete_sector(index, window, cx)
                                })),
                        )
                        .into_any_element()
                }
            });
        let body = match self.settings_tab {
            0 => section(
                "Lưu trữ cơ sở dữ liệu",
                v_flex()
                    .gap_2()
                    .child(caption(format!("Tệp đang sử dụng: {database_file}"), cx))
                    .child(
                        Button::new("import-database-file")
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label("Chọn file database có sẵn…")
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.choose_database_file(window, cx)
                            })),
                    )
                    .child(caption(storage_directory, cx))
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
            1 => section(
                "Giao diện",
                h_flex().gap_2().child(
                    Button::new("settings-theme")
                        .outline()
                        .icon(if dark { IconName::Sun } else { IconName::Moon })
                        .label(if dark {
                            "Dùng giao diện sáng"
                        } else {
                            "Dùng giao diện tối"
                        })
                        .on_click(cx.listener(|shell, _, _, cx| shell.toggle_theme(cx))),
                ),
            )
            .into_any_element(),
            2 => section(
                "Lĩnh vực xử phạt",
                v_flex()
                    .gap_2()
                    .child(
                        Form::vertical().columns(1).child(
                            Field::new().label("Tên lĩnh vực").child(
                                Input::new(&self.new_sector_input)
                                    .id("new-sector-input")
                                    .w_full(),
                            ),
                        ),
                    )
                    .child(Button::new("add-sector").label("Thêm lĩnh vực").on_click(
                        cx.listener(|shell, _, window, cx| shell.save_sector(None, window, cx)),
                    ))
                    .child(v_flex().gap_1().children(sectors)),
            )
            .into_any_element(),
            _ => self.render_document_books(cx),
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
                        shell.scroll_to_top(window, cx);
                    })),
            )
            .child(scene_body(&self.scroll, body))
            .into_any_element()
    }

    fn edit_sector(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sector) = self.settings.sectors.get(index).cloned() {
            self.sector_input
                .update(cx, |input, cx| input.set_value(sector, window, cx));
            self.editing_sector = Some(index);
            cx.notify();
        }
    }

    fn save_sector(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let input = if index.is_some() {
            &self.sector_input
        } else {
            &self.new_sector_input
        };
        let value = input.read(cx).value().trim().to_owned();
        if value.is_empty() {
            return;
        }
        if let Some(index) = index {
            if self
                .settings
                .sectors
                .iter()
                .enumerate()
                .any(|(other, sector)| other != index && sector.eq_ignore_ascii_case(&value))
            {
                return;
            }
            if let Some(sector) = self.settings.sectors.get_mut(index) {
                *sector = value;
            }
        } else if !self
            .settings
            .sectors
            .iter()
            .any(|sector| sector.eq_ignore_ascii_case(&value))
        {
            self.settings.sectors.push(value);
        }
        self.editing_sector = None;
        input.update(cx, |input, cx| input.set_value(String::new(), window, cx));
        self.persist_settings(cx);
        self.refresh_sector_options(window, cx);
        cx.notify();
    }

    fn delete_sector(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.settings.sectors.len() {
            self.settings.sectors.remove(index);
            if self.settings.sectors.is_empty() {
                self.settings.sectors.push("Khác".into());
            }
            self.persist_settings(cx);
            self.refresh_sector_options(window, cx);
            cx.notify();
        }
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
                self.local_store = Some(store);
                self.ledger = ledger;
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
                self.local_store = Some(store);
                self.ledger = ledger;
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

    fn refresh_sector_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut values = vec![SharedString::from("Tất cả lĩnh vực")];
        values.extend(self.settings.sectors.iter().cloned().map(Into::into));
        self.cases
            .filter
            .update(cx, |filter, cx| filter.set_items(values, window, cx));
        self.refresh_table(super::navigation::Page::Cases, cx);
    }
}
