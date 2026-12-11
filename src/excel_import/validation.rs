use super::*;
use crate::domain::*;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

pub fn review(input: &WorkbookInput, ledger: &Ledger, sectors: &[String]) -> Review {
    let mut review = Review {
        rows: Vec::new(),
        unlinked_issues: Vec::new(),
    };
    let primary = &input.sheets[0].rows;
    if input.kind.is_case() {
        let mut references = HashMap::<&str, Vec<u32>>::new();
        for row in primary.iter().filter(|row| row.has("reference")) {
            references
                .entry(row.value("reference"))
                .or_default()
                .push(row.row);
        }
        let mut children = HashMap::<u32, RelatedRows>::new();
        for sheet in input.sheets.iter().skip(1) {
            for row in &sheet.rows {
                match references.get(row.value("reference")).map(Vec::as_slice) {
                    Some([parent]) => {
                        let related = children.entry(*parent).or_default();
                        if sheet.name == schema::PARTIES {
                            related.parties.push(row);
                        } else {
                            related.measures.push(row);
                        }
                    }
                    _ => {
                        review.unlinked_issues.extend(row.issues.iter().cloned());
                        review.unlinked_issues.push(row.issue(
                            "reference",
                            "Mã phải trỏ đến đúng một dòng trong sheet Vụ việc.",
                        ));
                    }
                }
            }
        }
        let lookup = SubjectLookup::new(ledger, input.kind);
        for row in primary {
            let mut result = case_row(
                row,
                children.remove(&row.row).unwrap_or_default(),
                &lookup,
                ledger,
                sectors,
            );
            if references
                .get(row.value("reference"))
                .is_some_and(|matches| matches.len() > 1)
            {
                result
                    .issues
                    .push(row.issue("reference", "Mã tham chiếu bị trùng trong sheet Vụ việc."));
            }
            review.rows.push(result);
        }
    } else {
        let mut identities: HashMap<&str, usize> = HashMap::new();
        if input.kind.is_individual() {
            for row in primary.iter().filter(|row| row.has("person-id")) {
                *identities.entry(row.value("person-id")).or_default() += 1;
            }
        }
        for row in primary {
            let mut result = subject_row(row, input.kind);
            if input.kind.is_individual()
                && row.has("person-id")
                && (identities
                    .get(row.value("person-id"))
                    .is_some_and(|count| *count > 1)
                    || ledger.has_subject_identity_number(row.value("person-id"), None))
            {
                add_issue(
                    &mut result.issues,
                    row.issue("person-id", "CCCD đã xuất hiện trong tệp hoặc trong sổ."),
                );
            }
            review.rows.push(result);
        }
    }
    review
}

impl ReviewRow {
    fn new(row: &InputRow, name: String) -> Self {
        Self {
            id: row.ids[0],
            row: row.row,
            name,
            identification: String::new(),
            date: String::new(),
            outcome: String::new(),
            issues: row.issues.clone(),
            record: None,
            details: vec![DetailGroup {
                id: row.ids[0],
                tab: DetailTab::Overview,
                title: format!("{} · Dòng {}", row.sheet, row.row),
                fields: row.details(),
            }],
        }
    }
}

fn add_issue(issues: &mut Vec<Issue>, issue: Issue) {
    if !issues
        .iter()
        .any(|old| old.sheet == issue.sheet && old.row == issue.row && old.column == issue.column)
    {
        issues.push(issue);
    }
}

fn check_business(row: &InputRow, issues: &mut Vec<Issue>, result: Result<(), Vec<FieldError>>) {
    if let Err(errors) = result {
        for error in errors {
            add_issue(issues, row.issue(error.field, error.message));
        }
    }
}

fn person(row: &InputRow, prefix: &str) -> Person {
    let key = |suffix: &str| format!("{prefix}-{suffix}");
    Person {
        name: row.text(&key("name")),
        birth_date: row.date(&key("birth")),
        gender: row.text(&key("gender")),
        permanent_address: row.text(&key("permanent")),
        residential_address: row.text(&key("residential")),
        identity_number: row.text(&key("id")),
        identity_issued_on: row.date(&key("id-date")),
        identity_issuer: row.text(&key("id-issuer")),
        phone: row.text(&key("phone")),
    }
}

