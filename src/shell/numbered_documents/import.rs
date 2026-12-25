use super::*;
use crate::document_import::{
    ApprovedImport, ApprovedParty, Candidate, DetectedDocument, Key, ReadError, ReadJob,
    ReviewFile, Values, apply_case_fields, case_field_available, identity, profile_identities,
    subject_profile, supported_kind,
};
use gpui_kit::component::{
    input::{Textarea, TextareaState},
    scroll::ScrollableElement,
};
use gpui_kit::{App, ElementId, Render};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Unselected,
    New,
    Existing(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Scope {
    kind: Option<NumberedDocumentKind>,
    target: Target,
}

impl NumberingDraft {
    fn import_scope(&self, cx: &App) -> Scope {
        let target = if self.quick_case {
            Target::New
        } else if let Some(id) = self.case.read(cx).selected_value() {
            Target::Existing(*id)
        } else {
            Target::Unselected
        };
        let selected = self.fields.value("numbering-kind", cx);
        Scope {
            kind: NumberedDocumentKind::ALL
                .into_iter()
                .find(|kind| kind.label() == selected),
            target,
        }
    }

    pub(super) fn approved_import(&self, cx: &App) -> Option<&ApprovedImport> {
        self.attachment_import
            .applied
            .as_ref()
            .filter(|applied| applied.scope == self.import_scope(cx))
            .map(|applied| &applied.data)
    }
}

#[derive(Default)]
pub(super) struct AttachmentImport {
    revision: u64,
    job: Option<ReadJob>,
    result: Option<ReviewFile>,
    status: Option<String>,
    applied: Option<Applied>,
    review: Option<(Scope, Entity<Review>)>,
}

struct Applied {
    scope: Scope,
    data: ApprovedImport,
}

impl AttachmentImport {
    pub(super) fn reset(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel();
        }
        self.revision = self.revision.wrapping_add(1);
        self.result = None;
        self.status = None;
        self.applied = None;
        self.review = None;
    }

    pub(super) fn is_reading(&self) -> bool {
        self.job.is_some()
    }

    pub(super) fn mark_for_review(&mut self) {
        self.applied = None;
        self.review = None;
        self.status = Some("Hãy duyệt lại thông tin từ tệp.".into());
    }

    pub(super) fn source_changed(&mut self) {
        self.reset();
        self.status = Some(ReadError::Invalid.to_string());
    }
}

impl Drop for AttachmentImport {
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel();
        }
    }
}

