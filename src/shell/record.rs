use super::Shell;
use super::forms::{FieldSpec as F, Fields, Kind};
use super::navigation::{CaseTab, Child};
use super::widgets::{caption, details, placeholder, section};
use crate::domain::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable, IndexPath, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    form::Form,
    h_flex,
    notification::Notification,
    select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState},
    stepper::{Stepper, StepperItem},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Subscription, TestSupportExt,
    Window, div, point, px,
};

const STEPS: [&str; 3] = ["Đối tượng", "Hồ sơ xử phạt", "Xác nhận thông tin"];
const OUTCOMES: &[&str] = &[
    "Xử phạt",
    "Không ra quyết định xử phạt",
    "Áp dụng nhắc nhở",
    "Chuyển truy cứu trách nhiệm hình sự",
];
const FORMS: &[&str] = &[
    "Cảnh cáo",
    "Đình chỉ hoạt động có thời hạn",
    "Phạt tiền",
    "Tịch thu tang vật, phương tiện VPHC",
    "Trục xuất",
    "Tước quyền sử dụng giấy phép, chứng chỉ hành nghề có thời hạn",
];
const SUPPLEMENTARY: &[&str] = &[
    "Không áp dụng",
    "Cảnh cáo",
    "Đình chỉ hoạt động có thời hạn",
    "Phạt tiền",
    "Tịch thu tang vật, phương tiện VPHC",
    "Trục xuất",
    "Tước quyền sử dụng giấy phép, chứng chỉ hành nghề có thời hạn",
];
const SPECS: &[F] = &[
    F::new("case-name", "Tên vụ việc", Kind::Text)
        .required()
        .wide(),
    F::new("minutes-number", "Số biên bản", Kind::Text).required(),
    F::new("minutes-maker", "Người lập", Kind::Text).required(),
    F::new("minutes-date", "Ngày lập", Kind::Date).required(),
    F::new("minutes-location", "Địa điểm lập", Kind::Text).required(),
    F::new(
        "minutes-violation-location",
        "Địa điểm vi phạm ghi trên BB",
        Kind::Text,
    )
    .required()
    .wide(),
    F::new("outcome", "Kết quả xử lý", Kind::Select(OUTCOMES)).required(),
    F::new("sector", "Lĩnh vực", Kind::Select(SECTORS)),
    F::new("violation-date", "Ngày vi phạm", Kind::Date).required(),
    F::new("violation-end", "Đến ngày", Kind::Date).required(),
    F::new("violation-location", "Địa điểm vi phạm", Kind::Text).required(),
    F::new("unit", "Cơ quan lưu hồ sơ", Kind::Text).required(),
    F::new(
        "detection-source",
        "Nguồn phát hiện",
        Kind::Select(DETECTION_SOURCES),
    ),
    F::new("decision-number", "Số quyết định", Kind::Text).required(),
    F::new("decision-date", "Ngày ban hành", Kind::Date).required(),
    F::new("decision-issuer", "Cơ quan ban hành", Kind::Text).required(),
    F::new("decision-signer", "Người ký", Kind::Text).required(),
    F::new("decision-title", "Chức vụ / chức danh", Kind::Text).required(),
    F::new("behavior", "Hành vi vi phạm", Kind::Long)
        .required()
        .wide(),
    F::new("legal-document", "Văn bản", Kind::Text).required(),
    F::new("legal-provision", "Điều, khoản, điểm", Kind::Text).required(),
    F::new("sanction", "Hình thức chính", Kind::Select(FORMS)).required(),
    F::new("fine", "Mức phạt (đồng)", Kind::Number).required(),
    F::new("extra", "Hình thức bổ sung", Kind::Select(SUPPLEMENTARY)),
    F::new("extra-fine", "Mức phạt bổ sung (đồng)", Kind::Number).required(),
    F::new("remedy", "Biện pháp khắc phục", Kind::Text),
    F::new("prevention", "Biện pháp ngăn chặn", Kind::Text),
    F::new("prevention-reason", "Lý do áp dụng ngăn chặn", Kind::Text),
    F::new("prevention-date", "Ngày áp dụng ngăn chặn", Kind::Date),
    F::new(
        "circumstances",
        "Tình tiết tăng nặng hoặc giảm nhẹ",
        Kind::Long,
    )
    .wide(),
    F::new("outcome-reference", "Số văn bản liên quan", Kind::Text),
    F::new("outcome-basis", "Căn cứ và nội dung kết quả", Kind::Long)
        .required()
        .wide(),
    F::new("notes", "Ghi chú", Kind::Long).wide(),
];

