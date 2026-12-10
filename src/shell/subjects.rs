use super::Shell;
use super::files::{FileSource, FileTarget};
use super::forms::{FieldSpec as F, Fields, Kind};
use super::navigation::{CaseTab, Child};
use super::widgets::{details, placeholder, section, small_table, text_cell};
use crate::domain::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    collapsible::Collapsible,
    dialog::{DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle},
    h_flex,
    menu::{DropdownMenu, PopupMenuItem},
    notification::Notification,
    radio::{Radio, RadioGroup},
    scroll::ScrollableElement,
    select::SearchableVec,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, ExternalPaths, TestSupportExt, Window, div, rems};

const GENDERS: &[&str] = &["Nam", "Nữ", "Khác"];
const ORG: &[F] = &[
    F::new("organization-name", "Tên tổ chức", Kind::Text)
        .required()
        .wide(),
    F::new("enterprise-no", "Mã số doanh nghiệp", Kind::Text).compact(12.0),
    F::new("organization-id", "Mã định danh tổ chức", Kind::Text),
    F::new("headquarters", "Địa chỉ trụ sở", Kind::Text).wide(),
    F::new("registration-no", "Số GCN đăng ký kinh doanh", Kind::Text),
    F::new("registration-date", "Ngày cấp GCN", Kind::Date),
    F::new("registration-issuer", "Nơi cấp GCN", Kind::Text).wide(),
];
const EXTRA: &[F] = &[
    F::new("rep-title", "Chức vụ của người đại diện", Kind::Text),
    F::new("authorization-no", "Số văn bản ủy quyền", Kind::Text),
    F::new("authorization-scope", "Phạm vi ủy quyền", Kind::Text),
];
const PERSON_KEYS: [&str; 9] = [
    "person-name",
    "person-birth",
    "person-gender",
    "person-id",
    "person-id-date",
    "person-id-issuer",
    "person-permanent",
    "person-residential",
    "person-phone",
];
const REP_KEYS: [&str; 9] = [
    "rep-name",
    "rep-birth",
    "rep-gender",
    "rep-id",
    "rep-id-date",
    "rep-id-issuer",
    "rep-permanent",
    "rep-residential",
    "rep-phone",
];
const DELEGATE_KEYS: [&str; 9] = [
    "delegate-name",
    "delegate-birth",
    "delegate-gender",
    "delegate-id",
    "delegate-id-date",
    "delegate-id-issuer",
    "delegate-permanent",
    "delegate-residential",
    "delegate-phone",
];