impl Shell {
    pub(super) fn numbered_import_status(
        &self,
        draft: &NumberingDraft,
        cx: &Context<Self>,
    ) -> AnyElement {
        let state = &draft.attachment_import;
        if draft.editing.is_some() || draft.file.is_none() {
            return div().into_any_element();
        }
        if state.is_reading() {
            return h_flex()
                .gap_2()
                .child(caption("Đang đọc tệp…", cx))
                .child(
                    Button::new("skip-numbered-file-reading")
                        .small()
                        .outline()
                        .label("Bỏ qua đọc tệp")
                        .on_click(cx.listener(|shell, _, window, cx| {
                            if let Some(draft) = &mut shell.numbering {
                                draft.attachment_import.reset();
                                draft.attachment_import.status =
                                    Some(ReadError::Cancelled.to_string());
                                draft.file_focus.focus(window, cx);
                            }
                            cx.notify();
                        })),
                )
                .into_any_element();
        }
        let scope = draft.import_scope(cx);
        if scope.kind.is_some_and(|kind| !supported_kind(kind)) {
            return div().into_any_element();
        }
        let available = state.result.as_ref().is_some_and(|result| {
            result.documents(scope.kind).iter().any(|document| {
                scope.kind.is_none_or(|kind| document.kind == kind) && document.has_fields()
            })
        });
        let retry = state.result.is_none() && draft.file.as_deref().is_some_and(ReadJob::supported);
        v_flex()
            .gap_2()
            .when_some(state.status.clone(), |view, status| {
                view.child(caption(status, cx))
            })
            .when(available || retry, |view| {
                view.child(
                    Button::new("review-numbered-file")
                        .outline()
                        .small()
                        .self_start()
                        .label(if available {
                            "Duyệt thông tin từ tệp…"
                        } else {
                            "Đọc lại tệp"
                        })
                        .disabled(draft.busy)
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            if available {
                                shell.open_numbered_import(window, cx);
                            } else {
                                shell.start_numbered_import(window, cx);
                            }
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn start_numbered_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self
            .numbering
            .as_mut()
            .filter(|draft| draft.editing.is_none() && !draft.busy)
        else {
            return;
        };
        let Some(path) = draft.file.clone() else {
            return;
        };
        draft.attachment_import.reset();
        if draft
            .import_scope(cx)
            .kind
            .is_some_and(|kind| !supported_kind(kind))
        {
            cx.notify();
            return;
        }
        if !ReadJob::supported(&path) {
            draft.attachment_import.status = Some(ReadError::Unsupported.to_string());
            cx.notify();
            return;
        }
        let id = draft.id;
        let revision = draft.attachment_import.revision;
        let job = ReadJob::new();
        draft.attachment_import.job = Some(job.clone());
        self.run_job(
            move || job.read(&path),
            move |shell, result, window, cx| {
                let Some(draft) = shell
                    .numbering
                    .as_mut()
                    .filter(|draft| draft.id == id && draft.attachment_import.revision == revision)
                else {
                    return;
                };
                draft.attachment_import.job = None;
                match result {
                    Ok(result) => {
                        draft.attachment_import.result = Some(result);
                        shell.open_numbered_import(window, cx);
                    }
                    Err(error) => draft.attachment_import.status = Some(error.to_string()),
                }
            },
            window,
            cx,
        );
        cx.notify();
    }

    pub(super) fn numbering_import_scope_changed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self
            .numbering
            .as_mut()
            .filter(|draft| draft.editing.is_none() && !draft.busy)
        else {
            return;
        };
        let scope = draft.import_scope(cx);
        let state = &mut draft.attachment_import;
        if state
            .applied
            .as_ref()
            .is_some_and(|applied| applied.scope != scope)
        {
            state.mark_for_review();
        }
        if state.applied.is_some() {
            return;
        }
        if scope.kind.is_some_and(|kind| !supported_kind(kind)) {
            if state.is_reading() {
                state.reset();
            }
        } else if state.result.is_some() {
            self.open_numbered_import(window, cx);
        } else if !state.is_reading() && state.status.is_none() && draft.file.is_some() {
            self.start_numbered_import(window, cx);
        }
        cx.notify();
    }

    fn open_numbered_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.navigation.child() != Some(Child::NumberDocument) {
            return;
        }
        let Some(draft) = self.numbering.as_mut() else {
            return;
        };
        let scope = draft.import_scope(cx);
        if scope.kind.is_some_and(|kind| !supported_kind(kind)) {
            return;
        }
        let state = &mut draft.attachment_import;
        let Some(result) = state.result.as_ref() else {
            return;
        };
        let found = result.documents(scope.kind);
        let require_choice = found.len() > 1;
        let documents = found
            .iter()
            .filter(|document| scope.kind.is_none_or(|kind| kind == document.kind))
            .cloned()
            .collect::<Vec<_>>();
        if !documents.iter().any(DetectedDocument::has_fields) {
            state.status = Some(
                if scope.kind.is_none() {
                    "Chưa phát hiện trường nhập. Có thể chọn loại văn bản để kiểm tra lại."
                } else {
                    "Không phát hiện trường phù hợp với loại văn bản đã chọn."
                }
                .into(),
            );
            cx.notify();
            return;
        }
        if window.has_active_dialog(cx) {
            state.status = Some("Đã phát hiện thông tin trong tệp.".into());
            cx.notify();
            return;
        }
        let source = result.source.clone();
        let case = match scope.target {
            Target::Existing(id) => self.ledger.case(id),
            _ => None,
        };
        let draft_id = draft.id;
        let revision = state.revision;
        let ledger = self.ledger.clone();
        let review = match &state.review {
            Some((saved_scope, review)) if *saved_scope == scope => review.clone(),
            _ => {
                let review = cx.new(|cx| {
                    Review::new(documents, require_choice, scope, case, ledger, window, cx)
                });
                state.review = Some((scope, review.clone()));
                review
            }
        };
        let owner = cx.weak_entity();
        draft.file_focus.focus(window, cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let review = review.clone();
            let submit_review = review.clone();
            let owner = owner.clone();
            let source = source.clone();
            dialog
                .w(rems(37.).to_pixels(window.rem_size()))
                .overlay_closable(false)
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child("Phát hiện thông tin trong tệp"))
                        .child(
                            DialogDescription::new()
                                .child("Đối chiếu nguồn và chọn các trường muốn nhập."),
                        ),
                )
                .child(review)
                .child(
                    DialogFooter::new()
                        .child(
                            Button::new("dismiss-numbered-import")
                                .outline()
                                .label("Bỏ qua")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("approve-numbered-import")
                                .primary()
                                .label("Nhập vào bản nháp")
                                .disabled(scope.target == Target::Unselected)
                                .on_click(move |_, window, cx| {
                                    let data = submit_review.read(cx).approved(source.clone(), cx);
                                    match data {
                                        Ok(data) => {
                                            let _ = owner.update(cx, |shell, cx| {
                                                shell.approve_numbered_import(
                                                    draft_id, revision, scope, data, window, cx,
                                                )
                                            });
                                        }
                                        Err(message) => submit_review.update(cx, |review, cx| {
                                            review.error = Some(message);
                                            cx.notify();
                                        }),
                                    }
                                }),
                        ),
                )
        });
    }

    fn approve_numbered_import(
        &mut self,
        id: Id,
        revision: u64,
        scope: Scope,
        data: ApprovedImport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.numbering.as_mut().filter(|draft| {
            draft.id == id
                && draft.attachment_import.revision == revision
                && draft.import_scope(cx) == scope
        }) else {
            window.close_dialog(cx);
            return;
        };
        let scope = if scope.kind.is_none() {
            draft
                .fields
                .select("numbering-kind")
                .update(cx, |select, cx| {
                    select.set_selected_value(&SharedString::from(data.kind.label()), window, cx);
                });
            draft.errors.retain(|error| error.field != "numbering-kind");
            Scope {
                kind: Some(data.kind),
                ..scope
            }
        } else {
            scope
        };
        if let Some((saved_scope, review)) = &mut draft.attachment_import.review
            && review
                .read(cx)
                .docs
                .iter()
                .all(|document| document.kind == data.kind)
        {
            *saved_scope = scope;
            review.update(cx, |review, cx| {
                review.scope = scope;
                cx.notify();
            });
        }
        let fields = data.case_fields.len();
        let parties = data.parties.len();
        draft.attachment_import.applied = Some(Applied { scope, data });
        draft.attachment_import.status = Some(format!(
            "Đã đưa {parties} đối tượng và {fields} trường vụ việc vào bản nháp."
        ));
        window.close_dialog(cx);
        cx.notify();
    }
}

