use super::*;
use std::{fs::File, io::Write, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

fn docx(path: &Path, paragraphs: &[&str]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    write!(zip, r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#).unwrap();
    for paragraph in paragraphs {
        write!(zip, "<w:p><w:r><w:t>{paragraph}</w:t></w:r></w:p>").unwrap();
    }
    write!(zip, "</w:body></w:document>").unwrap();
    zip.finish().unwrap();
}

#[test]
fn docx_import_preserves_roles_and_requires_valid_identifiers() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("biên bản.docx");
    docx(
        &path,
        &[
            "Số: 9/BB-VPHC",
            "BIÊN BẢN VI PHẠM HÀNH CHÍNH",
            "Hôm nay, ngày 22 tháng 12 năm 2026 tại trụ sở",
            "Chúng tôi gồm:",
            "1. Người có thẩm quyền lập biên bản:",
            "Họ và tên: Người Lập",
            "2. Người chứng kiến:",
            "Họ và tên: Người chứng kiến",
            "Tiến hành lập biên bản vi phạm hành chính đối với cá nhân có tên sau đây:",
            "Họ và tên: Cá nhân Mẫu; Ngày sinh: 12/03/1990; Số định danh cá nhânCMND/Hộ chiếu: 012345678901",
            "Nơi ở hiện tại: Đường A &amp; Đường B",
            "Đã có các hành vi vi phạm hành chính: Hành vi thử nghiệm",
            "Địa điểm xảy ra vi phạm: Cửa hàng thử nghiệm",
        ],
    );
    let file = ReadJob::new().read(&path).unwrap();
    let detected = file.documents(None);
    assert_eq!(detected.len(), 1);
    let document = &detected[0];
    assert_eq!(document.kind, NumberedDocumentKind::ViolationMinutes);
    assert_eq!(document.parties.len(), 1);
    let values = |fields: &[Candidate]| {
        fields
            .iter()
            .map(|field| (field.key, field.value.clone()))
            .collect::<Values>()
    };
    let fields = values(&document.parties[0]);
    let SubjectProfile::Individual(person) = subject_profile(&fields).unwrap() else {
        panic!()
    };
    assert_eq!(person.name, "Cá nhân Mẫu");
    assert_eq!(person.birth_date, NaiveDate::from_ymd_opt(1990, 3, 12));
    assert_eq!(person.residential_address, "Đường A & Đường B");
    let case = values(&document.case_fields);
    assert_eq!(case.get(&Key::Maker).unwrap(), "Người Lập");
    assert_eq!(case.len(), 4);
}

#[test]
fn document_number_date_and_agency_do_not_trigger_an_import() {
    let lines = [
        (1, "ỦY BAN NHÂN DÂN XÃ MẪU"),
        (1, "Số: 991/BB-VPHC"),
        (1, "BIÊN BẢN VI PHẠM HÀNH CHÍNH"),
        (1, "Ngày lập biên bản: 22/12/2026"),
        (2, "Cơ quan ban hành: Cơ quan Mẫu"),
        (2, "Số: 992/QĐ-XPHC"),
        (2, "Ngày ban hành: 24/12/2026"),
        (2, "QUYẾT ĐỊNH XỬ PHẠT VI PHẠM HÀNH CHÍNH"),
    ]
    .map(|(page, text)| extract::Line {
        page,
        text: text.into(),
        source: format!("Trang {page}"),
        ocr: true,
    });
    assert!(extract::detect(&lines, None, true).is_empty());
    assert!(extract::detect(&lines, Some(NumberedDocumentKind::ViolationMinutes), true).is_empty());
}

#[test]
fn mixed_document_uses_distinct_page_ranges() {
    let lines = [
        (1, "Số: 10/BB-VPHC"),
        (1, "Biên bản vi phạm hành chính"),
        (1, "Hành vi vi phạm: Hành vi của biên bản"),
        (2, "Số: 22/QĐ-XPHC"),
        (2, "QUYẾT ĐỊNH XỬ PHẠT VI PHẠM HÀNH CHÍNH"),
        (2, "QUYẾT ĐỊNH:"),
        (
            2,
            "Điều 1. Xử phạt vi phạm hành chính đối với tổ chức có tên sau đây",
        ),
        (2, "Tên tổ chức: Công ty Mẫu"),
        (2, "Mã số doanh nghiệp: 0123456789"),
        (2, "Ngày cấp: 22/02/2023"),
        (
            3,
            "Đã có hành vi vi phạm hành chính: Hành vi trong quyết định",
        ),
        (3, "Hình thức xử phạt chính: Phạt tiền."),
        (3, "Về mức: 1.500.000 đồng"),
    ]
    .map(|(page, line)| extract::Line {
        page,
        text: line.into(),
        source: format!("Trang {page}"),
        ocr: false,
    });
    let documents = extract::detect(&lines, None, true);
    assert_eq!(documents.len(), 2);
    assert_eq!(documents[0].location, "Trang 1");
    assert!(documents[0].parties.is_empty());
    let decision = &documents[1];
    assert_eq!(decision.location, "Trang 2–3");
    assert!(
        decision
            .case_fields
            .iter()
            .any(|field| field.key == Key::Fine && field.value == "1500000")
    );
    assert_eq!(decision.parties.len(), 1);
    assert_eq!(decision.parties[0][0].value, "Công ty Mẫu");
    assert!(
        !decision.parties[0]
            .iter()
            .any(|field| field.key == Key::IdentityIssuedOn)
    );
}

#[test]
fn environment_scan_keeps_label_noise_and_continuation_pages_in_context() {
    let lines = [
        (1, "BIÊN BẢN VI PHẠM HÀNH CHÍNH"),
        (1, "Tiến hành lập biên bản vi phạm hành chính đối với cá nhân có tên sau đây:"),
        (1, "<Họ và tên>x”: Bà Cá Nhân Mẫu Giới tính: Nữ"),
        (1, "Năm sinh: 05/06/1991"),
        (1, "Số định danh cá nhân/CMND/Hộ chiếu: 012345678901; Ngày cấp: 15/05/2020; Nơi cấp: Cơ quan Mẫu"),
        (1, "Đã có các hành vi vi phạm hành chính: Tập kết chất thải tại khu vực A"),
        (2, "và để chất thải ngoài khu vực được phép."),
        (2, "2. Quy định tại: Khoản 1"),
        (3, "BIÊN BẢN LÀM VIỆC"),
        (3, "Hành vi vi phạm: Nội dung thuộc tài liệu khác."),
        (4, "QUYẾT ĐỊNH"),
        (4, "Xử phạt vi phạm hành chính trong lĩnh vực bảo vệ môi trường"),
        (4, "Điều 1. Xử phạt vi phạm hành chính đối với cá nhân có tên sau đây:"),
        (4, "<Họ và tên>?”: Cá Nhân Mẫu Giới tính: Nữ"),
        (5, "Hành vi vi phạm: Hành vi ghi trong quyết định."),
        (5, "a) Hình thức xử phạt chính: “ Phạt tiền:"),
        (5, "Bằng số: Số tiền 3.500.000x (Ba triệu năm trăm nghìn đồng)"),
        (5, "Hình thức xử phạt bổ sung:"),
        (5, "Phạt tiền: 6.000.000 đồng"),
    ].map(|(page, text)| extract::Line {
        page, text: text.into(), source: format!("Trang {page}"), ocr: true,
    });
    let documents = extract::detect(&lines, None, true);
    assert_eq!(documents.len(), 2);
    let bb = &documents[0];
    assert_eq!(bb.location, "Trang 1–2");
    let person = bb.parties[0]
        .iter()
        .map(|field| (field.key, field.value.clone()))
        .collect();
    let SubjectProfile::Individual(person) = subject_profile(&person).unwrap() else {
        panic!()
    };
    assert_eq!(person.name, "Cá Nhân Mẫu");
    assert_eq!(person.gender, "Nữ");
    assert_eq!(person.identity_number, "012345678901");
    assert_eq!(
        person.identity_issued_on,
        NaiveDate::from_ymd_opt(2020, 5, 15)
    );
    let behavior = bb
        .case_fields
        .iter()
        .find(|field| field.key == Key::Behavior)
        .unwrap();
    assert!(behavior.value.contains("và để chất thải"));
    assert!(!behavior.value.contains("Nội dung thuộc tài liệu khác"));
    assert!(behavior.source.starts_with("Trang 1 – Trang 2"));
    let decision = &documents[1];
    assert_eq!(decision.location, "Trang 4–5");
    let fine = decision
        .case_fields
        .iter()
        .filter(|field| field.key == Key::Fine)
        .collect::<Vec<_>>();
    assert_eq!(fine.len(), 1);
    assert_eq!(fine[0].value, "3500000");
    assert!(fine[0].uncertain);
    assert!(fine[0].source.starts_with("Trang 5"));
}

#[test]
fn scan_keeps_the_subject_intro_and_stops_at_a_temporary_seizure_decision() {
    let lines = [
        (1, "QUYẾT ĐỊNH"),
        (1, "Xử phạt vi phạm hành chính"),
        (
            1,
            "1. Xử, phát vi ¡phạm hành chính đối với bà có tên sau đây:",
        ),
        (1, "Họ và tên: Cá Nhân Mẫu Giới tính: Nữ"),
        (1, "Ngày, tháng,nămsinh: 05/06/1991"),
        (1, "Số CEC: 012345678901"),
        (
            1,
            "Hành vi vi phạm: Ngày 15/10/2025, hoạt động không đúng quy định.",
        ),
        (2, "QUYẾT ĐỊNH"),
        (2, "Tạm giữ tang vật, phương tiện vi phạm hành chính"),
        (2, "1. Tạm giữ tang vật đối với bà có tên sau đây:"),
        (2, "Họ và tên: Người trong quyết định tạm giữ"),
        (2, "Hành vi vi phạm: Nội dung khác."),
    ]
    .map(|(page, text)| extract::Line {
        page,
        text: text.into(),
        source: format!("Trang {page}"),
        ocr: true,
    });
    let detected = extract::detect(&lines, None, true);
    assert_eq!(detected.len(), 1);
    let decision = &detected[0];
    assert_eq!(decision.location, "Trang 1");
    let fields = decision.parties[0]
        .iter()
        .map(|field| (field.key, field.value.clone()))
        .collect();
    let SubjectProfile::Individual(person) = subject_profile(&fields).unwrap() else {
        panic!()
    };
    assert_eq!(person.name, "Cá Nhân Mẫu");
    assert_eq!(person.birth_date, NaiveDate::from_ymd_opt(1991, 6, 5));
    assert!(
        decision
            .case_fields
            .iter()
            .any(|field| field.key == Key::ViolationStart && field.value == "15/10/2025")
    );
    assert!(
        extract::detect(
            &lines[7..],
            Some(NumberedDocumentKind::SanctionDecision),
            true
        )
        .is_empty()
    );
}

#[test]
fn empty_template_values_and_short_birth_years_do_not_create_profiles() {
    assert!(date("1990").is_none());
    assert!(fine("2,5").is_none());
    assert!(fine("không quá 1000").is_none());
    assert!(
        subject_profile(&Values::from([
            (Key::PersonName, "A".into()),
            (Key::Identity, "0123".into())
        ]))
        .is_err()
    );
    let job = ReadJob::new();
    job.cancel();
    assert!(matches!(
        job.read(Path::new("absent.pdf")),
        Err(ReadError::Cancelled)
    ));
}

#[test]
#[ignore = "uses local sample files and the packaged native readers"]
fn inspect_local_readers() {
    if let Some(path) = std::env::var_os("SO_XU_PHAT_SAMPLE_EXCLUDED") {
        let file = ReadJob::new().read(Path::new(&path)).unwrap();
        for kind in [
            NumberedDocumentKind::SanctionDecision,
            NumberedDocumentKind::ViolationMinutes,
        ] {
            assert!(file.documents(Some(kind)).is_empty(), "{kind:?}");
        }
        println!("SO_XU_PHAT_SAMPLE_EXCLUDED: không có đề xuất nhập");
    }
    for (variable, expected, keys) in [
        (
            "SO_XU_PHAT_SAMPLE_DOCX",
            Some(NumberedDocumentKind::ViolationMinutes),
            &[Key::OrganizationName, Key::Behavior][..],
        ),
        ("SO_XU_PHAT_SAMPLE_PDF", None, &[][..]),
        (
            "SO_XU_PHAT_SAMPLE_TEXT_PDF",
            Some(NumberedDocumentKind::ViolationMinutes),
            &[Key::Behavior][..],
        ),
        (
            "SO_XU_PHAT_SAMPLE_MINUTES",
            Some(NumberedDocumentKind::ViolationMinutes),
            &[Key::Identity][..],
        ),
        (
            "SO_XU_PHAT_SAMPLE_DECISION",
            Some(NumberedDocumentKind::SanctionDecision),
            &[][..],
        ),
    ] {
        let Some(path) = std::env::var_os(variable) else {
            continue;
        };
        let file = ReadJob::new()
            .read(Path::new(&path))
            .unwrap_or_else(|error| panic!("{variable}: {error}"));
        let documents = file.documents(expected);
        for document in documents {
            let case = document
                .case_fields
                .iter()
                .map(|field| field.key)
                .collect::<Vec<_>>();
            let party = document
                .parties
                .iter()
                .flatten()
                .map(|field| field.key)
                .collect::<Vec<_>>();
            println!(
                "{variable}: {:?} · {} · {case:?} {party:?}",
                document.kind, document.location
            );
        }
        assert!(
            documents
                .iter()
                .any(|doc| doc.has_fields() && expected.is_none_or(|kind| doc.kind == kind)),
            "{variable}"
        );
        for key in keys {
            assert!(
                documents.iter().any(|doc| doc
                    .case_fields
                    .iter()
                    .chain(doc.parties.iter().flatten())
                    .any(|field| field.key == *key && key.valid(&field.value))),
                "{variable}: {key:?}"
            );
        }
        for (suffix, key) in [
            ("DATE", Key::ViolationStart),
            ("LOCATION", Key::ViolationLocation),
        ] {
            if let Ok(expected) = std::env::var(format!("{variable}_{suffix}")) {
                let candidates: Vec<_> = documents
                    .iter()
                    .flat_map(|doc| &doc.case_fields)
                    .filter(|field| field.key == key)
                    .collect();
                if expected == "-" {
                    assert!(candidates.is_empty(), "{variable}: unexpected {key:?}");
                } else {
                    assert!(
                        candidates.iter().any(|field| {
                            lookup_key(&field.value) == lookup_key(&expected) && field.uncertain
                        }),
                        "{variable}: missing reviewed {key:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn scanned_decision_uses_quoted_offence_and_cross_checks_company_name() {
    let lines = [
        (1, "QUYẾT ĐỊNH"),
        (1, "Xử phạt vi phạm hành chính"),
        (
            1,
            "Căn cứ Nghị định số 123/2020/NĐ-CP ngày 01/01/2020 của Chính phủ quy",
        ),
        (
            1,
            "1. Xử phạt vi phạm hành chính đối với tổ chức có tên sau đây:",
        ),
        (1, "Tên của tổ chức: CÔNG TY MÂU"),
        (
            1,
            "Số GCN đăng ký đầu tư/DN hoặc GP thành lập/ÐK hoạt động: 0123456789",
        ),
        (
            1,
            "Người đại diện theo pháp luật: Nguyễn Văn A Giới tính: Nam",
        ),
        (
            1,
            "2. Đã thực hiện hành vi vi phạm hành chính: “Không làm thu tục đôi chứng",
        ),
        (
            1,
            "nhận đăng ký xe”; cụ thể: Ngày 01/01/2020, đơn vị đã đổi tên thành “Công",
        ),
        (1, "ty Mẫu” theo giấy chứng nhận."),
        (
            2,
            "3. Quy định tại: Điểm c, khoản 7, Điều 32, Nghị định số 123/2020/NĐ-CP",
        ),
        (2, "a) Hình thức xử phạt chính: Phạt tiên."),
        (2, "Cụ thể: Phạt tiền 10.000.000đ (Mười triệu đồng chẵn)."),
        (2, "b) Hình thức xử phạt bổ sung: Không."),
        (2, "Phạt tiền: 500.000 đồng"),
        (3, "Nơi nhận: KT. TRƯỞNG CÔNG AN XÃ"),
        (3, "- Lưu: PHÓ TRƯỞNG CÔNG AN XÃ"),
        (3, "Trung tá Nguyễn Văn B"),
    ]
    .map(|(page, text)| extract::Line {
        page,
        text: text.into(),
        source: format!("Trang {page}"),
        ocr: true,
    });
    let docs = extract::detect(&lines, None, true);
    assert_eq!(docs.len(), 1);
    let doc = &docs[0];
    assert_eq!(doc.parties.len(), 1);
    let fields = doc.parties[0]
        .iter()
        .chain(&doc.case_fields)
        .map(|c| (c.key, c.value.as_str()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(fields[&Key::OrganizationName], "CÔNG TY MẪU");
    assert!(doc.parties[0][0].uncertain);
    assert_eq!(fields[&Key::RegistrationNumber], "0123456789");
    assert_eq!(fields[&Key::Representative], "Nguyễn Văn A");
    assert_eq!(
        fields[&Key::Behavior],
        "Không làm thủ tục đổi chứng nhận đăng ký xe"
    );
    assert!(!fields.contains_key(&Key::ViolationStart));
    assert_eq!(fields[&Key::LegalDocument], "Nghị định số 123/2020/NĐ-CP");
    assert_eq!(
        fields[&Key::Provision],
        "Điểm c, khoản 7, Điều 32, Nghị định số 123/2020/NĐ-CP"
    );
    assert_eq!(fields[&Key::Fine], "10000000");
    assert_eq!(fields[&Key::SignerTitle], "PHÓ TRƯỞNG CÔNG AN XÃ");
    assert_eq!(fields[&Key::Signer], "Nguyễn Văn B");
}

fn violation_candidates(
    kind: NumberedDocumentKind,
    pages: &[(usize, &str)],
) -> Vec<DetectedDocument> {
    let lines: Vec<_> = pages
        .iter()
        .map(|&(page, text)| extract::Line {
            page,
            text: text.into(),
            source: format!("Trang {page}"),
            ocr: true,
        })
        .collect();
    extract::detect(&lines, Some(kind), true)
}

#[test]
fn incident_date_and_location_come_from_the_offence_across_lines() {
    for kind in [
        NumberedDocumentKind::ViolationMinutes,
        NumberedDocumentKind::SanctionDecision,
    ] {
        let docs = violation_candidates(
            kind,
            &[
                (1, "Hôm nay, ngày 08/10/2025 tại Trụ sở đơn vị."),
                (
                    1,
                    "2. Đã thực hiện hành vi vi phạm hành chính: (8) Khoảng 13 giờ 30 phút, ngày",
                ),
                (
                    2,
                    "07/10/2025, người điều khiển trú tại thôn A có hành vi vận chuyển vật liệu để rơi vãi ra",
                ),
                (2, "môi trường trong khi tham gia giao thông tại thôn B,"),
                (2, "xã C, tỉnh D. Xe đã được đưa về trụ sở."),
                (2, "3. Quy định tại: Khoản 3, Điều 25."),
                (
                    2,
                    "Biên bản đã giao trực tiếp cho tổ chức vi phạm vào hồi 9 giờ, ngày 09/10/2025.",
                ),
            ],
        );
        let fields = &docs[0].case_fields;
        for (key, value) in [
            (Key::ViolationStart, "07/10/2025"),
            (Key::ViolationLocation, "thôn B, xã C, tỉnh D"),
        ] {
            let found: Vec<_> = fields.iter().filter(|field| field.key == key).collect();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].value, value);
            assert!(found[0].source.contains("Trang 2") && found[0].uncertain);
        }
    }
}

#[test]
fn explicit_incident_period_extracts_both_endpoints_and_rejects_a_reversed_range() {
    for (period, expected_end) in [
        (
            "Từ ngày 02 tháng 10 năm 2025 đến ngày 06/10/2025",
            Some("06/10/2025"),
        ),
        ("Từ ngày 06/10/2025 đến ngày 02/10/2025", None),
    ] {
        let line = format!("Thời gian vi phạm: {period}.");
        let docs = violation_candidates(
            NumberedDocumentKind::ViolationMinutes,
            &[(1, "BIÊN BẢN VI PHẠM HÀNH CHÍNH"), (1, &line)],
        );
        let fields: Vec<_> = docs.iter().flat_map(|doc| &doc.case_fields).collect();
        assert_eq!(
            fields
                .iter()
                .find(|field| field.key == Key::ViolationEnd)
                .map(|field| field.value.as_str()),
            expected_end
        );
        assert_eq!(
            fields
                .iter()
                .find(|field| field.key == Key::ViolationStart)
                .map(|field| field.value.as_str()),
            expected_end.map(|_| "02/10/2025")
        );
    }
}

#[test]
fn administrative_dates_and_locations_do_not_fill_the_incident() {
    let docs = violation_candidates(
        NumberedDocumentKind::ViolationMinutes,
        &[
            (1, "Hôm nay, ngày 16/12/2026 tại Trụ sở đơn vị."),
            (
                1,
                "Hành vi vi phạm được phát hiện tại trụ sở trong quá trình tiếp nhận hồ sơ.",
            ),
            (
                1,
                "2. Đã có hành vi vi phạm hành chính: Ngày 06/02/2018, doanh nghiệp đã đổi tên.",
            ),
            (1, "3. Quy định tại: văn bản ngày 26/12/2024."),
            (
                2,
                "Biên bản đã giao cho người vi phạm vào hồi 11 giờ, ngày 16/12/2026.",
            ),
        ],
    );
    assert!(!docs[0].case_fields.iter().any(|field| matches!(
        field.key,
        Key::ViolationStart | Key::ViolationEnd | Key::ViolationLocation
    )));
}

#[test]
fn explicit_discovery_date_is_only_a_candidate_for_manual_review() {
    let docs = violation_candidates(
        NumberedDocumentKind::ViolationMinutes,
        &[
            (1, "BIÊN BẢN VI PHẠM HÀNH CHÍNH"),
            (
                1,
                "Hành vi vi phạm được phát hiện vào hồi 11 giờ 30 phút, ngày 16/12/2026.",
            ),
        ],
    );
    let candidate = docs[0]
        .case_fields
        .iter()
        .find(|field| field.key == Key::ViolationStart)
        .unwrap();
    assert_eq!(candidate.value, "16/12/2026");
    assert!(candidate.uncertain && candidate.source.contains("Ngày phát hiện"));
}

#[test]
fn conflicting_incident_dates_for_the_same_party_require_review() {
    let lines = [
        (1, "BIÊN BẢN VI PHẠM HÀNH CHÍNH"),
        (
            1,
            "Tiến hành lập biên bản vi phạm hành chính đối với cá nhân có tên sau đây:",
        ),
        (1, "Số CCCD: 012345678901"),
        (1, "Ngày vi phạm: 04/10/2025"),
        (2, "QUYẾT ĐỊNH XỬ PHẠT VI PHẠM HÀNH CHÍNH"),
        (
            2,
            "1. Xử phạt vi phạm hành chính đối với cá nhân có tên sau đây:",
        ),
        (2, "Số CCCD: 012345678901"),
        (2, "Ngày vi phạm: 05/10/2025"),
    ]
    .map(|(page, text)| extract::Line {
        page,
        text: text.into(),
        source: format!("Trang {page}"),
        ocr: false,
    });
    let docs = extract::detect(&lines, None, true);
    assert_eq!(docs.len(), 2);
    for (doc, expected) in docs.iter().zip(["04/10/2025", "05/10/2025"]) {
        assert!(
            doc.case_fields
                .iter()
                .any(|field| field.key == Key::ViolationStart
                    && field.value == expected
                    && field.uncertain)
        );
    }
}
