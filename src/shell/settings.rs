use super::Shell;
use super::widgets::{scene_bar, scene_body, scene_title};
use crate::domain::{DEFAULT_DOCUMENT_BOOK_ID, SECTORS};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Icon, WindowExt,
    button::Button,
    h_flex,
    input::{Input, InputState},
    label::Label,
    radio::{Radio, RadioGroup},
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, PathPromptOptions, SharedString, TestSupportExt, Window, div, rems,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SettingsTab {
    #[default]
    Storage,
    Appearance,
    Sectors,
    DocumentBooks,
    ExcelImport,
}
impl SettingsTab {
    fn index(self) -> usize {
        self as usize
    }
    fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Appearance,
            2 => Self::Sectors,
            3 => Self::DocumentBooks,
            4 => Self::ExcelImport,
            _ => Self::Storage,
        }
    }
}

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

const DATABASE_NAME: &str = "quan-ly-xp-vphc.sqlite3";

// Keep the existing application ID and settings for deployed installations.
fn project_dirs(debug: bool) -> Option<directories::ProjectDirs> {
    let application = if debug {
        "QuanLyXPVPHCDebug"
    } else {
        "QuanLyXPVPHC"
    };
    directories::ProjectDirs::from("vn", "SoXuPhat", application)
}

impl Default for AppSettings {
    fn default() -> Self {
        #[cfg(debug_assertions)]
        let storage_directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-data");
        #[cfg(not(debug_assertions))]
        let storage_directory = project_dirs(false)
            .map(|dirs| dirs.data_local_dir().to_path_buf())
            .unwrap_or_else(std::env::temp_dir);
        Self {
            active_database_file: cfg!(debug_assertions)
                .then(|| storage_directory.join(DATABASE_NAME)),
            storage_directory,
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
    pub(super) fn database_path(&self) -> PathBuf {
        self.active_database_file
            .clone()
            .unwrap_or_else(|| self.storage_directory.join(DATABASE_NAME))
    }

    fn config_path() -> Option<PathBuf> {
        project_dirs(cfg!(debug_assertions)).map(|dirs| dirs.config_dir().join("settings.json"))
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

fn storage_path_field(
    id: &'static str,
    label: &'static str,
    input: &Entity<InputState>,
    picker: Button,
) -> impl IntoElement {
    v_flex()
        .id(("storage-path-field", input.entity_id()))
        .gap_2()
        .child(Label::new(label))
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(input)
                            .id(id)
                            .aria_label(format!("{label}, chỉ đọc"))
                            .readonly(true)
                            .prefix(Icon::new(IconName::LockKeyhole))
                            .w_full(),
                    ),
                )
                .child(picker.flex_none()),
        )
}

impl Shell {
    fn render_storage_settings(&self, cx: &Context<Self>) -> impl IntoElement {
        let choose_file = "Mở tệp SQLite…";
        let choose_directory = "Chọn thư mục lưu trữ…";
        v_flex()
            .pt_2()
            .gap_4()
            .child(storage_path_field(
                "storage-database-path",
                "Tệp cơ sở dữ liệu đang dùng",
                &self.database_path_input,
                Button::new("import-database-file")
                    .outline()
                    .icon(IconName::FileText)
                    .accessibility_label(choose_file)
                    .tooltip(choose_file)
                    .on_click(
                        cx.listener(|shell, _, window, cx| shell.choose_database_file(window, cx)),
                    ),
            ))
            .child(storage_path_field(
                "storage-directory-path",
                "Thư mục lưu trữ của ứng dụng",
                &self.storage_directory_input,
                Button::new("choose-storage-directory")
                    .outline()
                    .icon(IconName::FolderOpen)
                    .accessibility_label(choose_directory)
                    .tooltip(choose_directory)
                    .on_click(cx.listener(|shell, _, window, cx| {
                        shell.choose_storage_directory(window, cx)
                    })),
            ))
    }

