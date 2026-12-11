//! Tạo cơ sở dữ liệu demo cho ứng dụng Sổ xử phạt.
//!
//! Chạy: `cargo run --locked --offline --example seed_demo [thư-mục-đích]`
//! Mặc định ghi vào `demo-data/quan-ly-xp-vphc.sqlite3` trong thư mục dự án.
//! Sau đó mở ứng dụng → tab Cài đặt → "Chọn tệp database" và trỏ tới tệp này.

use chrono::NaiveDate;
use so_xu_phat::domain::*;
use so_xu_phat::store::LocalStore;
use std::path::PathBuf;

fn main() {
    let directory = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("demo-data"), PathBuf::from);
    std::fs::create_dir_all(&directory).expect("tạo thư mục đích");
    let database = directory.join("quan-ly-xp-vphc.sqlite3");
    let sidecars = [
        database.clone(),
        database.with_file_name("quan-ly-xp-vphc.sqlite3-wal"),
        database.with_file_name("quan-ly-xp-vphc.sqlite3-shm"),
    ];
    for path in &sidecars {
        let _ = std::fs::remove_file(path);
    }

    let store = LocalStore::open(&directory).expect("mở cơ sở dữ liệu");
    let ledger = demo_ledger();
    for subject in &ledger.subjects {
        store.save_subject(subject.clone()).expect("lưu đối tượng");
    }
    for case in &ledger.cases {
        store.save_case(case.clone(), &ledger).expect("lưu hồ sơ");
    }

    // Đính kèm một tài liệu mẫu cho hồ sơ có biên bản, để thử tính năng tệp đính kèm.
    let attachment_source = directory.join("quyet-dinh-mau.txt");
    std::fs::write(
        &attachment_source,
        b"Quyet dinh mau ded thu ten dinh kem theo ho so.\n",
    )
    .expect("ghi tệp mẫu");
    let with_minutes = ledger
        .cases
        .iter()
        .find(|case| case.minutes.is_some())
        .expect("demo ledger có hồ sơ kèm biên bản");
    let updated = store
        .attach_file(
            with_minutes.clone(),
            &attachment_source,
            "Quyết định hành chính".into(),
            "01".into(),
            &ledger,
        )
        .expect("đính kèm tài liệu");
    let _ = store.extract_file(
        updated.id,
        updated.attachments[0].id,
        &directory.join("trich-xuat.txt"),
    );
    let _ = std::fs::remove_file(&attachment_source);

    let reopened = LocalStore::open_file(&database).expect("mở lại cơ sở dữ liệu");
    let check = reopened.load().expect("đọc lại nội dung");
    println!(
        "Đã ghi {} đối tượng, {} hồ sơ vào {}",
        check.subjects.len(),
        check.cases.len(),
        database.display()
    );
}

