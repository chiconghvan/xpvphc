use crate::domain::*;

pub const UNIT: &str = "Đơn vị nghiệp vụ 01";

pub fn ledger() -> Ledger {
    let subjects = [
        individual(148, "Trần An Bình", "Phường Minh An", "0184", "1989-08-14"),
        organization(137, "Công ty TNHH Sao Sáng", "Phường Tân Lâm", "0208"),
        individual(153, "Lê Hoài Nam", "Phường Minh An", "2630", "1994-12-01"),
        individual(156, "Phạm Thảo Vy", "Phường Đông Hải", "0041", "2009-06-15"),
        organization(162, "Công ty TNHH Bắc Nguyên", "Phường Đông Hải", "0467"),
        individual(
            98,
            "Nguyễn Gia Phúc",
            "Phường Tân Lâm",
            "3310",
            "1985-01-07",
        ),
    ];
    let examples = [
        Example {
            fixture_id: 184,
            subject: 0,
            behavior: "Gây mất trật tự tại nơi công cộng",
            sector: "An ninh, trật tự",
            day: "2026-11-20",
            end: "",
            number: "129/QĐ-XPVPHC",
            issued: "2026-11-24",
            fine: 2_500_000,
            minutes: true,
            measure: Some((
                MeasureGroup::Supplementary,
                SanctionKind::Confiscation.label(),
            )),
        },
        Example {
            fixture_id: 178,
            subject: 1,
            behavior: "Vi phạm quy định về vệ sinh môi trường",
            sector: "Môi trường",
            day: "2026-11-18",
            end: "2026-11-21",
            number: "125/QĐ-XPVPHC",
            issued: "2026-11-23",
            fine: 7_500_000,
            minutes: true,
            measure: Some((MeasureGroup::Remedy, REMEDIES[0])),
        },
        Example {
            fixture_id: 189,
            subject: 2,
            behavior: "Vi phạm quy định về trật tự đô thị",
            sector: "Xây dựng",
            day: "2026-11-25",
            end: "2026-11-25",
            number: "133/QĐ-XPVPHC",
            issued: "2026-11-27",
            fine: 1_800_000,
            minutes: true,
            measure: Some((MeasureGroup::Remedy, REMEDIES[1])),
        },
        Example {
            fixture_id: 191,
            subject: 3,
            behavior: "",
            sector: "An ninh, trật tự",
            day: "2026-11-22",
            end: "",
            number: "",
            issued: "",
            fine: 0,
            minutes: false,
            measure: None,
        },
        Example {
            fixture_id: 193,
            subject: 4,
            behavior: "Vi phạm quy định về quản lý chất thải",
            sector: "Môi trường",
            day: "2026-11-24",
            end: "",
            number: "130/QĐ-XPVPHC",
            issued: "2026-11-25",
            fine: 0,
            minutes: true,
            measure: Some((MeasureGroup::Preventive, PREVENTIONS[2])),
        },
        Example {
            fixture_id: 167,
            subject: 5,
            behavior: "Vi phạm quy định nơi công cộng",
            sector: "An ninh, trật tự",
            day: "2026-11-19",
            end: "",
            number: "118/QĐ-XPVPHC",
            issued: "2026-11-21",
            fine: 1_500_000,
            minutes: false,
            measure: None,
        },
        Example {
            fixture_id: 116,
            subject: 0,
            behavior: "Vi phạm trật tự đô thị",
            sector: "Xây dựng",
            day: "2026-10-12",
            end: "",
            number: "087/QĐ-XPVPHC",
            issued: "2026-10-15",
            fine: 1_000_000,
            minutes: true,
            measure: None,
        },
    ];
    let cases = examples
        .into_iter()
        .map(|example| {
            let subject = &subjects[example.subject];
            example.into_case(subject)
        })
        .collect();
    Ledger {
        subjects: subjects.into(),
        cases,
    }
}

