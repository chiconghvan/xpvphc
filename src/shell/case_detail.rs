use super::Shell;
use super::files::{FileSource, FileTarget};
use super::forms::{FieldSpec, Fields, Kind};
use super::navigation::{CaseTab, Child};
use super::widgets::{details, placeholder, scene_title, section, small_table, text_cell};
use crate::domain::{
    Attachment as Document, Case, CaseOutcomeKind, Id, NumberedDocumentKind, Outcome, format_date,
    money,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    menu::{DropdownMenu, PopupMenuItem},
    notification::Notification,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, ExternalPaths, FocusHandle, PathPromptOptions, TestSupportExt, Window,
    div, rems,
};
use std::path::PathBuf;

const MINUTES_FILE: &str = "Biên bản VPHC";
const DECISION_FILE: &str = "QĐ xử phạt VPHC";

fn document_tab(kind: &str) -> CaseTab {
    match kind {
        MINUTES_FILE => CaseTab::Minutes,
        DECISION_FILE => CaseTab::Decision,
        _ => CaseTab::Documents,
    }
}

const FILE_KINDS: &[&str] = &[
    "Biên bản",
    "Quyết định",
    "Văn bản liên quan",
    "Tài liệu khác",
    MINUTES_FILE,
    DECISION_FILE,
];

pub struct DocumentDraft {
    id: Id,
    case_id: Id,
    path: Option<PathBuf>,
    fields: Fields,
    pub(super) busy: bool,
    error: Option<String>,
}

fn case_outcome_details(
    case: &Case,
    columns: usize,
    width: gpui_kit::Pixels,
    overview_link: Option<Button>,
    cx: &gpui_kit::App,
) -> AnyElement {
    let (decision, title) = match &case.outcome {
        Outcome::Sanctioned(decision) => (
            decision,
            if overview_link.is_some() {
                "Kết quả xử lý"
            } else {
                "Quyết định xử phạt"
            },
        ),
        Outcome::Other {
            kind,
            basis,
            reference,
        } => {
            let body =
                if *kind == CaseOutcomeKind::Pending && basis.is_empty() && reference.is_empty() {
                    div()
                        .child("Chưa ghi nhận kết quả xử lý")
                        .into_any_element()
                } else {
                    details([
                        ("Kết quả", kind.label().into()),
                        ("Căn cứ", basis.clone()),
                        ("Văn bản liên quan", reference.clone()),
                    ])
                    .into_any_element()
                };
            return section("Kết quả xử lý", body).into_any_element();
        }
    };
    let overview = overview_link.is_some();
    let additional_fine: i64 = decision.measures.iter().filter_map(|m| m.fine).sum();
    let format_fine = |amount| {
        if amount > 0 {
            format!("{} ₫", money(amount))
        } else {
            "—".into()
        }
    };
    let rows: Vec<_> = decision
        .measures
        .iter()
        .map(|measure| {
            vec![
                text_cell(measure.group.label()),
                text_cell(measure.name.clone()),
                text_cell(measure.reason.clone()),
            ]
        })
        .collect();
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    div()
                        .flex_1()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(overview_link),
        )
        .when(overview, |body| body.child("Đã ra quyết định xử phạt"))
        .child(
            div().id("case-decision-summary").test_support().child(
                details([
                    ("Số quyết định", decision.number.clone()),
                    (
                        "Ngày ban hành",
                        decision.date.map_or_else(String::new, format_date),
                    ),
                    ("Cơ quan ban hành", decision.issuer.clone()),
                    ("Người ký", decision.signer.clone()),
                    ("Chức vụ", decision.signer_title.clone()),
                    (
                        "Hình thức chính",
                        decision
                            .main
                            .kind
                            .map_or("", crate::domain::SanctionKind::label)
                            .into(),
                    ),
                ])
                .columns(columns),
            ),
        )
        .child(
            div()
                .id("case-fine-summary")
                .test_support()
                .child(if additional_fine > 0 {
                    details([
                        (
                            "Mức phạt chính",
                            format_fine(decision.main.fine.unwrap_or_default()),
                        ),
                        ("Phạt bổ sung", format_fine(additional_fine)),
                        ("Tổng tiền phạt", format_fine(case.fine())),
                    ])
                    .columns(columns)
                } else {
                    details([
                        (
                            "Mức phạt chính",
                            format_fine(decision.main.fine.unwrap_or_default()),
                        ),
                        ("Tổng tiền phạt", format_fine(case.fine())),
                    ])
                    .columns(columns)
                }),
        )
        .child(details([
            ("Văn bản", decision.legal_document.clone()),
            ("Điều, khoản, điểm", decision.provision.clone()),
        ]))
        .when(!overview && !case.behavior.is_empty(), |body| {
            body.child(section("Hành vi vi phạm", case.behavior.clone()))
        })
        .when(!decision.circumstances.is_empty(), |body| {
            body.child(section("Tình tiết", decision.circumstances.clone()))
        })
        .when(!rows.is_empty(), |body| {
            body.child(section(
                "Biện pháp áp dụng",
                small_table(
                    &[("Nhóm", false), ("Biện pháp", false), ("Lý do", false)],
                    rows,
                    width,
                    cx,
                ),
            ))
        })
        .into_any_element()
}

