use super::Shell;
use super::forms::{FieldSpec, Fields, Kind};
use super::navigation::{CaseTab, Child};
use super::widgets::{caption, details, placeholder, section, small_table, text_cell};
use crate::domain::{Attachment as Document, Case, Id, Outcome, format_date, money};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable, Icon, WindowExt,
    attachment::{
        Attachment, AttachmentActions, AttachmentContent, AttachmentDescription, AttachmentMedia,
        AttachmentTitle,
    },
    button::{Button, ButtonVariants},
    h_flex,
    notification::Notification,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, PathPromptOptions, Window, rems};
use std::path::{Path, PathBuf};

const FILE_KINDS: &[&str] = &[
    "Biên bản",
    "Quyết định",
    "Văn bản liên quan",
    "Tài liệu khác",
];

pub struct DocumentDraft {
    case_id: Id,
    path: Option<PathBuf>,
    fields: Fields,
    busy: bool,
    error: Option<String>,
}

impl Shell {
    pub(super) fn render_case_detail(
        &self,
        id: Id,
        tab: CaseTab,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(case) = self.ledger.case(id) else {
            return placeholder("Không tìm thấy vụ việc", "Hồ sơ có thể đã thay đổi.")
                .into_any_element();
        };
        let tabs = TabBar::new("case-tabs")
            .underline()
            .selected_index(tab.index())
            .children(
                CaseTab::ALL
                    .into_iter()
                    .map(|tab| Tab::new().label(tab.label())),
            )
            .on_click(cx.listener(|shell, index: &usize, _, cx| {
                if let Some(tab) = CaseTab::ALL.get(*index) {
                    shell.navigation.set_case_tab(*tab);
                    cx.notify();
                }
            }));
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
                section(
                    "Thông tin vụ việc",
                    v_flex()
                        .gap_3()
                        .child(details([
                            ("Mã vụ việc", case.code.clone()),
                            (
                                "Tên vụ việc",
                                if case.name.is_empty() {
                                    "Chưa đặt tên".into()
                                } else {
                                    case.name.clone()
                                },
                            ),
                            (
                                "Mã đối tượng",
                                case.parties
                                    .iter()
                                    .map(|party| party.subject_code.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            ),
                            ("Thời gian vi phạm", case.period.display()),
                            ("Địa điểm vi phạm", case.location.clone()),
                            ("Lĩnh vực", case.sector.clone()),
                            ("Hành vi", case.behavior.clone()),
                            ("Nguồn phát hiện", case.detection_source.clone()),
                            ("Cơ quan lưu hồ sơ", case.unit.clone()),
                            ("Kết quả xử lý", case.outcome.label().into()),
                            ("Ghi chú", case.notes.clone()),
                        ]))
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child("Đối tượng")
                                .children(parties),
                        ),
                )
                .into_any_element()
            }
            CaseTab::Minutes => {
                if let Some(minutes) = &case.minutes {
                    section(
                        "Biên bản vi phạm hành chính",
                        details([
                            ("Số biên bản", minutes.number.clone()),
                            ("Người lập", minutes.maker.clone()),
                            ("Ngày lập", format_date(minutes.date)),
                            ("Địa điểm lập", minutes.location.clone()),
                            ("Địa điểm vi phạm", minutes.violation_location.clone()),
                        ]),
                    )
                    .into_any_element()
                } else {
                    section(
                        "Biên bản vi phạm hành chính",
                        placeholder(
                            "Không có biên bản",
                            "Hồ sơ này không có biên bản vi phạm hành chính.",
                        ),
                    )
                    .into_any_element()
                }
            }
            CaseTab::Decision => match &case.outcome {
                Outcome::Sanctioned(decision) => {
                    let rows = decision
                        .measures
                        .iter()
                        .map(|measure| {
                            vec![
                                text_cell(measure.group.label()),
                                text_cell(measure.name.clone()),
                                text_cell(measure.reason.clone()),
                            ]
                        })
                        .collect::<Vec<_>>();
                    v_flex()
                        .gap_4()
                        .child(section(
                            "Quyết định xử phạt",
                            details([
                                ("Số quyết định", decision.number.clone()),
                                ("Ngày ban hành", format_date(decision.date)),
                                ("Cơ quan ban hành", decision.issuer.clone()),
                                ("Người ký", decision.signer.clone()),
                                ("Chức vụ / chức danh", decision.signer_title.clone()),
                                ("Hành vi vi phạm", case.behavior.clone()),
                                ("Văn bản", decision.legal_document.clone()),
                                ("Điều, khoản, điểm", decision.provision.clone()),
                                ("Hình thức chính", decision.main.kind.label().into()),
                                (
                                    "Tiền phạt",
                                    if case.fine() == 0 {
                                        "—".into()
                                    } else {
                                        format!("{} ₫", money(case.fine()))
                                    },
                                ),
                                ("Tình tiết", decision.circumstances.clone()),
                            ]),
                        ))
                        .when(!rows.is_empty(), |view| {
                            view.child(section(
                                "Biện pháp áp dụng",
                                small_table(
                                    &[("Nhóm", false), ("Biện pháp", false), ("Lý do", false)],
                                    rows,
                                    cx,
                                ),
                            ))
                        })
                        .into_any_element()
                }
                Outcome::Other { basis, reference } => section(
                    "Kết quả xử lý",
                    details([
                        ("Kết quả", "Không ra quyết định xử phạt".into()),
                        ("Căn cứ", basis.clone()),
                        ("Văn bản liên quan", reference.clone()),
                    ]),
                )
                .into_any_element(),
            },
            CaseTab::Documents => self.render_documents(case, cx),
        };
        v_flex()
            .w_full()
            .gap_4()
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(caption(
                        format!(
                            "{}  ·  {}  ·  {}  ·  {}",
                            case.code,
                            if case.name.is_empty() {
                                "Chưa đặt tên"
                            } else {
                                case.name.as_str()
                            },
                            format_date(case.period.start),
                            case.party_names()
                        ),
                        cx,
                    ))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Button::new("edit-case").outline().label("Sửa").on_click(
                                cx.listener(move |shell, _, window, cx| {
                                    shell.open(super::navigation::Child::EditCase(id), window, cx)
                                }),
                            ))
                            .child(Button::new("delete-case").danger().label("Xóa").on_click(
                                cx.listener(move |shell, _, window, cx| {
                                    shell.confirm_delete_case(id, window, cx)
                                }),
                            )),
                    ),
            )
            .child(tabs)
            .child(content)
            .into_any_element()
    }

    fn render_documents(&self, case: &Case, cx: &Context<Self>) -> AnyElement {
        let id = case.id;
        let rows = case.attachments.iter().map(|document| {
            let file = document.clone();
            let mut view = attachment_row(document);
            if self.local_store.is_some() {
                view = view.actions(
                    AttachmentActions::new().child(
                        Button::new(format!("save-file-{}", document.id))
                            .label("Lưu tệp…")
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.export_document(id, file.clone(), window, cx)
                            })),
                    ),
                );
            }
            view
        });
        section(
            "Tài liệu hồ sơ",
            v_flex()
                .gap_3()
                .child(
                    Button::new("add-document")
                        .self_end()
                        .icon(IconName::Plus)
                        .label("Thêm tài liệu…")
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            shell.open_document_sheet(id, window, cx)
                        })),
                )
                .when(case.attachments.is_empty(), |view| {
                    view.child(placeholder(
                        "Chưa có tài liệu",
                        "Có thể đính kèm bản sao biên bản, quyết định hoặc văn bản liên quan.",
                    ))
                })
                .children(rows),
        )
        .into_any_element()
    }

    fn open_document_sheet(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        static FILE_FIELDS: &[FieldSpec] = &[
            FieldSpec::new("file-folio", "Số bút lục", Kind::Text),
            FieldSpec::new("file-kind", "Loại tài liệu", Kind::Select(FILE_KINDS)).required(),
        ];
        let fields = Fields::new(
            FILE_FIELDS.iter().copied(),
            &[("file-kind", "Tài liệu khác")],
            window,
            cx,
        );
        self.document_draft = Some(DocumentDraft {
            case_id: id,
            path: None,
            fields,
            busy: false,
            error: None,
        });
        let owner = cx.weak_entity();
        window.open_sheet(cx, move |sheet, _, cx| {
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
            let body = v_flex()
                .gap_4()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("choose-document")
                                .label("Chọn tệp…")
                                .disabled(draft.busy)
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        owner
                                            .update(cx, |shell, cx| {
                                                shell.choose_document(window, cx)
                                            })
                                            .ok();
                                    }
                                }),
                        )
                        .child(caption(choice, cx)),
                )
                .child(draft.fields.grid(["file-kind", "file-folio"], 1, &[]))
                .when_some(error, |view, error| {
                    view.child(gpui_kit::component::alert::Alert::error(
                        "document-error",
                        error,
                    ))
                });
            sheet
                .title("Thêm tài liệu hồ sơ")
                .size(rems(28.0))
                .child(body)
                .footer(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("close-document")
                                .label("Đóng")
                                .disabled(draft.busy)
                                .on_click(|_, window, cx| window.close_sheet(cx)),
                        )
                        .child(
                            Button::new("store-document")
                                .primary()
                                .label("Lưu vào hồ sơ")
                                .disabled(draft.path.is_none())
                                .loading(draft.busy)
                                .on_click({
                                    let owner = owner.clone();
                                    move |_, window, cx| {
                                        owner
                                            .update(cx, |shell, cx| shell.save_document(window, cx))
                                            .ok();
                                    }
                                }),
                        ),
                )
        });
    }

    fn choose_document(&mut self, window: &Window, cx: &Context<Self>) {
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
                    if let Some(draft) = &mut shell.document_draft {
                        draft.path = paths.into_iter().next();
                        draft.error = None;
                        cx.notify();
                        window.refresh();
                    }
                })
                .ok();
        })
        .detach();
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
        if let (Some(store), Some(case)) =
            (self.local_store.clone(), self.ledger.case(case_id).cloned())
        {
            let ledger = self.ledger.clone();
            draft.busy = true;
            self.run_job(
                move || store.attach_file(case, &path, kind, folio, &ledger),
                move |shell, result, window, cx| {
                    if let Some(draft) = &mut shell.document_draft {
                        draft.busy = false;
                    }
                    match result {
                        Ok(case) => {
                            if let Some(saved) = shell
                                .ledger
                                .cases
                                .iter_mut()
                                .find(|saved| saved.id == case_id)
                            {
                                *saved = case;
                            }
                            window.close_sheet(cx);
                            window.push_notification(
                                Notification::success("Đã lưu tài liệu vào hồ sơ."),
                                cx,
                            );
                        }
                        Err(error) => {
                            if let Some(draft) = &mut shell.document_draft {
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
        let updated = if let Some(record) = self
            .ledger
            .cases
            .iter_mut()
            .find(|record| record.id == case_id)
        {
            record.attachments.push(Document {
                id: Id::new_v4(),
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
            window.close_sheet(cx);
            window.push_notification(Notification::success("Đã thêm tài liệu vào hồ sơ."), cx);
            cx.notify();
        }
    }

    fn export_document(
        &mut self,
        case_id: Id,
        document: Document,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let Some(store) = self.local_store.clone() else {
            return;
        };
        let output = cx.prompt_for_new_path(Path::new("."), Some(&document.name));
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(path))) = output.await else {
                return;
            };
            owner
                .update_in(cx, |shell, window, cx| {
                    shell.run_job(
                        move || store.extract_file(case_id, document.id, &path),
                        |shell, result, window, cx| match result {
                            Ok(()) => window.push_notification(
                                Notification::success("Đã lưu bản sao tài liệu."),
                                cx,
                            ),
                            Err(error) => shell.show_error(error.to_string(), window, cx),
                        },
                        window,
                        cx,
                    );
                })
                .ok();
        })
        .detach();
    }
}

fn attachment_row(document: &Document) -> Attachment {
    Attachment::new()
        .id(format!("document-{}", document.id))
        .w_full()
        .media(AttachmentMedia::new().child(Icon::new(IconName::FileText)))
        .content(
            AttachmentContent::new()
                .title(AttachmentTitle::new(document.name.clone()))
                .description(AttachmentDescription::new(if document.folio.is_empty() {
                    document.document_type.clone()
                } else {
                    format!("{}  ·  Bút lục {}", document.document_type, document.folio)
                })),
        )
}