fn individual(code: u128, name: &str, address: &str, tail: &str, birth: &str) -> Subject {
    Subject {
        id: Id::from_u128(code),
        code: format!("DT-{code:06}"),
        profile: SubjectProfile::Individual(Person {
            name: name.into(),
            birth_date: parse_date(birth),
            gender: if code == 156 { "Nữ" } else { "Nam" }.into(),
            permanent_address: address.into(),
            identity_number: format!("00123456{tail}"),
            ..Person::default()
        }),
    }
}

fn organization(code: u128, name: &str, address: &str, tail: &str) -> Subject {
    Subject {
        id: Id::from_u128(code),
        code: format!("DT-{code:06}"),
        profile: SubjectProfile::Organization(Box::new(Organization {
            name: name.into(),
            enterprise_number: format!("0100{tail}0000"),
            headquarters: address.into(),
            representative: Person {
                name: if code == 137 {
                    "Vũ Thanh Minh"
                } else {
                    "Đặng Mai Linh"
                }
                .into(),
                permanent_address: address.into(),
                residential_address: address.into(),
                ..Person::default()
            },
            representative_title: "Giám đốc".into(),
            ..Organization::default()
        })),
    }
}

struct Example {
    fixture_id: u128,
    subject: usize,
    behavior: &'static str,
    sector: &'static str,
    day: &'static str,
    end: &'static str,
    number: &'static str,
    issued: &'static str,
    fine: i64,
    minutes: bool,
    measure: Option<(MeasureGroup, &'static str)>,
}

impl Example {
    fn into_case(self, subject: &Subject) -> Case {
        let start = parse_date(self.day).expect("valid demo date");
        let end = parse_date(self.end);
        let minutes = self.minutes.then(|| Minutes {
            id: Id::from_u128(2000 + self.fixture_id),
            number: format!("BB-2026-{:04}", self.fixture_id),
            maker: "An Hòa".into(),
            date: Some(end.unwrap_or(start)),
            location: "Trụ sở đơn vị".into(),
            violation_location: subject.address().into(),
        });
        let outcome = match parse_date(self.issued) {
            Some(date) => Outcome::Sanctioned(Decision {
                id: Id::from_u128(3000 + self.fixture_id),
                number: self.number.into(),
                date: Some(date),
                issuer: UNIT.into(),
                signer: "Nguyễn Minh Sơn".into(),
                signer_title: "Người có thẩm quyền".into(),
                legal_document: "Văn bản lưu cùng quyết định mẫu".into(),
                provision: "Điều khoản ghi trên quyết định mẫu".into(),
                main: Sanction {
                    kind: Some(if self.fine > 0 {
                        SanctionKind::Fine
                    } else {
                        SanctionKind::Warning
                    }),
                    fine: (self.fine > 0).then_some(self.fine),
                },
                measures: self
                    .measure
                    .into_iter()
                    .map(|(group, name)| Measure {
                        group,
                        name: name.into(),
                        fine: None,
                        applied_on: (group == MeasureGroup::Preventive).then_some(start),
                        sanction_kind: (group == MeasureGroup::Supplementary)
                            .then_some(SanctionKind::Confiscation),
                        reason: if group == MeasureGroup::Preventive {
                            "Xác minh tình tiết theo hồ sơ lưu.".into()
                        } else {
                            String::new()
                        },
                    })
                    .collect(),
                circumstances: String::new(),
            }),
            None => Outcome::Other {
                kind: crate::domain::CaseOutcomeKind::NoDecision,
                basis: "Kết luận ghi trong hồ sơ lưu.".into(),
                reference: "KL-2026-0191".into(),
            },
        };
        Case {
            id: Id::from_u128(1000 + self.fixture_id),
            code: format!("VV-{:06}", self.fixture_id),
            name: String::new(),
            trashed: false,
            parties: vec![SubjectSnapshot::from(subject)],
            period: Period {
                start: Some(start),
                end,
            },
            location: subject.address().into(),
            unit: UNIT.into(),
            sector: self.sector.into(),
            behavior: self.behavior.into(),
            minutes,
            outcome,
            notes: String::new(),
            attachments: Vec::new(),
        }
    }
}