enum ReviewInput {
    Text(Entity<InputState>),
    Paragraph(Entity<TextareaState>),
}

struct ReviewField {
    candidate: Candidate,
    input: ReviewInput,
    checked: bool,
    occupied: bool,
}

impl ReviewField {
    fn new(candidate: Candidate, occupied: bool, window: &mut Window, cx: &mut App) -> Self {
        let input = if candidate.key == Key::Behavior {
            ReviewInput::Paragraph(cx.new(|cx| {
                TextareaState::new(window, cx)
                    .default_value(candidate.value.clone())
                    .rows(3)
            }))
        } else if candidate.key == Key::Fine {
            ReviewInput::Text(
                cx.new(|cx| crate::shell::forms::money_input(&candidate.value, window, cx)),
            )
        } else {
            ReviewInput::Text(
                cx.new(|cx| InputState::new(window, cx).default_value(candidate.value.clone())),
            )
        };
        let checked = !candidate.uncertain && !occupied;
        Self {
            candidate,
            input,
            checked,
            occupied,
        }
    }

    fn value(&self, cx: &App) -> SharedString {
        match &self.input {
            ReviewInput::Text(input) => input.read(cx).value(),
            ReviewInput::Paragraph(input) => input.read(cx).value(),
        }
    }
}

struct ReviewDocument {
    kind: NumberedDocumentKind,
    parties: Vec<Vec<ReviewField>>,
    case_fields: Vec<ReviewField>,
}