#[derive(Clone)]
struct SubjectOption {
    id: Id,
    title: SharedString,
    search_key: String,
}

impl SelectItem for SubjectOption {
    type Value = Id;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Id {
        &self.id
    }

    fn matches(&self, query: &str) -> bool {
        self.search_key.contains(&lookup_key(query))
    }
}

fn subject_options(ledger: &Ledger) -> Vec<SubjectOption> {
    ledger
        .subjects
        .iter()
        .map(|subject| {
            let title = format!(
                "{} · {} · {}",
                subject.code,
                subject.name(),
                subject.kind().label()
            );
            let search_key = lookup_key(&title);
            SubjectOption {
                id: subject.id,
                title: title.into(),
                search_key,
            }
        })
        .collect()
}

pub struct RecordDraft {
    pub fields: Fields,
    pub step: usize,
    subject_picker: Entity<SelectState<SearchableVec<SubjectOption>>>,
    pub range: bool,
    pub has_minutes: bool,
    pub errors: Vec<FieldError>,
    pub review: Option<Case>,
    pub busy: bool,
    id: Id,
    code: String,
    decision_id: Id,
    minutes_id: Id,
    attachments: Vec<Attachment>,
    additional_parties: Vec<SubjectSnapshot>,
    _subscriptions: Vec<Subscription>,
}

impl RecordDraft {
    pub fn new(
        ledger: &Ledger,
        selected: Option<Id>,
        demo: bool,
        sectors: &[String],
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        Self::build(ledger, selected, demo, sectors, None, window, cx)
    }

    pub fn from_case(
        ledger: &Ledger,
        case: &Case,
        demo: bool,
        sectors: &[String],
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        Self::build(
            ledger,
            case.parties.first().map(|party| party.id),
            demo,
            sectors,
            Some(case),
            window,
            cx,
        )
    }

