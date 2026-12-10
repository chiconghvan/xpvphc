use chrono::{DateTime, Datelike, FixedOffset, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use uuid::Uuid;

pub type Id = Uuid;

pub const SECTORS: &[&str] = &[
    "An ninh, trật tự",
    "Giao thông",
    "Môi trường",
    "Thương mại",
    "Xây dựng",
    "Khác",
];

pub const REMEDIES: &[&str] = &[
    "Khôi phục tình trạng ban đầu",
    "Phá dỡ công trình xây dựng vi phạm",
    "Khắc phục ô nhiễm môi trường, lây lan dịch bệnh",
    "Đưa ra khỏi lãnh thổ hoặc tái xuất",
    "Tiêu hủy hàng hóa, vật phẩm",
    "Cải chính thông tin",
    "Loại bỏ yếu tố vi phạm",
    "Thu hồi sản phẩm, hàng hóa",
    "Nộp lại số lợi bất hợp pháp",
    "Khắc phục hậu quả khác",
];

pub const PREVENTIONS: &[&str] = &[
    "Tạm giữ người",
    "Áp giải người vi phạm",
    "Tạm giữ tang vật, phương tiện, giấy phép, chứng chỉ",
    "Khám người",
    "Khám phương tiện vận tải, đồ vật",
    "Khám nơi cất giấu tang vật, phương tiện",
    "Quản lý người nước ngoài trong thời gian làm thủ tục xuất cảnh",
    "Giao cho gia đình hoặc tổ chức quản lý",
    "Truy tìm đối tượng",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SubjectKind {
    #[default]
    Individual,
    Organization,
}

impl SubjectKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Individual => "Cá nhân",
            Self::Organization => "Tổ chức",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub birth_date: Option<NaiveDate>,
    pub gender: String,
    pub permanent_address: String,
    pub residential_address: String,
    pub identity_number: String,
    pub identity_issued_on: Option<NaiveDate>,
    pub identity_issuer: String,
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Organization {
    pub name: String,
    pub enterprise_number: String,
    pub identifier: String,
    pub headquarters: String,
    pub registration_no: String,
    pub registration_issued_on: Option<NaiveDate>,
    pub registration_issuer: String,
    pub representative: Person,
    pub representative_title: String,
    pub delegate: Option<Person>,
    pub authorization_no: String,
    pub authorization_scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubjectProfile {
    Individual(Person),
    Organization(Box<Organization>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub id: Id,
    #[serde(default)]
    pub code: String,
    pub profile: SubjectProfile,
}

impl Subject {
    pub fn name(&self) -> &str {
        match &self.profile {
            SubjectProfile::Individual(person) => &person.name,
            SubjectProfile::Organization(org) => &org.name,
        }
    }

    pub fn kind(&self) -> SubjectKind {
        match self.profile {
            SubjectProfile::Individual(_) => SubjectKind::Individual,
            SubjectProfile::Organization(_) => SubjectKind::Organization,
        }
    }

    pub fn address(&self) -> &str {
        match &self.profile {
            SubjectProfile::Individual(person) => &person.permanent_address,
            SubjectProfile::Organization(org) => &org.headquarters,
        }
    }

    pub fn displayed_id(&self) -> String {
        match &self.profile {
            SubjectProfile::Individual(person) => person.identity_number.clone(),
            SubjectProfile::Organization(org) => {
                if org.enterprise_number.is_empty() {
                    org.identifier.clone()
                } else {
                    org.enterprise_number.clone()
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectSnapshot {
    pub id: Id,
    #[serde(default)]
    pub subject_code: String,
    pub name: String,
    pub kind: SubjectKind,
    pub birth_date: Option<NaiveDate>,
}

impl From<&Subject> for SubjectSnapshot {
    fn from(subject: &Subject) -> Self {
        Self {
            id: subject.id,
            subject_code: subject.code.clone(),
            name: subject.name().into(),
            kind: subject.kind(),
            birth_date: match &subject.profile {
                SubjectProfile::Individual(person) => person.birth_date,
                SubjectProfile::Organization(_) => None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub start: NaiveDate,
    pub end: Option<NaiveDate>,
}

impl Period {
    pub fn display(&self) -> String {
        match self.end {
            Some(end) => format!("{} – {}", format_date(self.start), format_date(end)),
            None => format_date(self.start),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
pub enum SanctionKind {
    Warning,
    Suspension,
    #[default]
    Fine,
    Confiscation,
    Expulsion,
    LicenseSuspension,
}

impl SanctionKind {
    pub const ALL: [Self; 6] = [
        Self::Warning,
        Self::Suspension,
        Self::Fine,
        Self::Confiscation,
        Self::Expulsion,
        Self::LicenseSuspension,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Warning => "Cảnh cáo",
            Self::Suspension => "Đình chỉ hoạt động có thời hạn",
            Self::Fine => "Phạt tiền",
            Self::Confiscation => "Tịch thu tang vật, phương tiện VPHC",
            Self::Expulsion => "Trục xuất",
            Self::LicenseSuspension => {
                "Tước quyền sử dụng giấy phép, chứng chỉ hành nghề có thời hạn"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sanction {
    pub kind: SanctionKind,
    pub fine: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeasureGroup {
    Supplementary,
    Remedy,
    Preventive,
}

impl MeasureGroup {
    pub const ALL: [Self; 3] = [Self::Supplementary, Self::Remedy, Self::Preventive];

    pub fn label(self) -> &'static str {
        match self {
            Self::Supplementary => "Bổ sung",
            Self::Remedy => "Khắc phục hậu quả",
            Self::Preventive => "Ngăn chặn",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measure {
    pub group: MeasureGroup,
    pub name: String,
    pub reason: String,
    pub applied_on: Option<NaiveDate>,
    pub sanction_kind: Option<SanctionKind>,
    pub fine: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Minutes {
    pub id: Id,
    pub number: String,
    pub maker: String,
    pub date: NaiveDate,
    pub location: String,
    pub violation_location: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub id: Id,
    pub number: String,
    pub date: NaiveDate,
    pub issuer: String,
    pub signer: String,
    pub signer_title: String,
    pub legal_document: String,
    pub provision: String,
    pub main: Sanction,
    pub measures: Vec<Measure>,
    pub circumstances: String,
}

impl Decision {
    pub fn fine(&self) -> i64 {
        self.main.fine.unwrap_or(0)
            + self
                .measures
                .iter()
                .filter_map(|measure| measure.fine)
                .sum::<i64>()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Sanctioned(Decision),
    Other { basis: String, reference: String },
}

impl Outcome {
    pub fn label(&self) -> &str {
        match self {
            Self::Sanctioned(_) => "Đã ra QĐ xử phạt",
            Self::Other { .. } => "Không ra QĐ xử phạt",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: Id,
    pub name: String,
    pub document_type: String,
    pub folio: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub id: Id,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub trashed: bool,
    pub parties: Vec<SubjectSnapshot>,
    pub period: Period,
    pub location: String,
    pub unit: String,
    pub sector: String,
    pub behavior: String,
    pub minutes: Option<Minutes>,
    pub outcome: Outcome,
    pub notes: String,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentBook {
    pub id: Id,
    pub code: String,
    pub name: String,
}

pub const DEFAULT_DOCUMENT_BOOK_ID: Id = Id::from_u128(1);

const fn default_document_book_id() -> Id {
    DEFAULT_DOCUMENT_BOOK_ID
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumberedDocumentKind {
    Minutes,
    Decision,
    ViolationMinutes,
    SanctionDecision,
    Other,
}

impl NumberedDocumentKind {
    pub const ALL: [Self; 5] = [
        Self::Minutes,
        Self::Decision,
        Self::ViolationMinutes,
        Self::SanctionDecision,
        Self::Other,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Minutes => "Biên bản",
            Self::Decision => "Quyết định",
            Self::ViolationMinutes => "BB VPHC",
            Self::SanctionDecision => "QĐ XPHC",
            Self::Other => "Khác",
        }
    }

    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Minutes => "minutes",
            Self::Decision => "decision",
            Self::ViolationMinutes => "violation_minutes",
            Self::SanctionDecision => "sanction_decision",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberedDocument {
    pub id: Id,
    #[serde(default = "default_document_book_id")]
    pub book_id: Id,
    pub case_id: Id,
    pub number: u64,
    pub suffix: Option<char>,
    pub issue_date: NaiveDate,
    #[serde(default)]
    pub kind: Option<NumberedDocumentKind>,
    #[serde(default)]
    pub numbered_at: Option<DateTime<FixedOffset>>,
    #[serde(default)]
    pub attachment_id: Option<Id>,
    pub summary: String,
    pub notes: String,
    pub file_name: String,
    pub relative_path: String,
}

impl NumberedDocument {
    pub fn display_number(&self) -> String {
        match self.suffix {
            Some(suffix) => format!("{}/{suffix}", self.number),
            None => self.number.to_string(),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        self.kind
            .map_or("Chưa phân loại", NumberedDocumentKind::label)
    }

    pub fn numbering_date_label(&self) -> String {
        self.numbered_at.map_or_else(
            || "Chưa ghi nhận".into(),
            |date| date.format("%d/%m/%Y").to_string(),
        )
    }
}

impl Case {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "Chưa đặt tên"
        } else {
            &self.name
        }
    }

    pub fn decision(&self) -> Option<&Decision> {
        match &self.outcome {
            Outcome::Sanctioned(decision) => Some(decision),
            Outcome::Other { .. } => None,
        }
    }

    pub fn party_names(&self) -> String {
        self.parties
            .iter()
            .map(|party| party.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn fine(&self) -> i64 {
        self.decision().map_or(0, Decision::fine)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Ledger {
    pub subjects: Vec<Subject>,
    pub cases: Vec<Case>,
}

impl Ledger {
    pub fn subject(&self, id: Id) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.id == id)
    }

    pub fn case(&self, id: Id) -> Option<&Case> {
        self.cases.iter().find(|case| case.id == id)
    }

    pub fn subject_by_code(&self, code: &str) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.code == code)
    }

    pub fn case_by_code(&self, code: &str) -> Option<&Case> {
        self.cases.iter().find(|case| case.code == code)
    }

    pub fn has_subject_identity_number(&self, identity_number: &str, except: Option<Id>) -> bool {
        let identity_number = identity_number.trim();
        !identity_number.is_empty()
            && self.subjects.iter().any(|subject| {
                Some(subject.id) != except
                    && matches!(
                        &subject.profile,
                        SubjectProfile::Individual(person)
                            if person.identity_number == identity_number
                    )
            })
    }

    pub fn next_subject_code(&self) -> String {
        next_code(
            "DT",
            self.subjects.iter().map(|subject| subject.code.as_str()),
        )
    }

    pub fn next_case_code(&self) -> String {
        next_code("VV", self.cases.iter().map(|case| case.code.as_str()))
    }

    pub fn subject_cases(&self, id: Id) -> impl Iterator<Item = &Case> {
        self.cases.iter().filter(move |case| {
            self.subject(id).is_some_and(|subject| {
                case.parties
                    .iter()
                    .any(|party| party.subject_code == subject.code)
            })
        })
    }
}

fn next_code<'a>(prefix: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let codes = existing.collect::<HashSet<_>>();
    let highest = codes
        .iter()
        .filter_map(|code| {
            code.strip_prefix(&format!("{prefix}-"))?
                .parse::<u64>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    let mut next = highest + 1;
    loop {
        let candidate = format!("{prefix}-{next:06}");
        if !codes.contains(candidate.as_str()) {
            return candidate;
        }
        next += 1;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: &'static str,
    pub message: &'static str,
}

#[derive(Default)]
pub struct Validation {
    errors: Vec<FieldError>,
}

impl Validation {
    pub fn require(&mut self, field: &'static str, condition: bool, message: &'static str) {
        if !condition {
            self.errors.push(FieldError { field, message });
        }
    }

    pub fn text(&mut self, field: &'static str, value: &str) {
        self.require(field, !value.trim().is_empty(), "Cần nhập thông tin.");
    }

    pub fn finish<T>(self, value: T) -> Result<T, Vec<FieldError>> {
        if self.errors.is_empty() {
            Ok(value)
        } else {
            Err(self.errors)
        }
    }
}

pub fn validate_subject(subject: &Subject) -> Result<(), Vec<FieldError>> {
    let mut check = Validation::default();
    check.text("subject-code", &subject.code);
    match &subject.profile {
        SubjectProfile::Individual(person) => validate_person(&mut check, person, false, true),
        SubjectProfile::Organization(org) => {
            check.text("organization-name", &org.name);
            validate_person(&mut check, &org.representative, true, true);
            if let Some(delegate) = &org.delegate {
                validate_person(&mut check, delegate, false, false);
            }
        }
    }
    check.finish(())
}

fn validate_person(check: &mut Validation, person: &Person, representative: bool, required: bool) {
    let keys = match (representative, required) {
        (true, _) => [
            "rep-name",
            "rep-birth",
            "rep-gender",
            "rep-permanent",
            "rep-residential",
            "rep-id",
        ],
        (false, true) => [
            "person-name",
            "person-birth",
            "person-gender",
            "person-permanent",
            "person-residential",
            "person-id",
        ],
        _ => [
            "delegate-name",
            "delegate-birth",
            "delegate-gender",
            "delegate-permanent",
            "delegate-residential",
            "delegate-id",
        ],
    };
    check.text(keys[0], &person.name);
    if required {
        check.require(keys[1], person.birth_date.is_some(), "Cần chọn ngày sinh.");
        check.text(keys[2], &person.gender);
        check.text(keys[3], &person.permanent_address);
    }
    if representative {
        check.text(keys[4], &person.residential_address);
    }
    if required || !person.identity_number.is_empty() {
        check.require(
            keys[5],
            person.identity_number.len() == 12
                && person
                    .identity_number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit()),
            "Số CCCD phải có đúng 12 chữ số.",
        );
    }
}

pub fn validate_case(case: &Case, ledger: &Ledger) -> Result<(), Vec<FieldError>> {
    let mut check = Validation::default();
    check.text("case-code", &case.code);
    check.text("case-name", &case.name);
    let mut party_ids = HashSet::new();
    check.require(
        "subject",
        !case.parties.is_empty()
            && case.parties.iter().all(|party| {
                party_ids.insert(party.id)
                    && ledger
                        .subject_by_code(&party.subject_code)
                        .is_some_and(|subject| subject.id == party.id)
            }),
        "Chọn đối tượng có hồ sơ trong sổ.",
    );
    check.require(
        "violation-end",
        case.period.end.is_none_or(|end| end >= case.period.start),
        "Ngày kết thúc phải bằng hoặc sau ngày bắt đầu.",
    );
    check.text("violation-location", &case.location);
    check.text("unit", &case.unit);
    if let Some(minutes) = &case.minutes {
        check.text("minutes-number", &minutes.number);
        check.text("minutes-maker", &minutes.maker);
        check.text("minutes-location", &minutes.location);
        check.text("minutes-violation-location", &minutes.violation_location);
    }
    match &case.outcome {
        Outcome::Sanctioned(decision) => {
            check.text("decision-number", &decision.number);
            check.text("decision-issuer", &decision.issuer);
            check.text("decision-signer", &decision.signer);
            check.text("decision-title", &decision.signer_title);
            check.text("behavior", &case.behavior);
            check.text("legal-document", &decision.legal_document);
            check.text("legal-provision", &decision.provision);
            check.require(
                "fine",
                valid_fine(decision.main.kind, decision.main.fine),
                "Nhập mức phạt dương bằng đồng.",
            );
            for measure in &decision.measures {
                check.text("measures", &measure.name);
                if measure.group == MeasureGroup::Preventive {
                    check.text("prevention-reason", &measure.reason);
                }
                if let Some(kind) = measure.sanction_kind {
                    check.require(
                        "extra-fine",
                        valid_fine(kind, measure.fine),
                        "Nhập mức phạt bổ sung dương bằng đồng.",
                    );
                }
            }
        }
        Outcome::Other { basis, .. } => check.text("outcome-basis", basis),
    }
    check.finish(())
}

fn valid_fine(kind: SanctionKind, fine: Option<i64>) -> bool {
    match kind {
        SanctionKind::Fine => fine.is_some_and(|amount| (1..=999_999_999_999).contains(&amount)),
        _ => fine.is_none(),
    }
}

pub fn format_date(date: NaiveDate) -> String {
    date.format("%d/%m/%Y").to_string()
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    let date = NaiveDate::parse_from_str(value.trim(), "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d"))
        .ok()?;
    (date.year() >= 1800 && date.year() <= 2200).then_some(date)
}

pub fn accent_fold(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

pub fn lookup_key(value: &str) -> String {
    accent_fold(value)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn money(value: i64) -> String {
    let digits = value.to_string();
    let first = digits.len() % 3;
    let mut result = digits[..first].to_owned();
    for chunk in digits.as_bytes()[first..].chunks(3) {
        if !result.is_empty() {
            result.push('.');
        }
        result.push_str(std::str::from_utf8(chunk).expect("ASCII digits"));
    }
    result
}