struct Review {
    scope: Scope,
    docs: Vec<ReviewDocument>,
    choice: Entity<SelectState<Vec<SharedString>>>,
    require_choice: bool,
    selected_matches: HashMap<(usize, usize), Id>,
    case: Option<crate::domain::Case>,
    ledger: crate::domain::Ledger,
    error: Option<&'static str>,
    _subscriptions: Vec<Subscription>,
}

impl Review {
    fn new(
        detected: Vec<DetectedDocument>,
        require_choice: bool,
        scope: Scope,
        case: Option<&crate::domain::Case>,
        ledger: crate::domain::Ledger,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let choices = detected
            .iter()
            .map(|document| {
                SharedString::from(format!("{} · {}", document.kind.label(), document.location))
            })
            .collect::<Vec<_>>();
        let selected = (!require_choice).then(|| IndexPath::new(0));
        let choice = cx.new(|cx| SelectState::new(choices, selected, window, cx));
        let mut subscriptions = vec![cx.subscribe(
            &choice,
            |this: &mut Self, _, _: &SelectEvent<Vec<SharedString>>, cx| {
                this.error = None;
                cx.notify();
            },
        )];
        let docs = detected
            .into_iter()
            .map(|document| {
                let parties = document
                    .parties
                    .into_iter()
                    .map(|mut fields| {
                        complete_party_fields(&mut fields);
                        let mut fields = fields
                            .into_iter()
                            .map(|candidate| ReviewField::new(candidate, false, window, cx))
                            .collect::<Vec<_>>();
                        let values = selected_values(&fields, cx);
                        if subject_profile(&values).is_err()
                            && identity(&values).is_none_or(|identity| {
                                !ledger
                                    .subjects
                                    .iter()
                                    .any(|subject| identity.matches(subject))
                            })
                        {
                            for field in &mut fields {
                                field.checked = false;
                            }
                        }
                        fields
                    })
                    .collect::<Vec<_>>();
                let case_fields = document
                    .case_fields
                    .into_iter()
                    .map(|candidate| {
                        let occupied =
                            case.is_some_and(|case| !case_field_available(case, candidate.key));
                        ReviewField::new(candidate, occupied, window, cx)
                    })
                    .collect::<Vec<_>>();
                for field in parties.iter().flatten().chain(&case_fields) {
                    fn changed(this: &mut Review, cx: &mut Context<Review>) {
                        this.error = None;
                        cx.notify();
                    }
                    subscriptions.push(match &field.input {
                        ReviewInput::Text(input) => {
                            cx.observe(input, |this: &mut Self, _, cx| changed(this, cx))
                        }
                        ReviewInput::Paragraph(input) => {
                            cx.observe(input, |this: &mut Self, _, cx| changed(this, cx))
                        }
                    });
                }
                ReviewDocument {
                    kind: document.kind,
                    parties,
                    case_fields,
                }
            })
            .collect();
        Self {
            scope,
            docs,
            choice,
            require_choice,
            selected_matches: HashMap::new(),
            case: case.cloned(),
            ledger,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    fn index(&self, cx: &App) -> Option<usize> {
        self.choice
            .read(cx)
            .selected_index(cx)
            .map(|index| index.row)
    }

    fn approved(&self, source: Arc<[u8]>, cx: &App) -> Result<ApprovedImport, &'static str> {
        let doc_index = self.index(cx).ok_or("Chọn văn bản muốn dùng để nhập.")?;
        let doc = &self.docs[doc_index];
        let case_fields = selected_values(&doc.case_fields, cx);
        if case_fields.iter().any(|(key, value)| !key.valid(value)) {
            return Err("Kiểm tra các giá trị vụ việc đã chọn.");
        }
        if let Some(mut case) = self.case.clone() {
            apply_case_fields(&mut case, &case_fields, doc.kind)?;
        }
        let mut parties = Vec::new();
        for (index, fields) in doc.parties.iter().enumerate() {
            let values = selected_values(fields, cx);
            if values.is_empty() {
                continue;
            }
            let profile = subject_profile(&values);
            let identities = profile
                .as_ref()
                .map(profile_identities)
                .unwrap_or_else(|_| identity(&values).into_iter().collect());
            let matches = self
                .ledger
                .subjects
                .iter()
                .filter_map(|subject| {
                    identities
                        .iter()
                        .find(|id| id.matches(subject))
                        .map(|id| (subject.id, id))
                })
                .collect::<Vec<_>>();
            let chosen = match matches.as_slice() {
                [] => None,
                [one] => Some(*one),
                many => {
                    let selected = self.selected_matches.get(&(doc_index, index));
                    Some(
                        *many
                            .iter()
                            .find(|(id, _)| Some(id) == selected)
                            .ok_or("Chọn hồ sơ đối tượng khi có nhiều định danh trùng.")?,
                    )
                }
            };
            parties.push(match chosen {
                Some((id, identity)) => ApprovedParty::Existing(id, identity.clone()),
                None => ApprovedParty::New(profile?),
            });
        }
        if parties.is_empty() && case_fields.is_empty() {
            return Err("Chọn ít nhất một trường muốn nhập.");
        }
        Ok(ApprovedImport {
            source,
            kind: doc.kind,
            parties,
            case_fields,
        })
    }

    fn field(
        &self,
        document: usize,
        group: Option<usize>,
        index: usize,
        field: &ReviewField,
        cx: &Context<Self>,
    ) -> Field {
        let key = field.candidate.key;
        let id = ElementId::Name(format!("import-{document}-{group:?}-{index}").into());
        Field::new().child(
            v_flex()
                .id(ElementId::NamedChild(Arc::new(id.clone()), "row".into()))
                .gap_1()
                .child(
                    Checkbox::new(id.clone())
                        .checked(field.checked)
                        .disabled(field.occupied)
                        .label(key.label())
                        .on_click(cx.listener(move |review, checked: &bool, _, cx| {
                            let doc = &mut review.docs[document];
                            let fields =
                                group.map_or(&mut doc.case_fields, |group| &mut doc.parties[group]);
                            for (i, field) in fields
                                .iter_mut()
                                .enumerate()
                                .filter(|(_, field)| field.candidate.key == key)
                            {
                                field.checked = i == index && *checked;
                            }
                            review.error = None;
                            cx.notify();
                        })),
                )
                .child(match &field.input {
                    ReviewInput::Text(input) => Input::new(input)
                        .id(ElementId::NamedChild(Arc::new(id), "value".into()))
                        .aria_label(key.label())
                        .disabled(field.occupied)
                        .w_full()
                        .into_any_element(),
                    ReviewInput::Paragraph(input) => Textarea::new(input)
                        .aria_label(key.label())
                        .disabled(field.occupied)
                        .w_full()
                        .into_any_element(),
                })
                .child(caption(field.candidate.source.clone(), cx))
                .when(field.occupied, |view| {
                    view.child(caption("Trường này đã có trong vụ việc.", cx))
                })
                .when(field.candidate.uncertain && !field.occupied, |view| {
                    view.child(caption("Cần đối chiếu với tệp.", cx))
                }),
        )
    }

    fn select_party_fields(
        &self,
        document: usize,
        group: usize,
        fields: &[ReviewField],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        Button::new(("import-select-party-fields", group))
            .small()
            .outline()
            .label("Chọn các giá trị có thể nhập")
            .disabled(selectable_party_fields(fields, cx).next().is_none())
            .on_click(cx.listener(move |review, _, _, cx| {
                let fields = &mut review.docs[document].parties[group];
                let selected = selectable_party_fields(fields, cx).collect::<Vec<_>>();
                for index in selected {
                    fields[index].checked = true;
                }
                review.error = None;
                cx.notify();
            }))
    }

    fn party_matches(
        &self,
        doc: usize,
        group: usize,
        fields: &[ReviewField],
        cx: &Context<Self>,
    ) -> AnyElement {
        let values = selected_values(fields, cx);
        if values.is_empty() {
            return div().into_any_element();
        }
        let profile = subject_profile(&values);
        let identities = profile
            .as_ref()
            .map(profile_identities)
            .unwrap_or_else(|_| identity(&values).into_iter().collect());
        let matches = self
            .ledger
            .subjects
            .iter()
            .filter(|subject| identities.iter().any(|id| id.matches(subject)))
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [] => caption(
                profile
                    .as_ref()
                    .map_or_else(|error| *error, |_| "Sẽ tạo hồ sơ đối tượng mới khi cấp số."),
                cx,
            )
            .into_any_element(),
            [subject] => caption(
                format!("Liên kết {} · {}", subject.code, subject.name()),
                cx,
            )
            .into_any_element(),
            many => v_flex()
                .gap_1()
                .child(caption(
                    "Có nhiều hồ sơ trùng định danh. Chọn hồ sơ để liên kết.",
                    cx,
                ))
                .children(many.iter().map(|subject| {
                    let id = subject.id;
                    Checkbox::new(SharedString::from(format!(
                        "import-match-{doc}-{group}-{id}"
                    )))
                    .label(format!("{} · {}", subject.code, subject.name()))
                    .checked(self.selected_matches.get(&(doc, group)) == Some(&id))
                    .on_click(cx.listener(
                        move |review, checked: &bool, _, cx| {
                            if *checked {
                                review.selected_matches.insert((doc, group), id);
                            } else {
                                review.selected_matches.remove(&(doc, group));
                            }
                            review.error = None;
                            cx.notify();
                        },
                    ))
                }))
                .into_any_element(),
        }
    }
}

