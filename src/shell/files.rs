use super::Shell;
use crate::domain::Id;
use crate::store::{LocalStore, Result};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, Sizable, WindowExt,
    attachment::{
        Attachment, AttachmentActions, AttachmentContent, AttachmentMedia, AttachmentTitle,
    },
    button::{Button, ButtonVariants},
    dialog::{DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    label::Label,
    notification::Notification,
};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub(super) enum FileSource {
    Case(LocalStore, Id, Id),
    Path(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FileTarget {
    Case(Id, Id),
    Subject(Id),
    Numbered(Id),
}

impl FileSource {
    fn copy_to(&self, destination: &Path) -> Result<()> {
        match self {
            Self::Case(store, case, file) => store.extract_file(*case, *file, destination),
            Self::Path(source) => {
                let mut input = File::open(source)?;
                std::io::copy(&mut input, &mut File::create(destination)?)?;
                Ok(())
            }
        }
    }
}

impl Shell {
    pub(super) fn file_card(
        &self,
        key: String,
        name: String,
        description: Option<String>,
        source: Option<FileSource>,
        target: FileTarget,
        cx: &Context<Self>,
    ) -> Attachment {
        let has_source = source.is_some();
        let deleting = self.deleting_file == Some(target);
        let saving_number = matches!(target, FileTarget::Numbered(_))
            && self.numbering.as_ref().is_some_and(|draft| draft.busy);
        let open_source = source.clone();
        let open_name = name.clone();
        let save_name = name.clone();
        let mut content =
            AttachmentContent::new().title(AttachmentTitle::new(name.clone()).whitespace_normal());
        let has_description = description.is_some();
        if let Some(description) = description {
            // AttachmentDescription truncates to one line even in a narrow preview.
            content = content.child(
                Label::new(description)
                    .id("file-description")
                    .text_xs()
                    .line_height(gpui_kit::relative(1.25))
                    .text_color(cx.theme().muted_foreground)
                    .whitespace_normal(),
            );
        }
        Attachment::new()
            .id(key.clone())
            .tooltip(name.clone())
            .w_full()
            // Horizontal Attachment uses a fixed chip height in Kit 0.13.0.
            .when(has_description, |card| card.h_auto().py_2())
            .media(AttachmentMedia::new().child(Icon::new(IconName::FileText)))
            .content(content)
            .actions(
                AttachmentActions::new()
                    .child(
                        Button::new(format!("open-{key}"))
                            .small()
                            .outline()
                            .icon(IconName::ExternalLink)
                            .accessibility_label(format!("Mở tệp {name}"))
                            .tooltip("Mở tệp")
                            .disabled(!has_source || deleting)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                if let Some(source) = &open_source {
                                    shell.open_file(source.clone(), open_name.clone(), window, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new(format!("save-{key}"))
                            .small()
                            .outline()
                            .icon(IconName::Download)
                            .accessibility_label(format!("Lưu tệp {name}"))
                            .tooltip("Lưu tệp…")
                            .disabled(!has_source || deleting)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                if let Some(source) = &source {
                                    shell.save_file(source.clone(), &save_name, window, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new(format!("delete-{key}"))
                            .small()
                            .outline()
                            .icon(IconName::Trash)
                            .accessibility_label(format!("Xóa tệp {name}"))
                            .tooltip("Xóa tệp…")
                            .disabled(!has_source || saving_number || self.deleting_file.is_some())
                            .loading(deleting)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.confirm_file_deletion(target, &name, window, cx);
                            })),
                    ),
            )
    }

    fn confirm_file_deletion(
        &self,
        target: FileTarget,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = format!("Xóa tệp {name}?");
        let numbered = match target {
            FileTarget::Numbered(id) => self.numbered_document(id),
            FileTarget::Case(case, file) => self.numbered_document_for_attachment(case, file),
            FileTarget::Subject(_) => None,
        };
        let mut description = "Tệp sẽ bị xóa khỏi hồ sơ và kho lưu trữ.".to_string();
        if let Some(numbered) = numbered {
            let number = numbered.display_number();
            description.push_str(&self.document_book_code(numbered.book_id).map_or_else(
                || format!(" Số {number} vẫn được giữ."),
                |book| format!(" Số {number} trong sổ {book} vẫn được giữ."),
            ));
        }
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child(title.clone()))
                        .child(DialogDescription::new().child(description.clone())),
                )
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("cancel-delete-file")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-delete-file")
                                .danger()
                                .label("Xóa tệp")
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let _ = owner.update(cx, |shell, cx| {
                                            shell.delete_file(target, window, cx);
                                        });
                                    }
                                }),
                        ),
                )
        });
    }

    fn delete_file(&mut self, target: FileTarget, window: &Window, cx: &mut Context<Self>) {
        let Some(store) = self.local_store.clone() else {
            return;
        };
        if self.deleting_file.is_some() {
            return;
        }
        self.deleting_file = Some(target);
        self.run_job(
            move || {
                let updated = match target {
                    FileTarget::Case(case, file) => {
                        store.delete_case_file(case, file)?;
                        Some((case, file))
                    }
                    FileTarget::Subject(file) => {
                        store.queue_subject_file_deletion(file)?;
                        None
                    }
                    FileTarget::Numbered(document) => store.detach_numbered_file(document)?,
                };
                Ok::<_, crate::store::StoreError>((
                    updated,
                    store.retry_case_file_cleanup().is_err(),
                ))
            },
            move |shell, result, window, cx| {
                shell.deleting_file = None;
                match result {
                    Ok((updated, cleanup_pending)) => {
                        shell.file_cleanup_pending = cleanup_pending;
                        if let Some((case_id, file_id)) = updated {
                            if let Some(case) = shell
                                .ledger
                                .cases
                                .iter_mut()
                                .find(|case| case.id == case_id)
                            {
                                case.attachments.retain(|file| file.id != file_id);
                            }
                        }
                        if !matches!(target, FileTarget::Subject(_)) {
                            shell.reload_numbered_documents(None, cx);
                        }
                        if let FileTarget::Numbered(id) = target
                            && let Some(document) = shell
                                .numbering
                                .as_mut()
                                .and_then(|draft| draft.editing.as_mut())
                                .filter(|document| document.id == id)
                        {
                            document.file_name.clear();
                            document.relative_path.clear();
                            document.attachment_id = None;
                        }
                        if !cleanup_pending {
                            window.push_notification(Notification::success("Đã xóa tệp."), cx);
                        }
                    }
                    Err(error) => {
                        shell.show_error(format!("Không thể xóa tệp. {error}"), window, cx)
                    }
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn open_file(
        &mut self,
        source: FileSource,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = if let Some(root) = &self.opened_files {
            root.clone()
        } else {
            match tempfile::Builder::new().prefix("so-xu-phat-").tempdir() {
                Ok(directory) => {
                    let root = Arc::new(directory);
                    self.opened_files = Some(root.clone());
                    root
                }
                Err(error) => {
                    self.show_error(format!("Không thể mở tệp. {error}"), window, cx);
                    return;
                }
            }
        };
        self.run_job(
            move || {
                let directory = tempfile::tempdir_in(root.path())?;
                let name = Path::new(&name)
                    .file_name()
                    .unwrap_or_else(|| std::ffi::OsStr::new("tai-lieu"));
                let path = directory.path().join(name);
                source.copy_to(&path)?;
                open::that_detached(&path)?;
                // Keep the copy available to the viewer for the app session.
                let _ = directory.keep();
                Ok::<(), crate::store::StoreError>(())
            },
            |shell, result, window, cx| {
                if let Err(error) = result {
                    shell.show_error(format!("Không thể mở tệp. {error}"), window, cx);
                }
            },
            window,
            cx,
        );
    }

    pub(super) fn save_file(
        &self,
        source: FileSource,
        name: &str,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let output = cx.prompt_for_new_path(Path::new("."), Some(name));
        let generation = self.ledger_generation;
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(path))) = output.await else {
                return;
            };
            let _ = owner.update_in(cx, |shell, window, cx| {
                if shell.ledger_generation == generation {
                    shell.run_job(
                        move || {
                            if let FileSource::Path(original) = &source
                                && path.exists()
                                && original.canonicalize()? == path.canonicalize()?
                            {
                                return Ok(());
                            }
                            let parent = path
                                .parent()
                                .filter(|parent| !parent.as_os_str().is_empty());
                            let file =
                                tempfile::NamedTempFile::new_in(parent.unwrap_or(Path::new(".")))?;
                            source.copy_to(file.path())?;
                            file.persist(path).map_err(|error| error.error)?;
                            Ok::<(), crate::store::StoreError>(())
                        },
                        |shell, result, window, cx| match result {
                            Ok(()) => window.push_notification(
                                Notification::success("Đã lưu bản sao tài liệu."),
                                cx,
                            ),
                            Err(error) => {
                                shell.show_error(format!("Không thể lưu tệp. {error}"), window, cx)
                            }
                        },
                        window,
                        cx,
                    );
                }
            });
        })
        .detach();
    }
}