fn demo_ledger() -> Ledger {
    let subjects = vec![
        person(
            1,
            "Trần An Bình",
            "Nam",
            "1989-08-14",
            "Phường Minh An",
            "012345678001",
        ),
        person(
            2,
            "Lê Hoài Nam",
            "Nam",
            "1994-12-01",
            "Phường Minh An",
            "012345678002",
        ),
        person(
            3,
            "Phạm Thảo Vy",
            "Nữ",
            "2009-06-15",
            "Phường Đông Hải",
            "012345678003",
        ),
        person(
            4,
            "Nguyễn Gia Phúc",
            "Nam",
            "1985-01-07",
            "Phường Tân Lâm",
            "012345678004",
        ),
        organization(
            5,
            "Công ty TNHH Sao Sáng",
            "Phường Tân Lâm",
            "010002080000",
            "Vũ Thanh Minh",
        ),
        organization(
            6,
            "Công ty TNHH Bắc Nguyên",
            "Phường Đông Hải",
            "010004670000",
            "Đặng Mai Linh",
        ),
    ];
    let cases = vec![
        sanctioned(
            101,
            &subjects[0],
            "Gây mất trật tự tại nơi công cộng",
            "An ninh, trật tự",
            "2026-11-20",
            Some("2026-11-21"),
            "129/QĐ-XPVPHC",
            "2026-11-24",
            2_500_000,
            true,
            vec![Measure {
                group: MeasureGroup::Supplementary,
                name: "Tịch thu tang vật, phương tiện VPHC".into(),
                reason: String::new(),
                applied_on: None,
                sanction_kind: Some(SanctionKind::Confiscation),
                fine: None,
            }],
        ),
        sanctioned(
            102,
            &subjects[4],
            "Vi phạm quy định về vệ sinh môi trường",
            "Môi trường",
            "2026-11-18",
            Some("2026-11-21"),
            "125/QĐ-XPVPHC",
            "2026-11-23",
            7_500_000,
            true,
            vec![Measure {
                group: MeasureGroup::Remedy,
                name: REMEDIES[2].into(),
                reason: String::new(),
                applied_on: None,
                sanction_kind: None,
                fine: None,
            }],
        ),
        sanctioned(
            103,
            &subjects[1],
            "Vi phạm quy định về trật tự đô thị",
            "Xây dựng",
            "2026-11-25",
            None,
            "133/QĐ-XPVPHC",
            "2026-11-27",
            1_800_000,
            true,
            vec![Measure {
                group: MeasureGroup::Remedy,
                name: REMEDIES[1].into(),
                reason: String::new(),
                applied_on: None,
                sanction_kind: None,
                fine: None,
            }],
        ),
        unsanctioned(104, &subjects[2], "", "An ninh, trật tự", "2026-11-22"),
        sanctioned(
            105,
            &subjects[5],
            "Vi phạm quy định về quản lý chất thải",
            "Môi trường",
            "2026-11-24",
            None,
            "130/QĐ-XPVPHC",
            "2026-11-25",
            0,
            true,
            vec![Measure {
                group: MeasureGroup::Preventive,
                name: PREVENTIONS[2].into(),
                reason: "Chờ kết quả kiểm tra, cần giữ phương tiện vi phạm.".into(),
                applied_on: Some(date("2026-11-24")),
                sanction_kind: None,
                fine: None,
            }],
        ),
        sanctioned(
            106,
            &subjects[3],
            "Vi phạm quy định nơi công cộng",
            "An ninh, trật tự",
            "2026-11-19",
            None,
            "118/QĐ-XPVPHC",
            "2026-11-21",
            1_500_000,
            false,
            vec![],
        ),
        sanctioned(
            107,
            &subjects[0],
            "Vi phạm trật tự đô thị",
            "Xây dựng",
            "2026-10-12",
            None,
            "087/QĐ-XPVPHC",
            "2026-10-15",
            1_000_000,
            true,
            vec![],
        ),
        sanctioned(
            108,
            &subjects[3],
            "Buôn bán hàng không rõ nguồn gốc",
            "Thương mại",
            "2026-12-01",
            None,
            "140/QĐ-XPVPHC",
            "2026-12-05",
            3_200_000,
            true,
            vec![
                Measure {
                    group: MeasureGroup::Remedy,
                    name: REMEDIES[7].into(),
                    reason: String::new(),
                    applied_on: None,
                    sanction_kind: None,
                    fine: None,
                },
                Measure {
                    group: MeasureGroup::Supplementary,
                    name: SanctionKind::Confiscation.label().into(),
                    reason: String::new(),
                    applied_on: None,
                    sanction_kind: Some(SanctionKind::Confiscation),
                    fine: None,
                },
            ],
        ),
        unsanctioned(
            109,
            &subjects[5],
            "Hóa đơn giao dịch chưa đúng biểu mẫu",
            "Thương mại",
            "2026-12-03",
        ),
        sanctioned(
            110,
            &subjects[2],
            "Đỗ xe gây cản trở giao thông",
            "Giao thông",
            "2026-12-04",
            None,
            "142/QĐ-XPVPHC",
            "2026-12-06",
            600_000,
            true,
            vec![Measure {
                group: MeasureGroup::Preventive,
                name: PREVENTIONS[0].into(),
                reason: "Xác minh tình tiết theo hồ sơ lưu.".into(),
                applied_on: Some(date("2026-12-04")),
                sanction_kind: None,
                fine: None,
            }],
        ),
    ];
    Ledger { subjects, cases }
}

fn person(
    code: u128,
    name: &str,
    gender: &str,
    birth: &str,
    address: &str,
    identity: &str,
) -> Subject {
    Subject {
        id: Id::from_u128(code),
        code: format!("DT-{code:06}"),
        profile: SubjectProfile::Individual(Person {
            name: name.into(),
            birth_date: Some(date(birth)),
            gender: gender.into(),
            permanent_address: address.into(),
            residential_address: address.into(),
            identity_number: identity.into(),
            identity_issued_on: Some(date("2021-01-15")),
            identity_issuer: "Cục Cảnh sát QH".into(),
            phone: format!("09{}{:07}", identity.len(), code),
        }),
    }
}