impl Render for Review {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let index = self.index(cx);
        let height = window.viewport_size().height;
        v_flex()
            .gap_2()
            .when(self.scope.target == Target::Unselected, |view| {
                view.child(Alert::warning(
                    "numbered-import-target",
                    "Chọn hoặc tạo vụ việc trong biểu mẫu trước khi nhập.",
                ))
            })
            .when(self.require_choice, |view| {
                view.child(
                    Form::vertical().w_full().child(
                        Field::new().label("Văn bản").child(
                            Select::new(&self.choice)
                                .id("numbered-import-document")
                                .accessibility_label("Chọn văn bản trong tệp")
                                .placeholder("Chọn văn bản và khoảng trang…")
                                .w_full(),
                        ),
                    ),
                )
            })
            .when_some(index, |view, document| {
                let doc = &self.docs[document];
                view.child(
                    div()
                        .id("numbered-import-fields")
                        .max_h(height * 0.48)
                        .child(
                            v_flex()
                                .gap_3()
                                .pr_2()
                                .when(self.scope.kind.is_none(), |view| {
                                    view.child(caption(
                                        format!("Loại văn bản sẽ chọn: {}", doc.kind.label()),
                                        cx,
                                    ))
                                })
                                .when(!doc.parties.is_empty(), |view| {
                                    view.child(caption("Đối tượng", cx)).children(
                                        doc.parties.iter().enumerate().map(|(group, fields)| {
                                            v_flex()
                                                .id(("import-party", group))
                                                .gap_2()
                                                .child(
                                                    h_flex()
                                                        .gap_2()
                                                        .flex_wrap()
                                                        .child(self.select_party_fields(
                                                            document, group, fields, cx,
                                                        ))
                                                        .child(self.party_matches(
                                                            document, group, fields, cx,
                                                        )),
                                                )
                                                .child(Form::vertical().children(
                                                    fields.iter().enumerate().map(
                                                        |(index, field)| {
                                                            self.field(
                                                                document,
                                                                Some(group),
                                                                index,
                                                                field,
                                                                cx,
                                                            )
                                                        },
                                                    ),
                                                ))
                                        }),
                                    )
                                })
                                .when(!doc.case_fields.is_empty(), |view| {
                                    view.child(caption("Vụ việc", cx)).child(
                                        Form::vertical().children(
                                            doc.case_fields.iter().enumerate().map(
                                                |(index, field)| {
                                                    self.field(document, None, index, field, cx)
                                                },
                                            ),
                                        ),
                                    )
                                })
                                .when(
                                    doc.parties.is_empty() && doc.case_fields.is_empty(),
                                    |view| {
                                        view.child(caption(
                                            "Không phát hiện trường phù hợp trong văn bản này.",
                                            cx,
                                        ))
                                    },
                                ),
                        )
                        .overflow_y_scrollbar(),
                )
            })
            .when_some(self.error, |view, message| {
                view.child(Alert::error("numbered-import-error", message))
            })
    }
}