fn subject_row(row: &InputRow, kind: ImportKind) -> ReviewRow {
    let profile = if kind == ImportKind::Individual {
        SubjectProfile::Individual(person(row, "person"))
    } else {
        let has_delegate = row.fields.iter().any(|field| {
            !field.value.is_empty()
                && (field.key.starts_with("delegate-") || field.key.starts_with("authorization-"))
        });
        SubjectProfile::Organization(Box::new(Organization {
            name: row.text("organization-name"),
            enterprise_number: row.text("enterprise-no"),
            identifier: row.text("organization-id"),
            headquarters: row.text("headquarters"),
            registration_no: row.text("registration-no"),
            registration_issued_on: row.date("registration-date"),
            registration_issuer: row.text("registration-issuer"),
            representative: person(row, "rep"),
            representative_title: row.text("rep-title"),
            delegate: has_delegate.then(|| person(row, "delegate")),
            authorization_no: row.text("authorization-no"),
            authorization_scope: row.text("authorization-scope"),
        }))
    };
    let subject = Subject {
        id: row.ids[0],
        code: "DT".into(),
        profile,
    };
    let mut result = ReviewRow::new(row, subject.name().to_owned());
    if kind == ImportKind::Organization {
        let groups = [
            ("rep-", "Người đại diện", row.ids[1]),
            ("delegate-", "Người được ủy quyền", row.ids[2]),
        ];
        result.details[0].fields = row.details_matching(|key| {
            !groups.iter().any(|(prefix, _, _)| key.starts_with(prefix))
                && !key.starts_with("authorization-")
        });
        for (prefix, title, id) in groups {
            let title_prefix = format!("{title} - ");
            let mut fields = row.details_matching(|key| {
                key.starts_with(prefix)
                    || (prefix == "delegate-" && key.starts_with("authorization-"))
            });
            for field in &mut fields {
                if let Some(label) = field.name.strip_prefix(&title_prefix) {
                    field.name = label.to_owned();
                }
            }
            result.details.push(DetailGroup {
                id,
                title: title.into(),
                tab: DetailTab::Overview,
                fields,
            });
        }
    }
    result.identification = subject.displayed_id();
    check_business(row, &mut result.issues, validate_subject(&subject));
    result.record = Some(ImportRecord::Subject(Box::new(subject)));
    result
}

const ORGANIZATION_KEYS: [&str; 3] = ["enterprise-no", "organization-id", "registration-no"];

fn normalized(value: &str) -> String {
    value.trim().nfc().collect()
}

struct SubjectLookup<'a> {
    individual: bool,
    columns: [HashMap<String, Vec<&'a Subject>>; 3],
}