impl Shell {
    pub(super) fn case_tabs(&self, tab: CaseTab, cx: &Context<Self>) -> TabBar {
        TabBar::new("case-tabs")
            .menu(true)
            .underline()
            .selected_index(tab.index())
            .children(
                CaseTab::ALL
                    .into_iter()
                    .map(|tab| Tab::new().label(tab.label())),
            )
            .on_click(cx.listener(|shell, index: &usize, window, cx| {
                if let Some(tab) = CaseTab::ALL.get(*index)
                    && !matches!(shell.navigation.child(), Some(Child::Case(_, active)) if active == *tab)
                {
                    shell.navigation.set_case_tab(*tab);
                    shell.scroll_to_top(window, cx);
                }
            }))
    }

    pub(super) fn render_case_detail(
        &self,
        id: Id,
        tab: CaseTab,
        width: gpui_kit::Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(case) = self.ledger.case(id) else {
            return placeholder("Không tìm thấy vụ việc", "Hồ sơ có thể đã thay đổi.")
                .into_any_element();
        };
        let columns = if width >= cx.theme().font_size * 37.0 {
            2
        } else {
            1
        };
        let content = match tab {
            CaseTab::Overview => {
                let parties = case.parties.iter().map(|party| {
                    let id = party.id;
                    Button::new(format!("case-party-{}", party.id))
                        .label(format!("{} · {}", party.subject_code, party.name))
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            shell.open(Child::Subject(id), window, cx)
                        }))
                });
                v_flex()
                    .gap_4()
                    .child(case_outcome_details(
                        case,
                        columns,
                        width,
                        Some(
                            Button::new("overview-show-decision")
                                .outline()
                                .label("Xem quyết định")
                                .on_click(cx.listener(|shell, _, window, cx| {
                                    shell.navigation.set_case_tab(CaseTab::Decision);
                                    shell.scroll_to_top(window, cx);
                                })),
                        ),
                        cx,
                    ))
                    .child(section(
                        "Thông tin vụ việc",
                        v_flex()
                            .gap_3()
                            .child(
                                details([
                                    ("Ngày vi phạm", case.period.display()),
                                    ("Lĩnh vực", case.sector.clone()),
                                ])
                                .columns(columns),
                            )
                            .child(details([
                                ("Địa điểm vi phạm", case.location.clone()),
                                ("Cơ quan lưu hồ sơ", case.unit.clone()),
                            ]))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child("Đối tượng")
                                    .children(parties),
                            )
                            .when(!case.behavior.is_empty(), |body| {
                                body.child(section("Hành vi vi phạm", case.behavior.clone()))
                            })
                            .when(!case.notes.is_empty(), |body| {
                                body.child(section("Ghi chú", case.notes.clone()))
                            }),
                    ))
                    .into_any_element()
            }
            CaseTab::Minutes => {
                if let Some(minutes) = &case.minutes {
                    section(
                        "Biên bản vi phạm hành chính",
                        details([
                            ("Số biên bản", minutes.number.clone()),
                            (
                                "Ngày lập",
                                minutes.date.map_or_else(String::new, format_date),
                            ),
                        ])
                        .columns(columns),
                    )
                    .child(details([
                        ("Người lập", minutes.maker.clone()),
                        ("Địa điểm lập", minutes.location.clone()),
                        ("Địa điểm vi phạm", minutes.violation_location.clone()),
                    ]))
                    .into_any_element()
                } else {
                    section("Biên bản vi phạm hành chính", "Chưa có thông tin biên bản")
                        .into_any_element()
                }
            }
            CaseTab::Decision => case_outcome_details(case, columns, width, None, cx),
            CaseTab::Documents => self.render_documents(case, cx),
        };
        v_flex()
            .w_full()
            .gap_4()
            .child(content)
            .when_some(
                matches!(tab, CaseTab::Minutes | CaseTab::Decision)
                    .then(|| self.document_group(case, tab, cx))
                    .flatten(),
                |body, group| body.child(group),
            )
            .into_any_element()
    }

    pub(super) fn case_commands(&self, id: Id, cx: &Context<Self>) -> Option<AnyElement> {
        if self.ledger.case(id)?.trashed {
            return Some(self.trash_commands(id, cx).into_any_element());
        }
        Some(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(Button::new("edit-case").label("Sửa").on_click(cx.listener(
                    move |shell, _, window, cx| {
                        shell.open(super::navigation::Child::EditCase(id), window, cx);
                    },
                )))
                .child(
                    Button::new("case-actions")
                        .outline()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("Thao tác vụ việc")
                        .tooltip("Thao tác vụ việc")
                        .dropdown_menu({
                            let owner = cx.weak_entity();
                            move |menu, _, _| {
                                let owner = owner.clone();
                                menu.item(
                                    PopupMenuItem::new("Chuyển vào Thùng rác…")
                                        .danger()
                                        .on_click(move |_, window, cx| {
                                            let _ = owner.update(cx, |shell, cx| {
                                                shell.confirm_delete_case(id, window, cx)
                                            });
                                        }),
                                )
                            }
                        }),
                )
                .into_any_element(),
        )
    }

    fn document_rows(&self, case: &Case, tab: CaseTab, cx: &Context<Self>) -> Vec<AnyElement> {
        let id = case.id;
        let numbered_files: std::collections::HashMap<_, _> = self
            .numbered_documents_for_case(id)
            .filter_map(|document| Some((document.attachment_id?, document)))
            .collect();
        case.attachments
            .iter()
            .filter_map(|document| {
                let numbered = numbered_files.get(&document.id).copied();
                let file_tab = match numbered {
                    Some(numbered) => match numbered.kind {
                        Some(NumberedDocumentKind::ViolationMinutes) => CaseTab::Minutes,
                        Some(NumberedDocumentKind::SanctionDecision) => CaseTab::Decision,
                        _ => CaseTab::Documents,
                    },
                    None => document_tab(&document.document_type),
                };
                if file_tab != tab {
                    return None;
                }
                let source = self
                    .local_store
                    .clone()
                    .map(|store| FileSource::Case(store, id, document.id));
                let description = if let Some(numbered) = numbered {
                    let date = numbered
                        .numbered_at
                        .map_or(numbered.issue_date, |time| time.date_naive());
                    format!(
                        "{} · Số {} · {}",
                        numbered.kind_label(),
                        numbered.display_number(),
                        format_date(date),
                    )
                } else if document.document_type == "Văn bản cấp số" {
                    "Chưa phân loại".into()
                } else if document.folio.is_empty() {
                    document.document_type.clone()
                } else {
                    format!("{} · Bút lục {}", document.document_type, document.folio)
                };
                let view = self.file_card(
                    format!("document-{}", document.id),
                    document.name.clone(),
                    Some(description),
                    source,
                    FileTarget::Case(id, document.id),
                    cx,
                );
                Some(
                    div()
                        .id(format!("case-file-{}", document.id))
                        .test_support()
                        .aria_label(document.name.clone())
                        .when_some(
                            self.document_focus.as_ref().filter(|(id, _)| {
                                *id == document.id
                                    && matches!(self.navigation.child(), Some(Child::Case(_, _)))
                            }),
                            |root, (_, focus)| {
                                root.track_focus(focus).focus_visible(|style| {
                                    style.border_1().border_color(cx.theme().ring)
                                })
                            },
                        )
                        .child(view)
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn document_group(
        &self,
        case: &Case,
        tab: CaseTab,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::Div> {
        let rows = self.document_rows(case, tab, cx);
        (!rows.is_empty()).then(|| {
            section(
                match tab {
                    CaseTab::Minutes => "Tệp biên bản",
                    CaseTab::Decision => "Tệp quyết định",
                    _ => "Tài liệu liên quan",
                },
                v_flex().gap_1().children(rows),
            )
        })
    }

    pub(super) fn preview_documents(&self, case: &Case, cx: &Context<Self>) -> Option<AnyElement> {
        let groups: Vec<_> = [
            (CaseTab::Minutes, "BB VPHC"),
            (CaseTab::Decision, "QĐ XPHC"),
            (CaseTab::Documents, "Tài liệu liên quan"),
        ]
        .into_iter()
        .filter_map(|(tab, title)| {
            let rows = self.document_rows(case, tab, cx);
            (!rows.is_empty()).then(|| {
                section(title, v_flex().gap_1().children(rows))
                    .id(("preview-file-group", tab.index()))
            })
        })
        .collect();
        (!groups.is_empty()).then(|| {
            section("Tài liệu", v_flex().gap_2().children(groups))
                .id("preview-documents")
                .border_t_1()
                .border_color(cx.theme().border)
                .pt_2()
                .into_any_element()
        })
    }

    fn render_documents(&self, case: &Case, cx: &Context<Self>) -> AnyElement {
        let id = case.id;
        let rows = self.document_rows(case, CaseTab::Documents, cx);
        v_flex()
            .gap_2()
            .w_full()
            .child(
                h_flex()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child("Tài liệu hồ sơ")
                    .when(!case.trashed, |row| {
                        row.child(
                            Button::new("add-document")
                                .icon(IconName::Plus)
                                .label("Thêm tài liệu…")
                                .on_click(cx.listener(move |shell, _, window, cx| {
                                    shell.open_document_sheet(id, window, cx)
                                })),
                        )
                    }),
            )
            .when(rows.is_empty(), |body| {
                body.child("Chưa có tài liệu liên quan")
            })
            .children(rows)
            .into_any_element()
    }

    fn open_document_sheet(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if self.ledger.case(id).is_none_or(|case| case.trashed)
            || self.document_draft.as_ref().is_some_and(|draft| draft.busy)
        {
            return;
        }
        static FILE_FIELDS: &[FieldSpec] = &[
            FieldSpec::new("file-folio", "Số bút lục", Kind::Text).compact(8.0),
            FieldSpec::new("file-kind", "Loại tài liệu", Kind::Select(FILE_KINDS)).required(),
        ];
        let fields = Fields::new(
            FILE_FIELDS.iter().copied(),
            &[("file-kind", "Tài liệu khác")],
            window,
            cx,
        );
        self.document_draft = Some(DocumentDraft {
            id: Id::new_v4(),
            case_id: id,
            path: None,
            fields,
            busy: false,
            error: None,
        });
        let owner = cx.weak_entity();
        window.open_sheet(cx, move |sheet, window, cx| {
            let Some(entity) = owner.upgrade() else {
                return sheet;
            };
            let shell = entity.read(cx);
            let Some(draft) = &shell.document_draft else {
                return sheet;
            };
            let choice = draft
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map_or_else(
                    || "Chưa chọn tệp".into(),
                    |name| name.to_string_lossy().into_owned(),
                );
            let error = draft.error.clone();
            let save_owner = owner.clone();
            let save = Button::new("store-document")
                .primary()
                .label("Lưu")
                .accessibility_label("Lưu tài liệu vào hồ sơ")
                .disabled(draft.path.is_none() || draft.busy)
                .loading(draft.busy)
                .on_click(move |_, window, cx| {
                    let _ = save_owner.update(cx, |shell, cx| shell.save_document(window, cx));
                });
            let body = v_flex()
                .gap_4()
                .child(
                    draft
                        .fields
                        .grid_with_disabled(["file-kind"], 1, &[], draft.busy),
                )
                .child(
                    draft
                        .fields
                        .grid_with_disabled(["file-folio"], 1, &[], draft.busy),
                )
                .child(
                    super::widgets::file_drop_zone("document-drop", "Tệp từ 1 byte đến 32 MB", cx)
                        .on_drop({
                            let owner = owner.clone();
                            move |paths: &ExternalPaths, window, cx| {
                                let _ = owner.update(cx, |shell, cx| {
                                    shell.accept_document(paths.paths(), window, cx)
                                });
                            }
                        })
                        .child(div().min_w_0().child(choice))
                        .child(
                            Button::new("choose-document")
                                .label(if draft.path.is_some() {
                                    "Thay tệp…"
                                } else {
                                    "Chọn tệp…"
                                })
                                .disabled(draft.busy)
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        let _ = owner.update(cx, |shell, cx| {
                                            shell.choose_document(window, cx)
                                        });
                                    }
                                }),
                        ),
                )
                .when_some(error, |view, error| {
                    view.child(gpui_kit::component::alert::Alert::error(
                        "document-error",
                        error,
                    ))
                });
            sheet
                .title(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .mr_2()
                        .child(
                            scene_title("Thêm tài liệu hồ sơ")
                                .flex_basis(rems(0.0))
                                .text_base()
                                .whitespace_normal(),
                        )
                        .child(save.flex_none()),
                )
                .size(
                    (window.viewport_size().width - cx.theme().font_size)
                        .min(cx.theme().font_size * 28.0)
                        .max(cx.theme().font_size),
                )
                .child(body)
                .overlay_closable(!draft.busy)
                .on_close({
                    let owner = owner.clone();
                    move |_, _, cx| {
                        let _ = owner.update(cx, |shell, cx| {
                            if shell
                                .document_draft
                                .as_ref()
                                .is_some_and(|draft| !draft.busy)
                            {
                                shell.document_draft = None;
                                cx.notify();
                            }
                        });
                    }
                })
        });
    }

    fn choose_document(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(id) = self.document_draft.as_ref().map(|draft| draft.id) else {
            return;
        };
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn tài liệu hồ sơ".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(paths))) = selection.await else {
                return;
            };
            owner
                .update_in(cx, |shell, window, cx| {
                    if shell
                        .document_draft
                        .as_ref()
                        .is_some_and(|draft| draft.id == id)
                    {
                        shell.accept_document(&paths, window, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    fn accept_document(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.document_draft else {
            return;
        };
        if draft.busy {
            return;
        }
        match super::widgets::validate_attachment(paths) {
            Ok(path) => {
                draft.path = Some(path);
                draft.error = None;
            }
            Err(message) => draft.error = Some(message.into()),
        }
        cx.notify();
        window.refresh();
    }

    fn focus_saved_document(
        &mut self,
        tab: CaseTab,
        id: Id,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.navigation.set_case_tab(tab);
        self.scroll_to_top(window, cx);
        let handle: FocusHandle = cx.focus_handle().tab_stop(true);
        self.document_focus = Some((id, handle.clone()));
        window.on_next_frame(move |window, cx| handle.focus(window, cx));
    }

    fn save_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.document_draft.as_mut() else {
            return;
        };
        let Some(path) = draft.path.clone() else {
            return;
        };
        if draft.busy {
            return;
        }
        let case_id = draft.case_id;
        let kind = draft.fields.value("file-kind", cx);
        let folio = draft.fields.value("file-folio", cx);
        let tab = document_tab(&kind);
        if let (Some(store), Some(case)) =
            (self.local_store.clone(), self.ledger.case(case_id).cloned())
        {
            draft.busy = true;
            self.run_job(
                move || store.attach_case_file(case.id, &path, kind, folio),
                move |shell, result, window, cx| {
                    if let Some(draft) = &mut shell.document_draft {
                        draft.busy = false;
                    }
                    match result {
                        Ok(case) => {
                            let file_id = case.attachments.last().map(|file| file.id);
                            if let Some(saved) = shell
                                .ledger
                                .cases
                                .iter_mut()
                                .find(|saved| saved.id == case_id)
                            {
                                *saved = case;
                            }
                            shell.document_draft = None;
                            window.close_sheet(cx);
                            if matches!(shell.navigation.child(), Some(Child::Case(id, _)) if id == case_id)
                                && let Some(file_id) = file_id
                            {
                                shell.focus_saved_document(tab, file_id, window, cx);
                            }
                            window.push_notification(
                                Notification::success("Đã lưu tài liệu vào hồ sơ."),
                                cx,
                            );
                        }
                        Err(error) => {
                            if !window.has_active_sheet(cx) {
                                shell.document_draft = None;
                                shell.show_error(error.to_string(), window, cx);
                            } else if let Some(draft) = &mut shell.document_draft {
                                draft.error = Some(error.to_string());
                            }
                            window.refresh();
                        }
                    }
                },
                window,
                cx,
            );
            return;
        }
        let file_id = Id::new_v4();
        let updated = if let Some(record) = self
            .ledger
            .cases
            .iter_mut()
            .find(|record| record.id == case_id)
        {
            record.attachments.push(Document {
                id: file_id,
                name: path.file_name().map_or_else(
                    || "Tài liệu".into(),
                    |name| name.to_string_lossy().into_owned(),
                ),
                document_type: kind,
                folio,
                bytes: 0,
                sha256: String::new(),
            });
            Some(record.clone())
        } else {
            None
        };
        if updated.is_some() {
            self.document_draft = None;
            window.close_sheet(cx);
            self.focus_saved_document(tab, file_id, window, cx);
            window.push_notification(Notification::success("Đã thêm tài liệu vào hồ sơ."), cx);
            cx.notify();
        }
    }
}