fn selectable_party_fields<'a>(
    fields: &'a [ReviewField],
    cx: &App,
) -> impl Iterator<Item = usize> + 'a {
    let mut unique = BTreeMap::new();
    for (index, field) in fields.iter().enumerate() {
        let key = field.candidate.key;
        if !field.occupied && key.valid(&field.value(cx)) {
            unique
                .entry(key)
                .and_modify(|value| *value = None)
                .or_insert(Some(index));
        }
    }
    unique.into_values().flatten().filter(|&index| {
        let key = fields[index].candidate.key;
        !fields
            .iter()
            .any(|field| field.candidate.key == key && field.checked)
    })
}

fn complete_party_fields(fields: &mut Vec<Candidate>) {
    let has_organization = fields.iter().any(|field| {
        matches!(
            field.key,
            Key::OrganizationName
                | Key::EnterpriseNumber
                | Key::RegistrationNumber
                | Key::Headquarters
                | Key::Representative
                | Key::RepresentativeTitle
        )
    });
    let required: &[Key] = if !has_organization {
        &[Key::PersonName, Key::BirthDate, Key::Identity]
    } else if fields
        .iter()
        .any(|field| field.key == Key::RegistrationNumber)
    {
        &[Key::OrganizationName]
    } else {
        &[Key::OrganizationName, Key::EnterpriseNumber]
    };
    for &key in required {
        if !fields.iter().any(|field| field.key == key) {
            fields.push(Candidate {
                key,
                value: String::new(),
                source: "Chưa tìm thấy giá trị trong tệp.".into(),
                uncertain: true,
            });
        }
    }
    fields.sort_by_key(|field| field.key);
}

fn selected_values(fields: &[ReviewField], cx: &App) -> Values {
    fields
        .iter()
        .filter(|field| field.checked && !field.occupied)
        .map(|field| (field.candidate.key, field.value(cx).trim().to_owned()))
        .collect()
}