    fn build(
        ledger: &Ledger,
        selected: Option<Id>,
        demo: bool,
        sectors: &[String],
        source: Option<&Case>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let mut initial = vec![
            ("outcome".to_owned(), OUTCOMES[0].to_owned()),
            ("sanction".to_owned(), FORMS[2].to_owned()),
            ("extra".to_owned(), SUPPLEMENTARY[0].to_owned()),
        ];
        if demo {
            initial.extend(
                [
                    ("unit", crate::demo::UNIT),
                    ("decision-issuer", crate::demo::UNIT),
                ]
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned())),
            );
        }
        if let Some(case) = source {
            let mut add = |key: &'static str, value: String| {
                if let Some((_, current)) = initial.iter_mut().find(|(current, _)| current == key) {
                    *current = value;
                } else {
                    initial.push((key.to_owned(), value));
                }
            };
            add("sector", case.sector.clone());
            add("case-name", case.name.clone());
            add("violation-date", case.period.start.to_string());
            add(
                "violation-end",
                case.period
                    .end
                    .map_or(String::new(), |date| date.to_string()),
            );
            add("violation-location", case.location.clone());
            add("unit", case.unit.clone());
            add("detection-source", case.detection_source.clone());
            add("behavior", case.behavior.clone());
            add("notes", case.notes.clone());
            if let Some(minutes) = &case.minutes {
                add("minutes-number", minutes.number.clone());
                add("minutes-maker", minutes.maker.clone());
                add("minutes-date", minutes.date.to_string());
                add("minutes-location", minutes.location.clone());
                add(
                    "minutes-violation-location",
                    minutes.violation_location.clone(),
                );
            }
            match &case.outcome {
                Outcome::Sanctioned(decision) => {
                    add("decision-number", decision.number.clone());
                    add("decision-date", decision.date.to_string());
                    add("decision-issuer", decision.issuer.clone());
                    add("decision-signer", decision.signer.clone());
                    add("decision-title", decision.signer_title.clone());
                    add("legal-document", decision.legal_document.clone());
                    add("legal-provision", decision.provision.clone());
                    add("sanction", decision.main.kind.label().into());
                    add("fine", decision.main.fine.unwrap_or(0).to_string());
                    add("circumstances", decision.circumstances.clone());
                    if let Some(measure) = decision
                        .measures
                        .iter()
                        .find(|measure| measure.group == MeasureGroup::Supplementary)
                    {
                        add("extra", measure.name.clone());
                        add("extra-fine", measure.fine.unwrap_or(0).to_string());
                    }
                    if let Some(measure) = decision
                        .measures
                        .iter()
                        .find(|measure| measure.group == MeasureGroup::Remedy)
                    {
                        add("remedy", measure.name.clone());
                    }
                    if let Some(measure) = decision
                        .measures
                        .iter()
                        .find(|measure| measure.group == MeasureGroup::Preventive)
                    {
                        add("prevention", measure.name.clone());
                        add("prevention-reason", measure.reason.clone());
                        add(
                            "prevention-date",
                            measure
                                .applied_on
                                .map_or(String::new(), |date| date.to_string()),
                        );
                    }
                }
                Outcome::Other { basis, reference } => {
                    add("outcome", OUTCOMES[1].to_owned());
                    add("outcome-basis", basis.clone());
                    add("outcome-reference", reference.clone());
                }
            }
        }
        let initial_refs = initial
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect::<Vec<_>>();
        let mut sector_options = sectors.to_vec();
        if let Some(case) =
            source.filter(|case| !sectors.iter().any(|sector| sector == &case.sector))
        {
            sector_options.push(case.sector.clone());
        }
        let fields = Fields::new_with_select_overrides(
            SPECS.iter().copied(),
            &initial_refs,
            &[("sector", sector_options)],
            window,
            cx,
        );
        let options = subject_options(ledger);
        let selected_index = options
            .iter()
            .position(|option| Some(option.id) == selected)
            .map(IndexPath::new);
        let subject_picker = cx.new(|cx| {
            SelectState::new(SearchableVec::new(options), selected_index, window, cx)
                .searchable(true)
        });
        let mut subscriptions: Vec<_> = ["outcome", "sanction", "extra"]
            .map(|key| {
                cx.subscribe(
                    &fields.select(key),
                    |_, _, _: &SelectEvent<Vec<SharedString>>, cx| cx.notify(),
                )
            })
            .into();
        subscriptions.push(
            cx.subscribe(&subject_picker, |shell, _, _: &SelectEvent<_>, cx| {
                if let Some(draft) = &mut shell.record {
                    draft.errors.clear();
                }
                cx.notify();
            }),
        );
        Self {
            fields,
            step: 0,
            subject_picker,
            range: source.is_some_and(|case| case.period.end.is_some()),
            has_minutes: source.is_some_and(|case| case.minutes.is_some()),
            errors: Vec::new(),
            review: None,
            busy: false,
            id: source.map_or_else(Id::new_v4, |case| case.id),
            code: source.map_or_else(|| ledger.next_case_code(), |case| case.code.clone()),
            decision_id: source
                .and_then(Case::decision)
                .map_or_else(Id::new_v4, |decision| decision.id),
            minutes_id: source
                .and_then(|case| case.minutes.as_ref())
                .map_or_else(Id::new_v4, |minutes| minutes.id),
            attachments: source.map_or_else(Vec::new, |case| case.attachments.clone()),
            additional_parties: source.map_or_else(Vec::new, |case| {
                case.parties.iter().skip(1).cloned().collect()
            }),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn select_new_subject(
        &self,
        ledger: &Ledger,
        id: Id,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.subject_picker.update(cx, |picker, cx| {
            picker.set_items(SearchableVec::new(subject_options(ledger)), window, cx);
            picker.set_selected_value(&id, window, cx);
        });
    }

    fn has_decision(&self, cx: &App) -> bool {
        self.fields.index("outcome", cx) == Some(0)
    }

    fn collect(&self, ledger: &Ledger, cx: &App) -> Result<Case, Vec<FieldError>> {
        let text = |key| self.fields.value(key, cx);
        let date = |key| self.fields.date(key, cx);
        let fine = |key| text(key).parse::<i64>().ok();
        let subject = self
            .subject_picker
            .read(cx)
            .selected_value()
            .and_then(|id| ledger.subject(*id));
        let mut check = Validation::default();
        check.require("subject", subject.is_some(), "Cần chọn đối tượng vi phạm.");
        check.require(
            "violation-date",
            date("violation-date").is_some(),
            "Cần chọn ngày vi phạm.",
        );
        if self.range {
            check.require(
                "violation-end",
                date("violation-end").is_some(),
                "Cần chọn ngày kết thúc.",
            );
        }
        if self.has_minutes {
            check.require(
                "minutes-date",
                date("minutes-date").is_some(),
                "Cần chọn ngày lập biên bản.",
            );
        }
        if self.has_decision(cx) {
            check.require(
                "decision-date",
                date("decision-date").is_some(),
                "Cần chọn ngày ban hành quyết định.",
            );
        }

        let fallback = chrono::NaiveDate::MIN;
        let mut measures = Vec::new();
        let outcome = if self.has_decision(cx) {
            let kind = SanctionKind::ALL[self.fields.index("sanction", cx).unwrap_or(2)];
            if let Some(index) = self.fields.index("extra", cx).filter(|index| *index > 0) {
                let extra = SanctionKind::ALL[index - 1];
                measures.push(Measure {
                    group: MeasureGroup::Supplementary,
                    name: extra.label().into(),
                    reason: String::new(),
                    applied_on: None,
                    sanction_kind: Some(extra),
                    fine: if extra == SanctionKind::Fine {
                        fine("extra-fine")
                    } else {
                        None
                    },
                });
            }
            for (key, group) in [
                ("remedy", MeasureGroup::Remedy),
                ("prevention", MeasureGroup::Preventive),
            ] {
                let name = text(key);
                if !name.is_empty() {
                    measures.push(Measure {
                        group,
                        name,
                        reason: if group == MeasureGroup::Preventive {
                            text("prevention-reason")
                        } else {
                            String::new()
                        },
                        applied_on: if group == MeasureGroup::Preventive {
                            date("prevention-date")
                        } else {
                            None
                        },
                        sanction_kind: None,
                        fine: None,
                    });
                }
            }
            Outcome::Sanctioned(Decision {
                id: self.decision_id,
                number: text("decision-number"),
                date: date("decision-date").unwrap_or(fallback),
                issuer: text("decision-issuer"),
                signer: text("decision-signer"),
                signer_title: text("decision-title"),
                legal_document: text("legal-document"),
                provision: text("legal-provision"),
                main: Sanction {
                    kind,
                    fine: if kind == SanctionKind::Fine {
                        fine("fine")
                    } else {
                        None
                    },
                },
                measures,
                circumstances: text("circumstances"),
            })
        } else {
            Outcome::Other {
                basis: text("outcome-basis"),
                reference: text("outcome-reference"),
            }
        };
        let mut parties = self.additional_parties.clone();
        if let Some(subject) = subject {
            if !parties.iter().any(|party| party.id == subject.id) {
                parties.push(SubjectSnapshot::from(subject));
            }
        }
        let case = Case {
            id: self.id,
            code: self.code.clone(),
            name: text("case-name"),
            trashed: false,
            parties,
            period: Period {
                start: date("violation-date").unwrap_or(fallback),
                end: self.range.then(|| date("violation-end")).flatten(),
            },
            location: text("violation-location"),
            unit: text("unit"),
            detection_source: text("detection-source"),
            sector: text("sector"),
            behavior: if self.has_decision(cx) {
                text("behavior")
            } else {
                String::new()
            },
            minutes: self.has_minutes.then(|| Minutes {
                id: self.minutes_id,
                number: text("minutes-number"),
                maker: text("minutes-maker"),
                date: date("minutes-date").unwrap_or(fallback),
                location: text("minutes-location"),
                violation_location: text("minutes-violation-location"),
            }),
            outcome,
            notes: text("notes"),
            attachments: self.attachments.clone(),
        };
        let required = check.finish(());
        let business = validate_case(&case, ledger);
        match (required, business) {
            (Ok(()), Ok(())) => Ok(case),
            (a, b) => {
                let mut errors = a.err().unwrap_or_default();
                for error in b.err().unwrap_or_default() {
                    if !errors.iter().any(|existing| existing.field == error.field) {
                        errors.push(error);
                    }
                }
                Err(errors)
            }
        }
    }
}

