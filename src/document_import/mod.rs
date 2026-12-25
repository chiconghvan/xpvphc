mod extract;
mod reader;

pub(crate) use reader::{ReadError, ReadJob, ReviewFile};

use crate::domain::{
    Case, CaseOutcomeKind, Decision, Id, Minutes, NumberedDocument, NumberedDocumentKind,
    Organization, Outcome, Person, Sanction, SanctionKind, Subject, SubjectProfile, lookup_key,
    parse_date, validate_subject,
};
use chrono::NaiveDate;
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Key {
    PersonName,
    BirthDate,
    Gender,
    Identity,
    IdentityIssuedOn,
    IdentityIssuer,
    PersonAddress,
    PermanentAddress,
    OrganizationName,
    EnterpriseNumber,
    RegistrationNumber,
    Headquarters,
    Representative,
    RepresentativeTitle,
    Behavior,
    ViolationStart,
    ViolationEnd,
    ViolationLocation,
    MinutesLocation,
    Maker,
    Signer,
    SignerTitle,
    LegalDocument,
    Provision,
    Sanction,
    Fine,
}

impl Key {
    pub(crate) fn label(self) -> &'static str {
        use Key::*;
        match self {
            PersonName => "Họ và tên",
            BirthDate => "Ngày sinh",
            Gender => "Giới tính",
            Identity => "Số CCCD",
            IdentityIssuedOn => "Ngày cấp CCCD",
            IdentityIssuer => "Nơi cấp CCCD",
            PersonAddress => "Nơi ở hiện tại",
            PermanentAddress => "Địa chỉ thường trú",
            OrganizationName => "Tên tổ chức",
            EnterpriseNumber => "Mã số doanh nghiệp",
            RegistrationNumber => "Số đăng ký",
            Headquarters => "Địa chỉ trụ sở",
            Representative => "Người đại diện",
            RepresentativeTitle => "Chức danh người đại diện",
            Behavior => "Hành vi vi phạm",
            ViolationStart => "Ngày bắt đầu vi phạm",
            ViolationEnd => "Ngày kết thúc vi phạm",
            ViolationLocation => "Địa điểm vi phạm",
            MinutesLocation => "Địa điểm lập biên bản",
            Maker => "Người lập biên bản",
            Signer => "Người ký",
            SignerTitle => "Chức vụ người ký",
            LegalDocument => "Văn bản làm căn cứ",
            Provision => "Điểm, khoản, điều",
            Sanction => "Hình thức xử phạt chính",
            Fine => "Mức phạt tiền (đồng)",
        }
    }

    pub(crate) fn valid(self, value: &str) -> bool {
        use Key::*;
        let value = value.trim();
        match self {
            BirthDate | IdentityIssuedOn | ViolationStart | ViolationEnd => date(value).is_some(),
            Gender => matches!(lookup_key(value).as_str(), "nam" | "nu" | "khac"),
            Identity => value.len() == 12 && value.bytes().all(|b| b.is_ascii_digit()),
            EnterpriseNumber => {
                identifier(value).len() >= 10
                    && identifier(value).bytes().all(|b| b.is_ascii_digit())
            }
            Sanction => sanction_kind(value).is_some(),
            Fine => fine(value).is_some(),
            _ => !value.is_empty(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) key: Key,
    pub(crate) value: String,
    pub(crate) source: String,
    pub(crate) uncertain: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct DetectedDocument {
    pub(crate) kind: NumberedDocumentKind,
    pub(crate) location: String,
    pub(crate) parties: Vec<Vec<Candidate>>,
    pub(crate) case_fields: Vec<Candidate>,
}

impl DetectedDocument {
    pub(crate) fn has_fields(&self) -> bool {
        self.parties.iter().any(|fields| !fields.is_empty()) || !self.case_fields.is_empty()
    }
}

pub(crate) fn supported_kind(kind: NumberedDocumentKind) -> bool {
    matches!(
        kind,
        NumberedDocumentKind::ViolationMinutes | NumberedDocumentKind::SanctionDecision
    )
}

pub(crate) type Values = BTreeMap<Key, String>;

#[derive(Clone)]
pub(crate) enum ApprovedParty {
    Existing(Id, PartyIdentity),
    New(SubjectProfile),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PartyIdentity {
    Individual(String),
    Enterprise(String),
    Registration(String),
}

pub(crate) fn identity(fields: &Values) -> Option<PartyIdentity> {
    use Key::*;
    [Identity, EnterpriseNumber, RegistrationNumber]
        .into_iter()
        .find_map(|key| {
            let value = fields.get(&key)?.trim();
            if !key.valid(value) {
                return None;
            }
            match key {
                Identity => Some(PartyIdentity::Individual(value.to_owned())),
                EnterpriseNumber => Some(PartyIdentity::Enterprise(identifier(value))),
                RegistrationNumber if !identifier(value).is_empty() => {
                    Some(PartyIdentity::Registration(identifier(value)))
                }
                _ => None,
            }
        })
}

impl PartyIdentity {
    pub(crate) fn matches(&self, subject: &Subject) -> bool {
        match (self, &subject.profile) {
            (Self::Individual(expected), SubjectProfile::Individual(person)) => {
                expected == person.identity_number.trim()
            }
            (Self::Enterprise(expected), SubjectProfile::Organization(org)) => {
                expected == &identifier(&org.enterprise_number)
            }
            (Self::Registration(expected), SubjectProfile::Organization(org)) => {
                expected == &identifier(&org.registration_no)
            }
            _ => false,
        }
    }
}

fn identifier(value: &str) -> String {
    lookup_key(value)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub(crate) fn subject_profile(fields: &Values) -> Result<SubjectProfile, &'static str> {
    use Key::*;
    let text = |key| {
        fields
            .get(&key)
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    };
    if fields.iter().any(|(key, value)| !key.valid(value)) {
        return Err("Kiểm tra lại các trường đối tượng đã chọn.");
    }
    let profile = if fields.keys().any(|key| {
        matches!(
            key,
            OrganizationName
                | EnterpriseNumber
                | RegistrationNumber
                | Headquarters
                | Representative
                | RepresentativeTitle
        )
    }) {
        SubjectProfile::Organization(Box::new(Organization {
            name: text(OrganizationName),
            enterprise_number: text(EnterpriseNumber),
            registration_no: text(RegistrationNumber),
            headquarters: text(Headquarters),
            representative: Person {
                name: text(Representative),
                ..Person::default()
            },
            representative_title: text(RepresentativeTitle),
            ..Organization::default()
        }))
    } else {
        SubjectProfile::Individual(Person {
            name: text(PersonName),
            birth_date: date(&text(BirthDate)),
            residential_address: text(PersonAddress),
            permanent_address: text(PermanentAddress),
            identity_number: text(Identity),
            identity_issued_on: date(&text(IdentityIssuedOn)),
            identity_issuer: text(IdentityIssuer),
            gender: text(Gender),
            ..Person::default()
        })
    };
    let subject = Subject {
        id: Id::nil(),
        code: "DT".into(),
        profile,
    };
    validate_subject(&subject).map_err(|_| match subject.profile {
        SubjectProfile::Individual(_) => {
            "Cần họ tên, ngày sinh đầy đủ và CCCD 12 chữ số để tạo cá nhân."
        }
        SubjectProfile::Organization(_) => {
            "Cần tên tổ chức và ít nhất một mã định danh hoặc số đăng ký."
        }
    })?;
    Ok(subject.profile)
}

pub(crate) fn profile_identities(profile: &SubjectProfile) -> Vec<PartyIdentity> {
    match profile {
        SubjectProfile::Individual(person) => {
            vec![PartyIdentity::Individual(person.identity_number.clone())]
        }
        SubjectProfile::Organization(org) => [
            PartyIdentity::Enterprise(identifier(&org.enterprise_number)),
            PartyIdentity::Registration(identifier(&org.registration_no)),
        ]
        .into_iter()
        .filter(|id| match id {
            PartyIdentity::Enterprise(value) | PartyIdentity::Registration(value) => {
                !value.is_empty()
            }
            PartyIdentity::Individual(_) => false,
        })
        .collect(),
    }
}

#[derive(Clone)]
pub(crate) struct ApprovedImport {
    pub(crate) source: std::sync::Arc<[u8]>,
    pub(crate) kind: NumberedDocumentKind,
    pub(crate) parties: Vec<ApprovedParty>,
    pub(crate) case_fields: Values,
}

fn empty_pending_outcome(case: &Case) -> bool {
    matches!(&case.outcome, Outcome::Other {
        kind: CaseOutcomeKind::Pending, basis, reference
    } if basis.trim().is_empty() && reference.trim().is_empty())
}

pub(crate) fn case_field_available(case: &Case, key: Key) -> bool {
    use Key::*;
    let pending = empty_pending_outcome(case);
    let minutes = case.minutes.as_ref();
    let decision = case.decision();
    match key {
        Behavior => case.behavior.trim().is_empty(),
        ViolationStart => case.period.start.is_none(),
        ViolationEnd => case.period.end.is_none(),
        ViolationLocation => case.location.trim().is_empty(),
        MinutesLocation => minutes.is_none_or(|v| v.location.trim().is_empty()),
        Maker => minutes.is_none_or(|v| v.maker.trim().is_empty()),
        Signer => decision.map_or(pending, |v| v.signer.trim().is_empty()),
        SignerTitle => decision.map_or(pending, |v| v.signer_title.trim().is_empty()),
        LegalDocument => decision.map_or(pending, |v| v.legal_document.trim().is_empty()),
        Provision => decision.map_or(pending, |v| v.provision.trim().is_empty()),
        Sanction => decision.map_or(pending, |v| v.main.kind.is_none()),
        Fine => decision.map_or(pending, |v| {
            v.main.fine.is_none() && v.main.kind.is_none_or(|kind| kind == SanctionKind::Fine)
        }),
        _ => false,
    }
}

fn minutes(case: &mut Case) -> &mut Minutes {
    case.minutes.get_or_insert_with(|| Minutes {
        id: Id::new_v4(),
        number: String::new(),
        date: None,
        location: String::new(),
        maker: String::new(),
        violation_location: String::new(),
    })
}

fn decision(case: &mut Case) -> &mut Decision {
    if !matches!(case.outcome, Outcome::Sanctioned(_)) {
        case.outcome = Outcome::Sanctioned(Decision {
            id: Id::new_v4(),
            number: String::new(),
            date: None,
            issuer: String::new(),
            signer: String::new(),
            signer_title: String::new(),
            legal_document: String::new(),
            provision: String::new(),
            main: Sanction {
                kind: None,
                fine: None,
            },
            measures: Vec::new(),
            circumstances: String::new(),
        });
    }
    let Outcome::Sanctioned(decision) = &mut case.outcome else {
        unreachable!()
    };
    decision
}

/// The register owns the document number and date, even when OCR is skipped.
pub(crate) fn apply_issued_document(
    case: &mut Case,
    document: &NumberedDocument,
) -> Result<(), &'static str> {
    match document.kind {
        Some(NumberedDocumentKind::ViolationMinutes) => {
            let record = minutes(case);
            record.number = document.display_number();
            record.date = Some(document.issue_date);
        }
        Some(NumberedDocumentKind::SanctionDecision) => {
            if case.decision().is_none() && !empty_pending_outcome(case) {
                return Err(
                    "Vụ việc đã có kết quả xử lý khác. Hãy kiểm tra kết quả trước khi cấp số quyết định xử phạt.",
                );
            }
            let record = decision(case);
            record.number = document.display_number();
            record.date = Some(document.issue_date);
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn apply_case_fields(
    case: &mut Case,
    fields: &Values,
    kind: NumberedDocumentKind,
) -> Result<(), &'static str> {
    use Key::*;
    for (&key, value) in fields {
        let allowed = match key {
            MinutesLocation | Maker => kind == NumberedDocumentKind::ViolationMinutes,
            Signer | SignerTitle | LegalDocument | Provision | Sanction | Fine => {
                kind == NumberedDocumentKind::SanctionDecision
            }
            _ => true,
        };
        if !allowed || !key.valid(value) || !case_field_available(case, key) {
            return Err(
                "Một trường đã có giá trị hoặc dữ liệu nhập không hợp lệ. Hãy duyệt lại thông tin.",
            );
        }
        let value = value.trim();
        match key {
            Behavior => case.behavior = value.to_owned(),
            ViolationStart => case.period.start = date(value),
            ViolationEnd => case.period.end = date(value),
            ViolationLocation => case.location = value.to_owned(),
            MinutesLocation => minutes(case).location = value.to_owned(),
            Maker => minutes(case).maker = value.to_owned(),
            Signer => decision(case).signer = value.to_owned(),
            SignerTitle => decision(case).signer_title = value.to_owned(),
            LegalDocument => decision(case).legal_document = value.to_owned(),
            Provision => decision(case).provision = value.to_owned(),
            Sanction => decision(case).main.kind = sanction_kind(value),
            Fine => {
                let main = &mut decision(case).main;
                if main.kind != Some(SanctionKind::Fine) {
                    return Err("Chọn hình thức Phạt tiền cùng mức phạt đã duyệt.");
                }
                main.fine = fine(value);
            }
            _ => return Err("Trường dữ liệu không thuộc vụ việc."),
        }
    }
    if case
        .period
        .start
        .zip(case.period.end)
        .is_some_and(|(start, end)| end < start)
    {
        return Err("Ngày kết thúc phải bằng hoặc sau ngày bắt đầu.");
    }
    Ok(())
}

const DATE_PATTERN: &str =
    r"\b([0-9]{1,2})\s*(?:[/\.\-]|thang)\s*([0-9]{1,2})\s*(?:[/\.\-]|nam)\s*([0-9]{4})\b";

fn date(text: &str) -> Option<NaiveDate> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(DATE_PATTERN).unwrap());
    let text = lookup_key(text);
    if let Some(date) = parse_date(&text) {
        return Some(date);
    }
    let parts = DATE.captures(&text)?;
    parse_date(&format!("{}/{}/{}", &parts[1], &parts[2], &parts[3])).or_else(|| {
        parse_date(&format!(
            "{}-{:02}-{:02}",
            &parts[3],
            parts[2].parse::<u32>().ok()?,
            parts[1].parse::<u32>().ok()?
        ))
    })
}

fn sanction_kind(value: &str) -> Option<SanctionKind> {
    let value = lookup_key(value);
    SanctionKind::ALL
        .into_iter()
        .find(|kind| lookup_key(kind.label()) == value)
}

fn fine(value: &str) -> Option<i64> {
    static MONEY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:[0-9]+|[0-9]{1,3}(?:[., ][0-9]{3})+)(?: *(?:dong|vnd))?$").unwrap()
    });
    let value = lookup_key(value);
    if !MONEY.is_match(&value) {
        return None;
    }
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<i64>().ok().filter(|value| *value > 0)
}

#[cfg(test)]
mod tests;