fn person_specs(keys: [&'static str; 9], standard: bool, representative: bool) -> [F; 9] {
    let labels = [
        "Họ và tên",
        "Ngày sinh",
        "Giới tính",
        "Số CCCD",
        "Ngày cấp CCCD",
        "Nơi cấp CCCD",
        "Địa chỉ thường trú",
        "Địa chỉ cư trú",
        "Số điện thoại",
    ];
    let kinds = [
        Kind::Text,
        Kind::Date,
        Kind::Select(GENDERS),
        Kind::Text,
        Kind::Date,
        Kind::Text,
        Kind::Text,
        Kind::Text,
        Kind::Text,
    ];
    std::array::from_fn(|i| {
        let field = F::new(keys[i], labels[i], kinds[i]);
        let field = match i {
            0 | 6 | 7 => field.wide(),
            2 => field.compact(8.0),
            3 | 8 => field.compact(12.0),
            _ => field,
        };
        if i == 0 || (standard && matches!(i, 1 | 2 | 3 | 6)) || (representative && i == 7) {
            field.required()
        } else {
            field
        }
    })
}

fn append_person(initial: &mut Vec<(String, String)>, keys: [&str; 9], person: &Person) {
    let values = [
        person.name.clone(),
        person
            .birth_date
            .map_or(String::new(), |date| date.to_string()),
        person.gender.clone(),
        person.identity_number.clone(),
        person
            .identity_issued_on
            .map_or(String::new(), |date| date.to_string()),
        person.identity_issuer.clone(),
        person.permanent_address.clone(),
        person.residential_address.clone(),
        person.phone.clone(),
    ];
    initial.extend(
        keys.into_iter()
            .zip(values)
            .map(|(key, value)| (key.to_owned(), value)),
    );
}

pub struct SubjectDraft {
    id: Id,
    code: String,
    pub fields: Fields,
    kind: SubjectKind,
    has_delegate: bool,
    errors: Vec<FieldError>,
    pub(super) busy: bool,
}

impl SubjectDraft {
    pub(super) fn snapshot(&self, cx: &App) -> Vec<String> {
        let mut snapshot = self.fields.snapshot(cx);
        snapshot.extend([self.kind.label().to_owned(), self.has_delegate.to_string()]);
        snapshot
    }

    pub fn new(ledger: &Ledger, window: &mut Window, cx: &mut App) -> Self {
        Self::build(ledger, None, window, cx)
    }

    pub fn from_subject(
        ledger: &Ledger,
        subject: &Subject,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self::build(ledger, Some(subject), window, cx)
    }

    fn build(ledger: &Ledger, source: Option<&Subject>, window: &mut Window, cx: &mut App) -> Self {
        let mut initial: Vec<(String, String)> = Vec::new();
        let (kind, has_delegate) = match source.map(|subject| &subject.profile) {
            Some(SubjectProfile::Individual(person)) => {
                append_person(&mut initial, PERSON_KEYS, person);
                (SubjectKind::Individual, false)
            }
            Some(SubjectProfile::Organization(org)) => {
                for (key, value) in [
                    ("organization-name", org.name.clone()),
                    ("enterprise-no", org.enterprise_number.clone()),
                    ("organization-id", org.identifier.clone()),
                    ("headquarters", org.headquarters.clone()),
                    ("registration-no", org.registration_no.clone()),
                    (
                        "registration-date",
                        org.registration_issued_on
                            .map_or(String::new(), |date| date.to_string()),
                    ),
                    ("registration-issuer", org.registration_issuer.clone()),
                    ("rep-title", org.representative_title.clone()),
                    ("authorization-no", org.authorization_no.clone()),
                    ("authorization-scope", org.authorization_scope.clone()),
                ] {
                    initial.push((key.to_owned(), value));
                }
                append_person(&mut initial, REP_KEYS, &org.representative);
                if let Some(delegate) = &org.delegate {
                    append_person(&mut initial, DELEGATE_KEYS, delegate);
                }
                (SubjectKind::Organization, org.delegate.is_some())
            }
            None => (SubjectKind::Individual, false),
        };
        let initial_refs = initial
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect::<Vec<_>>();
        let fields = Fields::new(
            person_specs(PERSON_KEYS, true, false)
                .into_iter()
                .chain(ORG.iter().copied())
                .chain(person_specs(REP_KEYS, true, true))
                .chain(person_specs(DELEGATE_KEYS, false, false))
                .chain(EXTRA.iter().copied()),
            &initial_refs,
            window,
            cx,
        );
        Self {
            id: source.map_or_else(Id::new_v4, |subject| subject.id),
            code: source.map_or_else(
                || ledger.next_subject_code(),
                |subject| subject.code.clone(),
            ),
            fields,
            kind,
            has_delegate,
            errors: Vec::new(),
            busy: false,
        }
    }

    fn person(&self, keys: [&str; 9], cx: &App) -> Person {
        let read = |index: usize| self.fields.value(keys[index], cx);
        Person {
            name: read(0),
            birth_date: self.fields.date(keys[1], cx),
            gender: read(2),
            identity_number: read(3),
            identity_issued_on: self.fields.date(keys[4], cx),
            identity_issuer: read(5),
            permanent_address: read(6),
            residential_address: read(7),
            phone: read(8),
        }
    }

    fn subject(&self, cx: &App) -> Subject {
        let value = |key| self.fields.value(key, cx);
        let profile = match self.kind {
            SubjectKind::Individual => SubjectProfile::Individual(self.person(PERSON_KEYS, cx)),
            SubjectKind::Organization => SubjectProfile::Organization(Box::new(Organization {
                name: value("organization-name"),
                enterprise_number: value("enterprise-no"),
                identifier: value("organization-id"),
                headquarters: value("headquarters"),
                registration_no: value("registration-no"),
                registration_issued_on: self.fields.date("registration-date", cx),
                registration_issuer: value("registration-issuer"),
                representative: self.person(REP_KEYS, cx),
                representative_title: value("rep-title"),
                delegate: self.has_delegate.then(|| self.person(DELEGATE_KEYS, cx)),
                authorization_no: if self.has_delegate {
                    value("authorization-no")
                } else {
                    String::new()
                },
                authorization_scope: if self.has_delegate {
                    value("authorization-scope")
                } else {
                    String::new()
                },
            })),
        };
        Subject {
            id: self.id,
            code: self.code.clone(),
            profile,
        }
    }
}

impl Shell {
    pub(super) fn render_add_subject(
        &self,
        columns: usize,
        cx: &Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let draft = self.subject_draft.as_ref().expect("subject form exists");
        let groups = RadioGroup::horizontal("subject-kind")
            .selected_index(Some(usize::from(draft.kind == SubjectKind::Organization)))
            .child(Radio::new("kind-individual").label(SubjectKind::Individual.label()))
            .child(Radio::new("kind-organization").label(SubjectKind::Organization.label()))
            .on_change(cx.listener(|shell, selected: &usize, _, cx| {
                if let Some(draft) = &mut shell.subject_draft {
                    draft.kind = if *selected == 1 {
                        SubjectKind::Organization
                    } else {
                        SubjectKind::Individual
                    };
                    draft.errors.clear();
                }
                cx.notify();
            }));
        let fields = &draft.fields;
        let content = match draft.kind {
            SubjectKind::Individual => section(
                "Thông tin cá nhân",
                fields.grid(
                    [0, 1, 2, 8, 3, 4, 5, 6, 7].map(|index| PERSON_KEYS[index]),
                    columns,
                    &draft.errors,
                ),
            )
            .into_any_element(),
            SubjectKind::Organization => {
                let copy_address = Button::new("copy-permanent-address")
                    .outline()
                    .self_start()
                    .label("Dùng địa chỉ thường trú cho nơi cư trú")
                    .on_click(cx.listener(|shell, _, window, cx| {
                        if let Some(draft) = &shell.subject_draft {
                            let address = draft.fields.value("rep-permanent", cx);
                            draft
                                .fields
                                .set_text("rep-residential", address, window, cx);
                            cx.notify();
                        }
                    }));
                v_flex()
                    .gap_4()
                    .child(section(
                        "Thông tin tổ chức",
                        fields.grid(ORG.iter().map(|field| field.key), columns, &draft.errors),
                    ))
                    .child(section(
                        "Người đại diện",
                        v_flex()
                            .gap_2()
                            .child(fields.grid(
                                REP_KEYS.into_iter().chain(["rep-title"]),
                                columns,
                                &draft.errors,
                            ))
                            .child(copy_address),
                    ))
                    .child(section(
                        "Người được ủy quyền",
                        v_flex()
                            .gap_3()
                            .child(
                                Checkbox::new("has-delegate")
                                    .label("Có người được ủy quyền")
                                    .checked(draft.has_delegate)
                                    .on_change(cx.listener(|shell, checked: &bool, _, cx| {
                                        if let Some(draft) = &mut shell.subject_draft {
                                            draft.has_delegate = *checked;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Collapsible::new().open(draft.has_delegate).child(
                                    fields.grid(
                                        DELEGATE_KEYS
                                            .into_iter()
                                            .chain(["authorization-no", "authorization-scope"]),
                                        columns,
                                        &draft.errors,
                                    ),
                                ),
                            ),
                    ))
                    .into_any_element()
            }
        };
        let body = v_flex()
            .w_full()
            .gap_4()
            .child(details([("Mã đối tượng", draft.code.clone())]))
            .child(groups)
            .when_some(super::widgets::form_errors(&draft.errors), |body, error| {
                body.child(error)
            })
            .child(content);
        let footer = super::widgets::form_footer(cx)
            .child(
                Button::new("cancel-subject")
                    .mr_auto()
                    .outline()
                    .label("Hủy")
                    .disabled(draft.busy)
                    .on_click(
                        cx.listener(|shell, _, window, cx| shell.request_leave(None, window, cx)),
                    ),
            )
            .child(
                Button::new("save-subject")
                    .primary()
                    .label(
                        if self
                            .navigation
                            .child()
                            .is_some_and(|child| matches!(child, Child::EditSubject(_)))
                        {
                            "Lưu thay đổi"
                        } else {
                            "Thêm đối tượng"
                        },
                    )
                    .loading(draft.busy)
                    .icon(IconName::Check)
                    .on_click(cx.listener(|shell, _, window, cx| shell.save_subject(window, cx))),
            );
        (body.into_any_element(), footer.into_any_element())
    }

    pub(super) fn render_subject(
        &self,
        id: Id,
        width: gpui_kit::Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(subject) = self.ledger.subject(id) else {
            return placeholder("Không tìm thấy đối tượng", "Hồ sơ có thể đã thay đổi.")
                .into_any_element();
        };
        let columns = if width >= cx.theme().font_size * 37.0 {
            2
        } else {
            1
        };
        let cases = self
            .ledger
            .subject_cases(id)
            .map(|case| {
                let id = case.id;
                vec![
                    Button::new(format!("related-{}", case.id))
                        .small()
                        .outline()
                        .label(case.code.clone())
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            shell.open(Child::Case(id, CaseTab::Overview), window, cx)
                        }))
                        .into_any_element(),
                    text_cell(case.display_name().to_owned()),
                    text_cell(case.period.display()),
                    text_cell(case.sector.clone()),
                    text_cell(case.outcome.label()),
                    text_cell(if case.fine() == 0 {
                        "—".into()
                    } else {
                        format!("{} ₫", money(case.fine()))
                    }),
                ]
            })
            .collect::<Vec<_>>();
        let information = match &subject.profile {
            SubjectProfile::Individual(person) => {
                section("Thông tin cá nhân", person_details(person).columns(columns))
                    .into_any_element()
            }
            SubjectProfile::Organization(org) => {
                let representative = section(
                    "Người đại diện",
                    v_flex()
                        .gap_2()
                        .child(person_details(&org.representative))
                        .child(details([("Chức vụ", org.representative_title.clone())])),
                );
                v_flex()
                    .gap_3()
                    .child(section(
                        "Thông tin tổ chức",
                        v_flex()
                            .gap_2()
                            .child(
                                details([
                                    ("Mã số doanh nghiệp", org.enterprise_number.clone()),
                                    (
                                        "Ngày cấp GCN",
                                        org.registration_issued_on
                                            .map_or(String::new(), format_date),
                                    ),
                                    ("Mã định danh", org.identifier.clone()),
                                    ("Số GCN", org.registration_no.clone()),
                                ])
                                .columns(columns),
                            )
                            .child(details([
                                ("Địa chỉ trụ sở", org.headquarters.clone()),
                                ("Nơi cấp GCN", org.registration_issuer.clone()),
                            ])),
                    ))
                    .child(
                        h_flex()
                            .items_start()
                            .flex_wrap()
                            .gap_3()
                            .w_full()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .when(columns == 1, |item| {
                                        item.flex_basis(gpui_kit::relative(1.0))
                                    })
                                    .child(representative),
                            )
                            .when_some(org.delegate.as_ref(), |row, person| {
                                row.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .when(columns == 1, |item| {
                                            item.flex_basis(gpui_kit::relative(1.0))
                                        })
                                        .child(section(
                                            "Người được ủy quyền",
                                            v_flex().gap_2().child(person_details(person)).child(
                                                details([
                                                    (
                                                        "Văn bản ủy quyền",
                                                        org.authorization_no.clone(),
                                                    ),
                                                    ("Phạm vi", org.authorization_scope.clone()),
                                                ]),
                                            ),
                                        )),
                                )
                            }),
                    )
                    .into_any_element()
            }
        };
        let list = if cases.is_empty() {
            placeholder("Chưa có vụ việc", "Vụ việc đã ghi sổ sẽ xuất hiện tại đây.")
                .into_any_element()
        } else {
            small_table(
                &[
                    ("Mã vụ việc", false),
                    ("Tên vụ việc", false),
                    ("Ngày vi phạm", false),
                    ("Lĩnh vực", false),
                    ("Kết quả xử lý", false),
                    ("Tiền phạt", true),
                ],
                cases,
                cx,
            )
            .into_any_element()
        };
        v_flex()
            .gap_4()
            .child(information)
            .child(section("Vụ việc liên quan", list))
            .child(self.subject_documents(id, cx))
            .into_any_element()
    }

    pub(super) fn subject_commands(&self, id: Id, cx: &Context<Self>) -> Option<AnyElement> {
        self.ledger.subject(id)?;
        Some(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("edit-subject")
                        .label("Sửa")
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            shell.open(Child::EditSubject(id), window, cx);
                        })),
                )
                .child(
                    Button::new("subject-actions")
                        .outline()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("Thao tác đối tượng")
                        .tooltip("Thao tác đối tượng")
                        .dropdown_menu({
                            let owner = cx.weak_entity();
                            move |menu, _, _| {
                                let record_owner = owner.clone();
                                let delete_owner = owner.clone();
                                menu.item(PopupMenuItem::new("Ghi sổ vụ việc").on_click(
                                    move |_, window, cx| {
                                        let _ = record_owner.update(cx, |shell, cx| {
                                            shell.open(Child::Record, window, cx)
                                        });
                                    },
                                ))
                                .item(
                                    PopupMenuItem::new("Xóa đối tượng…").danger().on_click(
                                        move |_, window, cx| {
                                            let _ = delete_owner.update(cx, |shell, cx| {
                                                shell.confirm_delete_subject(id, window, cx)
                                            });
                                        },
                                    ),
                                )
                            }
                        }),
                )
                .into_any_element(),
        )
    }

    fn subject_documents(&self, id: Id, cx: &Context<Self>) -> AnyElement {
        let files = self
            .local_store
            .as_ref()
            .and_then(|store| store.subject_files(id).ok())
            .unwrap_or_default();
        section(
            "Tài liệu đối tượng",
            v_flex()
                .gap_2()
                .when(self.local_store.is_some(), |body| {
                    body.child(
                        super::widgets::file_drop_zone(
                            "subject-file-drop",
                            "Tệp từ 1 byte đến 32 MB",
                            cx,
                        )
                        .on_drop(
                            cx.listener(move |shell, paths: &ExternalPaths, window, cx| {
                                shell.accept_subject_file(id, paths.paths(), window, cx)
                            }),
                        )
                        .child(
                            Button::new("add-subject-file")
                                .label("Thêm tài liệu…")
                                .loading(self.subject_file_busy == Some(id))
                                .on_click(cx.listener(move |shell, _, window, cx| {
                                    shell.add_subject_file(id, window, cx)
                                })),
                        ),
                    )
                })
                .when_some(
                    self.subject_file_error
                        .as_ref()
                        .filter(|(subject, _)| *subject == id)
                        .map(|(_, error)| error.clone()),
                    |body, error| {
                        body.child(gpui_kit::component::alert::Alert::error(
                            "subject-file-error",
                            error,
                        ))
                    },
                )
                .when(files.is_empty(), |view| {
                    view.child(placeholder(
                        "Chưa có tài liệu",
                        "Tệp được lưu riêng trong thư mục hồ sơ đối tượng.",
                    ))
                })
                .children(files.into_iter().map(|(file_id, name, relative)| {
                    let source = self.local_store.as_ref().map(|store| {
                        FileSource::Path(
                            store
                                .path()
                                .parent()
                                .unwrap_or(std::path::Path::new("."))
                                .join(relative),
                        )
                    });
                    self.file_card(
                        format!("subject-file-{file_id}"),
                        name,
                        None,
                        source,
                        FileTarget::Subject(file_id),
                        cx,
                    )
                })),
        )
        .into_any_element()
    }

    fn add_subject_file(&mut self, subject_id: Id, window: &Window, cx: &Context<Self>) {
        if self.local_store.is_none() || self.subject_file_busy.is_some() {
            return;
        }
        let generation = self.ledger_generation;
        let selection = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Chọn tài liệu đối tượng".into()),
        });
        cx.spawn_in(window, async move |owner, cx| {
            let Ok(Ok(Some(paths))) = selection.await else {
                return;
            };
            owner
                .update_in(cx, |shell, window, cx| {
                    if generation == shell.ledger_generation {
                        shell.accept_subject_file(subject_id, &paths, window, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    fn accept_subject_file(
        &mut self,
        id: Id,
        paths: &[std::path::PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.subject_file_busy.is_some() {
            return;
        }
        let Some(store) = self.local_store.clone() else {
            return;
        };
        let path = match super::widgets::validate_attachment(paths) {
            Ok(path) => path,
            Err(error) => {
                self.subject_file_error = Some((id, error.into()));
                cx.notify();
                return;
            }
        };
        self.subject_file_busy = Some(id);
        self.subject_file_error = None;
        self.run_job(
            move || store.attach_subject_file(id, &path),
            move |shell, result, _, _| {
                shell.subject_file_busy = None;
                shell.subject_file_error = result.err().map(|error| (id, error.to_string().into()));
            },
            window,
            cx,
        );
        cx.notify();
    }

    pub(super) fn subject_preview(&self, cx: &Context<Self>) -> AnyElement {
        let body = match self.selected_subject.and_then(|id| self.ledger.subject(id)) {
            Some(subject) => {
                let id = subject.id;
                let info = match &subject.profile {
                    SubjectProfile::Individual(person) => {
                        section("Thông tin cá nhân", person_details(person)).into_any_element()
                    }
                    SubjectProfile::Organization(org) => section(
                        "Thông tin tổ chức",
                        details([
                            ("Tên tổ chức", org.name.clone()),
                            ("Mã số doanh nghiệp", org.enterprise_number.clone()),
                            ("Mã định danh", org.identifier.clone()),
                            ("Địa chỉ trụ sở", org.headquarters.clone()),
                            ("Người đại diện", org.representative.name.clone()),
                        ]),
                    )
                    .into_any_element(),
                };
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .child(subject.code.clone()),
                            )
                            .child(
                                Button::new("preview-edit-subject")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Pencil)
                                    .accessibility_label("Sửa đối tượng")
                                    .tooltip("Sửa đối tượng")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.open(Child::EditSubject(id), window, cx);
                                    })),
                            )
                            .child(
                                Button::new("preview-delete-subject")
                                    .small()
                                    .ghost()
                                    .icon(IconName::Trash)
                                    .accessibility_label("Xóa đối tượng")
                                    .tooltip("Xóa đối tượng")
                                    .on_click(cx.listener(move |shell, _, window, cx| {
                                        shell.confirm_delete_subject(id, window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(subject.name().to_owned()),
                    )
                    .child(
                        Button::new("open-subject")
                            .small()
                            .self_start()
                            .label("Mở hồ sơ")
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.open(Child::Subject(id), window, cx);
                            })),
                    )
                    .child(info)
                    .child(
                        details([
                            ("Loại đối tượng", subject.kind().label().to_owned()),
                            ("Số định danh", subject.displayed_id()),
                            ("Địa chỉ", subject.address().to_owned()),
                            (
                                "Vụ việc liên quan",
                                self.ledger.subject_cases(id).count().to_string(),
                            ),
                        ])
                        .label_width(rems(8.0)),
                    )
                    .into_any_element()
            }
            None => placeholder("Chưa có đối tượng", "Chọn một đối tượng trong danh sách.")
                .into_any_element(),
        };
        v_flex()
            .id("subject-preview")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(
                h_flex()
                    .h_8()
                    .px_3()
                    .gap_2()
                    .justify_between()
                    .flex_none()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child("Xem nhanh"),
                    )
                    .child(
                        Button::new("hide-subject-preview")
                            .small()
                            .ghost()
                            .icon(IconName::ChevronRight)
                            .accessibility_label("Ẩn xem nhanh")
                            .tooltip("Ẩn xem nhanh (Esc)")
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.hide_subject_preview(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(div().p_3().child(body))
                    .overflow_y_scrollbar(),
            )
            .into_any_element()
    }

    fn confirm_delete_subject(&self, id: Id, window: &mut Window, cx: &mut Context<Shell>) {
        let Some(subject) = self.ledger.subject(id) else {
            return;
        };
        let name = subject.name().to_owned();
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| dialog
            .child(DialogHeader::new().child(DialogTitle::new().child(format!("Xóa đối tượng “{name}”?")))
                .child(DialogDescription::new().child("Thông tin đối tượng sẽ bị xóa khỏi danh sách. Bản ghi vụ việc đã ghi sổ vẫn được giữ.")))
            .child(DialogContent::new())
            .child(DialogFooter::new().child(Button::new("cancel-delete-subject").outline().label("Hủy")
                .on_click(|_, window, cx| window.close_dialog(cx)))
                .child(Button::new("confirm-delete-subject").danger().label("Xóa")
                    .on_click({ let owner = owner.clone(); move |_, window, cx| {
                        window.close_dialog(cx);
                        owner.update(cx, |shell, cx| shell.delete_subject(id, window, cx)).ok();
                    }})))
        );
    }

    fn delete_subject(&mut self, id: Id, window: &mut Window, cx: &mut Context<Shell>) {
        let Some(code) = self.ledger.subject(id).map(|subject| subject.code.clone()) else {
            return;
        };
        if let Some(store) = &self.local_store {
            if let Err(error) = store.delete_subject_by_code(&code) {
                self.show_error(error.to_string(), window, cx);
                return;
            }
        }
        self.ledger.subjects.retain(|subject| subject.id != id);
        self.selected_subject = self.ledger.subjects.first().map(|subject| subject.id);
        if self.navigation.child() == Some(Child::Subject(id)) {
            self.navigation.back();
        }
        self.refresh_lookups(cx);
        cx.notify();
    }

    fn save_subject(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.subject_draft else {
            return;
        };
        if draft.busy {
            return;
        }
        let subject = draft.subject(cx);
        if let SubjectProfile::Individual(person) = &subject.profile
            && self
                .ledger
                .has_subject_identity_number(&person.identity_number, Some(subject.id))
        {
            self.reject_duplicate_identity(window, cx);
            return;
        }
        if let Err(errors) = validate_subject(&subject) {
            draft.errors = errors;
            if let Some(first) = draft.errors.first() {
                draft
                    .fields
                    .focus_error(first.field, &self.scroll, window, cx);
            }
            self.scroll_to_top(window, cx);
            return;
        }
        if let Some(store) = self.local_store.clone() {
            draft.busy = true;
            self.run_job(
                move || store.save_subject(subject),
                |shell, result, window, cx| {
                    if let Some(draft) = &mut shell.subject_draft {
                        draft.busy = false;
                    }
                    match result {
                        Ok(subject) => shell.subject_saved(subject, window, cx),
                        Err(crate::store::StoreError::DuplicateIdentity) => {
                            shell.reject_duplicate_identity(window, cx)
                        }
                        Err(error) => shell.show_error(error.to_string(), window, cx),
                    }
                },
                window,
                cx,
            );
        } else {
            let subject = subject;
            self.subject_saved(subject, window, cx);
        }
    }

    fn reject_duplicate_identity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(draft) = &mut self.subject_draft {
            draft.errors = vec![FieldError {
                field: "person-id",
                message: "Đã có đối tượng sử dụng CCCD này.",
            }];
            draft
                .fields
                .focus_error("person-id", &self.scroll, window, cx);
        }
        self.scroll_to_top(window, cx);
    }

    fn subject_saved(&mut self, subject: Subject, window: &mut Window, cx: &mut Context<Self>) {
        let id = subject.id;
        let code = subject.code.clone();
        let was_edit = matches!(self.navigation.child(), Some(Child::EditSubject(_)));
        self.ledger.subjects.retain(|existing| existing.id != id);
        self.ledger.subjects.insert(0, subject);
        let snapshot = self.ledger.subject(id).map(SubjectSnapshot::from);
        let mut changed_cases = Vec::new();
        if let Some(snapshot) = snapshot {
            for case in &mut self.ledger.cases {
                if let Some(party) = case
                    .parties
                    .iter_mut()
                    .find(|party| party.subject_code == code)
                {
                    *party = snapshot.clone();
                    changed_cases.push(case.clone());
                }
            }
        }
        if let Some(store) = &self.local_store {
            let ledger = self.ledger.clone();
            for case in changed_cases {
                if let Err(error) = store.save_case(case, &ledger) {
                    self.show_error(error.to_string(), window, cx);
                    return;
                }
            }
        }
        self.refresh_lookups(cx);
        if matches!(
            self.navigation.child(),
            Some(Child::AddSubject | Child::EditSubject(_))
        ) {
            self.back(window, cx);
            if matches!(
                self.navigation.child(),
                Some(Child::Record | Child::EditCase(_))
            ) {
                if let Some(draft) = &self.record {
                    draft.select_new_subject(&self.ledger, id, window, cx);
                }
            } else if let Some(draft) = &self.numbering {
                draft.case_subject.update(cx, |picker, cx| {
                    picker.set_items(
                        SearchableVec::new(super::subject_picker_options(&self.ledger)),
                        window,
                        cx,
                    );
                    picker.set_selected_value(&id, window, cx);
                });
            } else if !was_edit {
                self.open(Child::Subject(id), window, cx);
            }
        }
        window.push_notification(
            Notification::success(if was_edit {
                "Đã cập nhật đối tượng."
            } else {
                "Đã thêm đối tượng."
            }),
            cx,
        );
    }
}

fn person_details(person: &Person) -> gpui_kit::component::description_list::DescriptionList {
    details([
        ("Họ và tên", person.name.clone()),
        (
            "Ngày sinh",
            person.birth_date.map_or(String::new(), format_date),
        ),
        ("Giới tính", person.gender.clone()),
        ("Số CCCD", person.identity_number.clone()),
        (
            "Ngày cấp CCCD",
            person.identity_issued_on.map_or(String::new(), format_date),
        ),
        ("Nơi cấp CCCD", person.identity_issuer.clone()),
        ("Thường trú", person.permanent_address.clone()),
        ("Nơi cư trú", person.residential_address.clone()),
        ("Số điện thoại", person.phone.clone()),
    ])
}