impl Shell {
    pub(super) fn render_record(&self, columns: usize, cx: &Context<Self>) -> AnyElement {
        let draft = self
            .record
            .as_ref()
            .expect("record draft created before navigation");
        let stepper = Stepper::new("record-stepper")
            .selected_index(draft.step)
            .items(
                STEPS
                    .into_iter()
                    .map(|step| StepperItem::new().disabled(true).child(step)),
            );
        let content = match draft.step {
            0 => self.record_select(draft, cx),
            1 => self.record_fields(draft, columns, cx),
            _ => self.record_review(draft, cx),
        };
        v_flex()
            .gap_4()
            .w_full()
            .child(stepper)
            .when(!draft.errors.is_empty(), |view| {
                view.child(self.validation_summary(&draft.fields, &draft.errors, cx))
            })
            .child(content)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .child(
                        Button::new("record-cancel")
                            .label("Hủy")
                            .disabled(draft.busy)
                            .on_click(cx.listener(|shell, _, window, cx| shell.back(window, cx))),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .when(draft.step > 0, |footer| {
                                footer.child(
                                    Button::new("record-previous")
                                        .label("Quay lại")
                                        .icon(IconName::ArrowLeft)
                                        .disabled(draft.busy)
                                        .on_click(cx.listener(|shell, _, window, cx| {
                                            if let Some(draft) = &mut shell.record {
                                                draft.step = draft.step.saturating_sub(1);
                                                draft.errors.clear();
                                            }
                                            shell.scroll_to_top(window, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("record-next")
                                    .primary()
                                    .loading(draft.busy)
                                    .icon(if draft.step == 2 {
                                        IconName::Check
                                    } else {
                                        IconName::ArrowRight
                                    })
                                    .label(
                                        if draft.step == 2
                                            && matches!(
                                                self.navigation.child(),
                                                Some(Child::EditCase(_))
                                            )
                                        {
                                            "Lưu thay đổi"
                                        } else if draft.step == 2 {
                                            "Ghi sổ vụ việc"
                                        } else {
                                            "Tiếp tục"
                                        },
                                    )
                                    .on_click(cx.listener(|shell, _, window, cx| {
                                        shell.advance_record(window, cx)
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn record_select(&self, draft: &RecordDraft, cx: &Context<Self>) -> AnyElement {
        if self.ledger.subjects.is_empty() {
            return section(
                "Chọn đối tượng vi phạm",
                v_flex()
                    .gap_2()
                    .child(placeholder(
                        "Chưa có đối tượng",
                        "Tạo hồ sơ cá nhân hoặc tổ chức để ghi sổ vụ việc.",
                    ))
                    .child(
                        Button::new("record-new-subject")
                            .self_start()
                            .label("Thêm đối tượng…")
                            .track_focus(&self.add_subject_focus)
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.add_subject_focus.focus(window, cx);
                                shell.open(Child::AddSubject, window, cx);
                            })),
                    ),
            )
            .into_any_element();
        }
        let picker = Select::new(&draft.subject_picker)
            .id("record-subject")
            .w_full()
            .placeholder("Chọn đối tượng…")
            .accessibility_label("Đối tượng vi phạm");
        section(
            "Chọn đối tượng vi phạm",
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(picker))
                .child(
                    Button::new("record-new-subject")
                        .icon(IconName::Plus)
                        .label("Thêm đối tượng…")
                        .track_focus(&self.add_subject_focus)
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.add_subject_focus.focus(window, cx);
                            shell.open(Child::AddSubject, window, cx);
                        })),
                ),
        )
        .into_any_element()
    }

    fn record_fields(&self, draft: &RecordDraft, columns: usize, cx: &Context<Self>) -> AnyElement {
        let fields = &draft.fields;
        let minutes = v_flex()
            .gap_3()
            .child(
                Checkbox::new("has-minutes")
                    .label("Có biên bản")
                    .checked(draft.has_minutes)
                    .on_change(cx.listener(|shell, value: &bool, _, cx| {
                        if let Some(draft) = &mut shell.record {
                            draft.has_minutes = *value;
                        }
                        cx.notify();
                    })),
            )
            .when(draft.has_minutes, |view| {
                view.child(fields.grid(
                    [
                        "minutes-number",
                        "minutes-maker",
                        "minutes-date",
                        "minutes-location",
                        "minutes-violation-location",
                    ],
                    columns,
                    &draft.errors,
                ))
            });
        let dates = Form::vertical()
            .columns(columns)
            .child(fields.field(
                "violation-date",
                if draft.range {
                    Some("Từ ngày")
                } else {
                    None
                },
                columns,
                &draft.errors,
            ))
            .when(draft.range, |form| {
                form.child(fields.field("violation-end", None, columns, &draft.errors))
            });
        let common = v_flex()
            .gap_3()
            .child(fields.grid(["case-name", "outcome", "sector"], columns, &draft.errors))
            .child(
                Checkbox::new("violation-range")
                    .label("Nhập khoảng thời gian")
                    .checked(draft.range)
                    .on_change(cx.listener(|shell, value: &bool, _, cx| {
                        if let Some(draft) = &mut shell.record {
                            draft.range = *value;
                        }
                        cx.notify();
                    })),
            )
            .child(dates)
            .child(fields.grid(
                ["violation-location", "unit", "detection-source"],
                columns,
                &draft.errors,
            ));
        let decision = if draft.has_decision(cx) {
            let mut keys = vec![
                "decision-number",
                "decision-date",
                "decision-issuer",
                "decision-signer",
                "decision-title",
                "behavior",
                "legal-document",
                "legal-provision",
                "sanction",
            ];
            if fields.index("sanction", cx) == Some(2) {
                keys.push("fine");
            }
            keys.push("extra");
            if fields.index("extra", cx) == Some(3) {
                keys.push("extra-fine");
            }
            keys.extend([
                "remedy",
                "prevention",
                "prevention-reason",
                "prevention-date",
                "circumstances",
                "notes",
            ]);
            fields.grid(keys, columns, &draft.errors)
        } else {
            fields.grid(
                ["outcome-reference", "outcome-basis", "notes"],
                columns,
                &draft.errors,
            )
        };
        v_flex()
            .gap_4()
            .child(section("Biên bản vi phạm hành chính", minutes))
            .child(section(
                "Quyết định xử phạt",
                v_flex().gap_4().child(common).child(decision),
            ))
            .into_any_element()
    }

    fn record_review(&self, draft: &RecordDraft, cx: &Context<Self>) -> AnyElement {
        let case = draft
            .review
            .as_ref()
            .expect("checked record for confirmation");
        let receipt = v_flex()
            .gap_3()
            .child(details([
                ("Mã vụ việc", case.code.clone()),
                ("Tên vụ việc", case.name.clone()),
                (
                    "Mã đối tượng",
                    case.parties
                        .iter()
                        .map(|party| party.subject_code.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                ("Đối tượng", case.party_names()),
                ("Thời gian vi phạm", case.period.display()),
                ("Địa điểm vi phạm", case.location.clone()),
                ("Lĩnh vực", case.sector.clone()),
                ("Cơ quan lưu hồ sơ", case.unit.clone()),
                ("Kết quả xử lý", case.outcome.label().into()),
                (
                    "Biên bản",
                    case.minutes
                        .as_ref()
                        .map_or("Không có biên bản".into(), |minutes| {
                            minutes.number.clone()
                        }),
                ),
            ]))
            .when_some(case.decision(), |panel, decision| {
                panel.child(details([
                    ("Số quyết định", decision.number.clone()),
                    ("Ngày ban hành", format_date(decision.date)),
                    ("Cơ quan ban hành", decision.issuer.clone()),
                    (
                        "Người ký",
                        format!("{} · {}", decision.signer, decision.signer_title),
                    ),
                    ("Hành vi", case.behavior.clone()),
                    (
                        "Căn cứ",
                        format!("{} · {}", decision.legal_document, decision.provision),
                    ),
                    ("Hình thức chính", decision.main.kind.label().into()),
                    (
                        "Tiền phạt",
                        if case.fine() == 0 {
                            "—".into()
                        } else {
                            format!("{} ₫", money(case.fine()))
                        },
                    ),
                    (
                        "Biện pháp",
                        decision
                            .measures
                            .iter()
                            .map(|measure| measure.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                ]))
            })
            .when_some(
                if let Outcome::Other { basis, reference } = &case.outcome {
                    Some((basis, reference))
                } else {
                    None
                },
                |panel, (basis, reference)| {
                    panel.child(details([
                        ("Văn bản liên quan", reference.clone()),
                        ("Căn cứ", basis.clone()),
                    ]))
                },
            )
            .child(caption(
                if self.demo {
                    "Hồ sơ minh họa chỉ lưu trong phiên này."
                } else {
                    "Hồ sơ sẽ được lưu vào sổ của đơn vị khi xác nhận."
                },
                cx,
            ));
        section("Xác nhận thông tin", receipt).into_any_element()
    }

    fn advance_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.record else {
            return;
        };
        if draft.busy {
            return;
        }
        match draft.step {
            0 if draft.subject_picker.read(cx).selected_value().is_none() => {
                draft.errors = vec![FieldError {
                    field: "subject",
                    message: "Cần chọn đối tượng vi phạm.",
                }];
                self.scroll_to_top(window, cx);
            }
            0 => {
                draft.errors.clear();
                draft.step = 1;
                self.scroll_to_top(window, cx);
            }
            1 => match draft.collect(&self.ledger, cx) {
                Ok(case) => {
                    draft.errors.clear();
                    draft.review = Some(case);
                    draft.step = 2;
                    self.scroll_to_top(window, cx);
                }
                Err(errors) => {
                    draft.errors = errors;
                    self.scroll_to_top(window, cx);
                }
            },
            _ => {
                let case = draft.review.clone().expect("valid case");
                if let Some(store) = self.local_store.clone() {
                    let ledger = self.ledger.clone();
                    draft.busy = true;
                    self.run_job(
                        move || store.save_case(case, &ledger),
                        |shell, result, window, cx| {
                            if let Some(draft) = &mut shell.record {
                                draft.busy = false;
                            }
                            match result {
                                Ok(case) => shell.record_saved(case, window, cx),
                                Err(error) => shell.show_error(error.to_string(), window, cx),
                            }
                        },
                        window,
                        cx,
                    );
                } else if self
                    .ledger
                    .cases
                    .iter()
                    .filter(|existing| existing.id != case.id)
                    .any(|existing| {
                        existing.decision().zip(case.decision()).is_some_and(
                            |(existing, candidate)| {
                                lookup_key(&existing.number) == lookup_key(&candidate.number)
                                    && lookup_key(&existing.issuer) == lookup_key(&candidate.issuer)
                            },
                        )
                    })
                {
                    self.show_error(
                        "Số quyết định đã có trong sổ tại cùng cơ quan ban hành.",
                        window,
                        cx,
                    );
                } else {
                    self.record_saved(case, window, cx);
                }
            }
        }
    }

    fn record_saved(&mut self, case: Case, window: &mut Window, cx: &mut Context<Self>) {
        let id = case.id;
        self.ledger.cases.retain(|saved| saved.id != id);
        self.ledger.cases.insert(0, case);
        self.selected_case = Some(id);
        self.refresh_lookups(cx);
        if matches!(
            self.navigation.child(),
            Some(Child::Record | Child::EditCase(_))
        ) {
            let edited = matches!(self.navigation.child(), Some(Child::EditCase(_)));
            self.back(window, cx);
            self.open(Child::Case(id, CaseTab::Overview), window, cx);
            window.push_notification(
                Notification::success(if edited {
                    "Đã cập nhật vụ việc."
                } else {
                    "Đã ghi sổ vụ việc."
                }),
                cx,
            );
        } else {
            window.push_notification(Notification::success("Đã ghi sổ vụ việc."), cx);
        }
    }

    pub(super) fn scroll_to_top(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        self.content_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn validation_summary(
        &self,
        fields: &Fields,
        errors: &[FieldError],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let buttons = errors.iter().map(|error| {
            let key = error.field;
            Button::new(format!("error-{key}"))
                .outline()
                .self_start()
                .label(format!("{} · {}", fields.label(key), error.message))
                .on_click(cx.listener(move |shell, _, window, cx| {
                    if key == "subject" {
                        if let Some(draft) = &shell.record {
                            if shell.ledger.subjects.is_empty() {
                                shell.add_subject_focus.focus(window, cx);
                            } else {
                                draft
                                    .subject_picker
                                    .read(cx)
                                    .focus_handle(cx)
                                    .focus(window, cx);
                            }
                        }
                        return;
                    }
                    let fields = match shell.navigation.child() {
                        Some(Child::Record) => shell.record.as_ref().map(|draft| &draft.fields),
                        Some(Child::AddSubject) => {
                            shell.subject_draft.as_ref().map(|draft| &draft.fields)
                        }
                        _ => None,
                    };
                    if let Some(fields) = fields {
                        fields.focus(key, window, cx);
                    }
                }))
        });
        v_flex()
            .id("form-errors")
            .test_support()
            .gap_1()
            .child(Alert::error(
                "validation",
                format!("Kiểm tra {} trường", errors.len()),
            ))
            .children(buttons)
    }
}
