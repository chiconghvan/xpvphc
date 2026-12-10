use super::{
    Shell,
    navigation::{Child, Page},
};
use crate::domain::Id;
use gpui_kit::component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Focusable, Window, div};

impl Shell {
    pub(super) fn set_trash_preview(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trash_preview_open = open && self.selected_trash.is_some();
        self.focus_trash(window, cx);
        cx.notify();
    }

    fn focus_trash(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_trash.is_some() {
            self.trash.table.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.trash
                .search
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        }
    }

    pub(super) fn trash_commands(&self, id: Id, cx: &Context<Self>) -> Div {
        let blocked = match self.case_has_linked_numbers(id) {
            Some(true) => Some(
                "Còn văn bản đã cấp số liên kết. Xử lý văn bản tại Cấp số văn bản trước khi xóa vụ việc.",
            ),
            None => Some("Chưa đọc được danh sách văn bản đã cấp số của kho dữ liệu."),
            Some(false) => None,
        };
        let busy = self.trash_purge_busy.is_some();
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new(format!("restore-case-{id}"))
                            .label("Khôi phục")
                            .disabled(busy)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.restore_case(id, window, cx)
                            })),
                    )
                    .child(
                        Button::new(format!("purge-case-{id}"))
                            .outline()
                            .label("Xóa vĩnh viễn…")
                            .loading(self.trash_purge_busy == Some(id))
                            .disabled(blocked.is_some() || busy)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.confirm_purge_case(id, window, cx)
                            })),
                    ),
            )
            .when_some(blocked, |view, message| view.child(div().child(message)))
    }

    fn confirm_purge_case(&self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(case) = self.ledger.case(id).filter(|case| case.trashed) else {
            return;
        };
        let title = format!("Xóa vĩnh viễn {}?", case.code);
        let name = case.display_name().to_owned();
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog
                .title(title.clone())
                .child(
                    v_flex()
                        .gap_2()
                        .child(name.clone())
                        .child("Hồ sơ và các tệp đính kèm sẽ bị xóa và không thể khôi phục."),
                )
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            Button::new("cancel-purge")
                                .outline()
                                .label("Hủy")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-purge")
                                .danger()
                                .label("Xóa vĩnh viễn")
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let _ = owner.update(cx, |shell, cx| {
                                            shell.purge_case(id, window, cx)
                                        });
                                    }
                                }),
                        ),
                )
        });
    }

    fn purge_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ledger.case(id).is_some_and(|case| case.trashed) {
            return;
        }
        if self.trash_purge_busy.is_some() {
            return;
        }
        if let Some(store) = self.local_store.clone() {
            self.trash_purge_busy = Some(id);
            self.run_job(
                move || {
                    store.purge_trashed_case(id)?;
                    Ok::<_, crate::store::StoreError>(store.retry_case_file_cleanup().is_err())
                },
                move |shell, result, window, cx| {
                    shell.trash_purge_busy = None;
                    match result {
                        Ok(cleanup_pending) => {
                            shell.file_cleanup_pending = cleanup_pending;
                            shell.ledger.cases.retain(|case| case.id != id);
                            shell.finish_trash_change(id, window, cx);
                        }
                        Err(error) => {
                            shell.reload_numbered_documents(None, cx);
                            shell.show_error(error.to_string(), window, cx);
                        }
                    }
                },
                window,
                cx,
            );
            cx.notify();
        } else {
            self.ledger.cases.retain(|case| case.id != id);
            self.finish_trash_change(id, window, cx);
        }
    }

    fn restore_case(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if self.trash_purge_busy.is_some() {
            return;
        }
        if !self.ledger.case(id).is_some_and(|case| case.trashed) {
            return;
        }
        if let Some(store) = &self.local_store
            && let Err(error) = store.set_case_trashed(id, false)
        {
            self.show_error(error.to_string(), window, cx);
            return;
        }
        if let Some(case) = self.ledger.cases.iter_mut().find(|case| case.id == id) {
            case.trashed = false;
        }
        self.finish_trash_change(id, window, cx);
    }

    fn finish_trash_change(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let rows = &self.trash.table.read(cx).delegate().rows;
        self.selected_trash = rows
            .iter()
            .position(|row| row.target == id)
            .and_then(|index| {
                rows.get(index + 1)
                    .or_else(|| index.checked_sub(1).and_then(|prior| rows.get(prior)))
            })
            .map(|row| row.target);
        if matches!(self.navigation.child(), Some(Child::Case(open, _)) if open == id) {
            self.back(window, cx);
        }
        self.refresh_lookups(cx);
        if self.navigation.page() == Page::Trash {
            if self.selected_trash.is_none() {
                self.trash_preview_open = false;
            }
            self.focus_trash(window, cx);
        }
    }

    pub(super) fn retry_file_cleanup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.file_cleanup_pending = self
            .local_store
            .as_ref()
            .is_some_and(|store| store.retry_case_file_cleanup().is_err());
        if !self.file_cleanup_pending && self.navigation.page() == Page::Trash {
            self.focus_trash(window, cx);
        }
        cx.notify();
    }
}