fn organization(
    code: u128,
    name: &str,
    address: &str,
    enterprise_number: &str,
    representative: &str,
) -> Subject {
    Subject {
        id: Id::from_u128(code),
        code: format!("DT-{code:06}"),
        profile: SubjectProfile::Organization(Box::new(Organization {
            name: name.into(),
            enterprise_number: enterprise_number.into(),
            identifier: enterprise_number.into(),
            headquarters: address.into(),
            registration_no: format!("ĐKDN-{:03}", code - 4),
            registration_issued_on: Some(date("2019-05-20")),
            registration_issuer: "Phòng Đăng ký kinh doanh".into(),
            representative: Person {
                name: representative.into(),
                birth_date: Some(date("1978-03-11")),
                gender: "Nam".into(),
                permanent_address: address.into(),
                residential_address: address.into(),
                identity_number: format!("01234569{:04}", code - 4),
                identity_issued_on: Some(date("2020-06-01")),
                identity_issuer: "Cục Cảnh sát QH".into(),
                phone: format!("091{:07}", code - 4),
            },
            representative_title: "Giám đốc".into(),
            delegate: None,
            authorization_no: String::new(),
            authorization_scope: String::new(),
        })),
    }
}

#[allow(clippy::too_many_arguments)]
fn sanctioned(
    code: u128,
    subject: &Subject,
    behavior: &str,
    sector: &str,
    day: &str,
    end: Option<&str>,
    number: &str,
    issued: &str,
    fine: i64,
    minutes: bool,
    measures: Vec<Measure>,
) -> Case {
    let start = date(day);
    let minutes = minutes.then(|| Minutes {
        id: Id::from_u128(2000 + code),
        number: format!("BB-2026-{:04}", code),
        maker: "An Hòa".into(),
        date: Some(end.map_or(start, date)),
        location: "Trụ sở đơn vị".into(),
        violation_location: subject.address().into(),
    });
    let outcome = Outcome::Sanctioned(Decision {
        id: Id::from_u128(3000 + code),
        number: number.into(),
        date: Some(date(issued)),
        issuer: demo_unit().into(),
        signer: "Nguyễn Minh Sơn".into(),
        signer_title: "Người có thẩm quyền".into(),
        legal_document: "Văn bản lưu cùng quyết định mẫu".into(),
        provision: "Điều khoản ghi trên quyết định mẫu".into(),
        main: Sanction {
            kind: Some(if fine > 0 {
                SanctionKind::Fine
            } else {
                SanctionKind::Warning
            }),
            fine: (fine > 0).then_some(fine),
        },
        measures,
        circumstances: String::new(),
    });
    Case {
        id: Id::from_u128(1000 + code),
        code: format!("VV-{code:06}"),
        name: String::new(),
        trashed: false,
        parties: vec![SubjectSnapshot::from(subject)],
        period: Period {
            start: Some(start),
            end: end.map(date),
        },
        location: subject.address().into(),
        unit: demo_unit().into(),
        sector: sector.into(),
        behavior: behavior.into(),
        minutes,
        outcome,
        notes: String::new(),
        attachments: Vec::new(),
    }
}

fn unsanctioned(code: u128, subject: &Subject, behavior: &str, sector: &str, day: &str) -> Case {
    let start = date(day);
    Case {
        id: Id::from_u128(1000 + code),
        code: format!("VV-{code:06}"),
        name: String::new(),
        trashed: false,
        parties: vec![SubjectSnapshot::from(subject)],
        period: Period {
            start: Some(start),
            end: None,
        },
        location: subject.address().into(),
        unit: demo_unit().into(),
        sector: sector.into(),
        behavior: behavior.into(),
        minutes: None,
        outcome: Outcome::Other {
            kind: CaseOutcomeKind::NoDecision,
            basis: "Chưa đủ căn cứ ra quyết định xử phạt.".into(),
            reference: format!("KL-2026-{:04}", code),
        },
        notes: String::new(),
        attachments: Vec::new(),
    }
}

fn demo_unit() -> &'static str {
    so_xu_phat::demo::UNIT
}

fn date(value: &str) -> NaiveDate {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").expect("ngày hợp lệ")
}