impl<'a> SubjectLookup<'a> {
    fn new(ledger: &'a Ledger, kind: ImportKind) -> Self {
        let individual = kind.is_individual();
        let mut columns: [HashMap<String, Vec<&Subject>>; 3] =
            std::array::from_fn(|_| HashMap::new());
        for subject in &ledger.subjects {
            match (&subject.profile, individual) {
                (SubjectProfile::Individual(person), true) => {
                    let value = normalized(&person.identity_number);
                    if !value.is_empty() {
                        columns[0].entry(value).or_default().push(subject);
                    }
                }
                (SubjectProfile::Organization(org), false) => {
                    for (column, value) in columns.iter_mut().zip([
                        &org.enterprise_number,
                        &org.identifier,
                        &org.registration_no,
                    ]) {
                        let value = normalized(value);
                        if !value.is_empty() {
                            column.entry(value).or_default().push(subject);
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            individual,
            columns,
        }
    }

    fn subject(&self, row: &InputRow) -> Result<&Subject, Issue> {
        if self.individual {
            let key = "person-id";
            let value = row.value(key);
            if value.len() != 12 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(row.issue(key, "Số CCCD phải có đúng 12 chữ số."));
            }
            return match self.columns[0].get(value).map(Vec::as_slice) {
                Some([subject]) => Ok(subject),
                Some(_) => Err(row.issue(key, "Có nhiều hồ sơ cá nhân cùng số CCCD.")),
                None => Err(row.issue(key, "CCCD chưa có trong sổ đối tượng.")),
            };
        }
        let values = ORGANIZATION_KEYS.map(|key| normalized(row.value(key)));
        let Some(first) = values.iter().position(|value| !value.is_empty()) else {
            return Err(row.issue(
                ORGANIZATION_KEYS[0],
                "Nhập ít nhất một trong ba trường tra cứu tổ chức.",
            ));
        };
        let mut matches = self.columns[first]
            .get(&values[first])
            .into_iter()
            .flatten()
            .filter(|subject| {
                let SubjectProfile::Organization(org) = &subject.profile else {
                    return false;
                };
                [
                    &org.enterprise_number,
                    &org.identifier,
                    &org.registration_no,
                ]
                .into_iter()
                .zip(&values)
                .all(|(stored, input)| input.is_empty() || normalized(stored) == *input)
            });
        match (matches.next(), matches.next()) {
            (Some(subject), None) => Ok(subject),
            (Some(_), Some(_)) => Err(row.issue(
                ORGANIZATION_KEYS[first],
                "Có nhiều tổ chức khớp. Bổ sung trường tra cứu để xác định đúng hồ sơ.",
            )),
            _ => Err(row.issue(
                ORGANIZATION_KEYS[first],
                "Không có tổ chức khớp tất cả thông tin đã điền.",
            )),
        }
    }
}

#[derive(Default)]
struct RelatedRows<'a> {
    parties: Vec<&'a InputRow>,
    measures: Vec<&'a InputRow>,
}

fn case_row(
    row: &InputRow,
    related: RelatedRows<'_>,
    lookup: &SubjectLookup<'_>,
    ledger: &Ledger,
    sectors: &[String],
) -> ReviewRow {
    let mut result = ReviewRow::new(row, row.text("case-name"));
    let field_tab = |key: &str| {
        if key.starts_with("minutes-") {
            DetailTab::Minutes
        } else if key.starts_with("decision-")
            || key.starts_with("outcome")
            || [
                "behavior",
                "legal-document",
                "legal-provision",
                "sanction",
                "fine",
                "circumstances",
            ]
            .contains(&key)
        {
            DetailTab::Outcome
        } else {
            DetailTab::Overview
        }
    };
    result.details[0].fields = row.details_matching(|key| field_tab(key) == DetailTab::Overview);
    for tab in [DetailTab::Minutes, DetailTab::Outcome] {
        let fields = row.details_matching(|key| field_tab(key) == tab);
        if !fields.is_empty() {
            result.details.push(DetailGroup {
                id: row.ids[0],
                tab,
                title: tab.label().into(),
                fields,
            });
        }
    }
    let mut parties = Vec::new();
    let mut ids = HashSet::new();
    for source in std::iter::once(row).chain(related.parties) {
        if source.row != row.row || source.sheet != row.sheet {
            result.issues.extend(source.issues.iter().cloned());
        }
        let mut fields = if source.sheet == row.sheet {
            Vec::new()
        } else {
            source.details()
        };
        if source.sheet == row.sheet
            && !source.has("person-id")
            && !ORGANIZATION_KEYS.iter().any(|key| source.has(key))
        {
            continue;
        }
        match lookup.subject(source) {
            Ok(subject) if ids.insert(subject.id) => {
                parties.push(SubjectSnapshot::from(subject));
                fields.push(DetailField::read_only(
                    "Đối tượng đã đối chiếu",
                    format!("{} · {}", subject.code, subject.name()),
                ));
                fields.push(DetailField::read_only(
                    "Số định danh trong sổ",
                    subject.displayed_id(),
                ));
            }
            Ok(_) => add_issue(
                &mut result.issues,
                source.issue(
                    lookup_key_for_row(lookup, source),
                    "Đối tượng đã có trong vụ việc này.",
                ),
            ),
            Err(issue) => add_issue(&mut result.issues, issue),
        }
        if !fields.is_empty() {
            result.details.push(DetailGroup {
                id: source.ids[1],
                tab: DetailTab::Overview,
                title: format!("Đối tượng · {} · Dòng {}", source.sheet, source.row),
                fields,
            });
        }
    }
    result.identification = parties
        .iter()
        .map(|party| party.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    if row.has("sector") && !sectors.iter().any(|sector| sector == row.value("sector")) {
        add_issue(
            &mut result.issues,
            row.issue(
                "sector",
                "Chọn tên trong danh mục Lĩnh vực xử phạt của ứng dụng.",
            ),
        );
    }
    let minutes_keys = [
        "minutes-number",
        "minutes-maker",
        "minutes-date",
        "minutes-location",
        "minutes-violation-location",
    ];
    let minutes = minutes_keys
        .iter()
        .any(|key| row.has(key))
        .then(|| Minutes {
            id: row.ids[1],
            number: row.text("minutes-number"),
            maker: row.text("minutes-maker"),
            date: row.date("minutes-date"),
            location: row.text("minutes-location"),
            violation_location: row.text("minutes-violation-location"),
        });
    let kind = CaseOutcomeKind::ALL
        .into_iter()
        .find(|kind| kind.label() == row.value("outcome"))
        .unwrap_or_else(|| {
            if DECISION_KEYS.iter().any(|key| row.has(key)) || !related.measures.is_empty() {
                CaseOutcomeKind::Sanctioned
            } else {
                CaseOutcomeKind::Pending
            }
        });
    result.date = row
        .date("violation-date")
        .map_or_else(|| row.text("violation-date"), format_date);
    let mut measures = Vec::new();
    for source in related.measures {
        result.issues.extend(source.issues.iter().cloned());
        if kind == CaseOutcomeKind::Sanctioned {
            if let Some(measure) = measure(source, &mut result.issues) {
                measures.push(measure);
            }
        } else {
            add_issue(
                &mut result.issues,
                source.issue(
                    "reference",
                    "Chỉ nhập biện pháp cho vụ việc có quyết định xử phạt.",
                ),
            );
        }
        result.details.push(DetailGroup {
            id: source.ids[0],
            tab: DetailTab::Measures,
            title: format!("Biện pháp · Dòng {}", source.row),
            fields: source.details(),
        });
    }
    let outcome = outcome(row, kind, measures, &mut result.issues);
    result.outcome = if row.has("outcome") {
        row.text("outcome")
    } else {
        kind.label().into()
    };
    let case = Case {
        id: row.ids[0],
        code: "VV".into(),
        name: result.name.clone(),
        trashed: false,
        parties,
        period: Period {
            start: row.date("violation-date"),
            end: row.date("violation-end"),
        },
        location: row.text("violation-location"),
        unit: row.text("unit"),
        sector: row.text("sector"),
        behavior: row.text("behavior"),
        minutes,
        outcome,
        notes: row.text("notes"),
        attachments: Vec::new(),
    };
    if let Err(errors) = validate_case(&case, ledger) {
        for error in errors.into_iter().filter(|error| error.field != "subject") {
            add_issue(&mut result.issues, row.issue(error.field, error.message));
        }
    }
    result.record = Some(ImportRecord::Case(Box::new(case)));
    result
}

fn lookup_key_for_row(lookup: &SubjectLookup<'_>, row: &InputRow) -> &'static str {
    if lookup.individual {
        "person-id"
    } else {
        ORGANIZATION_KEYS
            .into_iter()
            .find(|key| row.has(key))
            .unwrap_or(ORGANIZATION_KEYS[0])
    }
}

fn sanction_kind(value: &str) -> Option<SanctionKind> {
    SanctionKind::ALL
        .into_iter()
        .find(|kind| kind.label() == value)
}

fn fine(
    row: &InputRow,
    issues: &mut Vec<Issue>,
    key: &'static str,
    kind: Option<SanctionKind>,
) -> Option<i64> {
    if kind == Some(SanctionKind::Fine) {
        row.value(key).parse().ok()
    } else {
        if row.has(key) {
            add_issue(
                issues,
                row.issue(key, "Chỉ nhập mức tiền cho hình thức Phạt tiền."),
            );
        }
        None
    }
}

const DECISION_KEYS: &[&str] = &[
    "decision-number",
    "decision-date",
    "decision-issuer",
    "decision-signer",
    "decision-title",
    "legal-document",
    "legal-provision",
    "sanction",
    "fine",
    "circumstances",
];

fn outcome(
    row: &InputRow,
    kind: CaseOutcomeKind,
    measures: Vec<Measure>,
    issues: &mut Vec<Issue>,
) -> Outcome {
    if kind == CaseOutcomeKind::Sanctioned {
        for key in ["outcome-basis", "outcome-reference"]
            .into_iter()
            .filter(|key| row.has(key))
        {
            add_issue(
                issues,
                row.issue(key, "Cột này dùng cho kết quả không ra quyết định xử phạt."),
            );
        }
        let sanction = sanction_kind(row.value("sanction"))
            .or_else(|| row.has("fine").then_some(SanctionKind::Fine));
        return Outcome::Sanctioned(Decision {
            id: row.ids[2],
            number: row.text("decision-number"),
            date: row.date("decision-date"),
            issuer: row.text("decision-issuer"),
            signer: row.text("decision-signer"),
            signer_title: row.text("decision-title"),
            legal_document: row.text("legal-document"),
            provision: row.text("legal-provision"),
            main: Sanction {
                kind: sanction,
                fine: fine(row, issues, "fine", sanction),
            },
            measures,
            circumstances: row.text("circumstances"),
        });
    }
    for &key in DECISION_KEYS.iter().filter(|key| row.has(key)) {
        add_issue(
            issues,
            row.issue(key, "Cột này dùng khi kết quả là Xử phạt."),
        );
    }
    Outcome::Other {
        kind,
        basis: row.text("outcome-basis"),
        reference: row.text("outcome-reference"),
    }
}

fn measure(row: &InputRow, issues: &mut Vec<Issue>) -> Option<Measure> {
    let group = MeasureGroup::ALL
        .into_iter()
        .find(|group| group.label() == row.value("group"))?;
    let (name, kind, amount) = if group == MeasureGroup::Supplementary {
        let kind = sanction_kind(row.value("extra"))
            .or_else(|| row.has("extra-fine").then_some(SanctionKind::Fine));
        let name = if row.has("measures") {
            row.text("measures")
        } else {
            kind.map_or("", SanctionKind::label).into()
        };
        (name, kind, fine(row, issues, "extra-fine", kind))
    } else {
        for key in ["extra", "extra-fine"]
            .into_iter()
            .filter(|key| row.has(key))
        {
            add_issue(issues, row.issue(key, "Cột này dùng cho nhóm Bổ sung."));
        }
        (row.text("measures"), None, None)
    };
    Some(Measure {
        group,
        name,
        reason: row.text("prevention-reason"),
        applied_on: row.date("prevention-date"),
        sanction_kind: kind,
        fine: amount,
    })
}