    pub(super) fn render_settings(
        &self,
        width: gpui_kit::Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let dark = cx.theme().is_dark();
        let tab = match self.settings_tab {
            SettingsTab::Storage => self.render_storage_settings(cx).into_any_element(),
            SettingsTab::Appearance => h_flex()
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
            SettingsTab::Sectors => self.render_catalog(false),
            SettingsTab::DocumentBooks => self.render_catalog(true),
            SettingsTab::ExcelImport => self.render_excel_import(width, cx),
        };
        v_flex()
            .gap_2()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                scene_bar(cx)
                    .child(scene_title("Cài đặt").flex_basis(rems(5.0)))
                    .children(match self.settings_tab {
                        SettingsTab::Sectors => Some(self.catalog_add_button(false, cx)),
                        SettingsTab::DocumentBooks if self.local_store.is_some() => {
                            Some(self.catalog_add_button(true, cx))
                        }
                        _ => None,
                    }),
            )
            .child(
                TabBar::new("settings-tabs")
                    .menu(true)
                    .underline()
                    .selected_index(self.settings_tab.index())
                    .children(
                        [
                            "Lưu trữ",
                            "Giao diện",
                            "Lĩnh vực xử phạt",
                            "Sổ văn bản",
                            "Nhập Excel",
                        ]
                        .map(|label| Tab::new().label(label)),
                    )
                    .on_click(cx.listener(|shell, tab: &usize, window, cx| {
                        shell.settings_tab = SettingsTab::from_index(*tab);
                        if shell.settings_tab == SettingsTab::DocumentBooks {
                            shell.reload_document_books(cx);
                        }
                        shell.refresh_catalogs(cx);
                        shell.scroll_to_top(window, cx);
                    })),
            )
            .child(
                if matches!(
                    self.settings_tab,
                    SettingsTab::Sectors | SettingsTab::DocumentBooks | SettingsTab::ExcelImport
                ) {
                    tab
                } else {
                    scene_body(&self.scroll, tab).into_any_element()
                },
            )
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

    fn choose_database_file(&mut self, window: &Window, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn tệp cơ sở dữ liệu Quản lý XP VPHC".into()),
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
                self.excel_import.reset(cx);
                self.subject_file_busy = None;
                self.deleting_file = None;
                self.trash_purge_busy = None;
                self.subject_file_error = None;
                self.ledger = ledger;
                self.banner = None;
                self.settings.active_database_file = Some(path);
                self.refresh_database_path(window, cx);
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
                self.excel_import.reset(cx);
                self.subject_file_busy = None;
                self.deleting_file = None;
                self.trash_purge_busy = None;
                self.subject_file_error = None;
                self.ledger = ledger;
                self.banner = None;
                self.settings.storage_directory = path;
                self.settings.active_database_file = None;
                self.refresh_database_path(window, cx);
                self.storage_directory_input.update(cx, |input, cx| {
                    let directory = self.settings.storage_directory.to_string_lossy();
                    input.set_value(directory.into_owned(), window, cx);
                });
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

    fn refresh_database_path(&self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.settings.database_path();
        self.database_path_input.update(cx, |input, cx| {
            input.set_value(path.to_string_lossy().into_owned(), window, cx);
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_and_release_use_separate_settings() {
        let release = directories::ProjectDirs::from("vn", "SoXuPhat", "QuanLyXPVPHC").unwrap();
        let debug = project_dirs(true).unwrap();
        assert_eq!(
            project_dirs(false).unwrap().config_dir(),
            release.config_dir()
        );
        assert_ne!(debug.config_dir(), release.config_dir());
        let expected = if cfg!(debug_assertions) {
            debug.config_dir()
        } else {
            release.config_dir()
        };
        assert_eq!(
            AppSettings::config_path().unwrap(),
            expected.join("settings.json")
        );
    }

    #[test]
    fn default_database_matches_build() {
        let settings = AppSettings::default();
        let release = project_dirs(false).unwrap();
        if cfg!(debug_assertions) {
            let demo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-data");
            assert_eq!(settings.storage_directory, demo);
            assert_eq!(
                settings.active_database_file,
                Some(demo.join(DATABASE_NAME))
            );
        } else {
            assert_eq!(settings.storage_directory, release.data_local_dir());
            assert_eq!(settings.active_database_file, None);
        }
    }
}
