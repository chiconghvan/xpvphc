use super::*;
use crate::{domain::*, store::LocalStore};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use tempfile::TempDir;

enum Value<'a> {
    Text(&'a str),
    Number(f64),
    Date,
    Formula,
}

use Value::*;
type Fixture<'a> = &'a [(&'a str, u32, &'a [(&'a str, Value<'a>)])];

fn workbook(dir: &TempDir, kind: ImportKind, fixture: Fixture<'_>) -> WorkbookInput {
    let mut workbook = Workbook::new();
    for (name, columns) in schema::sheets(kind) {
        let sheet = workbook.add_worksheet().set_name(name).unwrap();
        for (column, field) in columns.iter().enumerate() {
            sheet
                .write_string(0, column as u16, field.heading())
                .unwrap();
        }
        for (_, row, values) in fixture.iter().filter(|(sheet, _, _)| *sheet == name) {
            for (key, value) in *values {
                let col = columns
                    .iter()
                    .position(|column| column.key == *key)
                    .unwrap() as u16;
                match value {
                    Text(text) => sheet.write_string(row - 1, col, *text).unwrap(),
                    Number(number) => sheet.write_number(row - 1, col, *number).unwrap(),
                    Date => sheet
                        .write_datetime_with_format(
                            row - 1,
                            col,
                            ExcelDateTime::from_ymd(1990, 4, 25).unwrap(),
                            &Format::new().set_num_format("dd/mm/yyyy"),
                        )
                        .unwrap(),
                    Formula => sheet.write_formula(row - 1, col, "=1+1").unwrap(),
                };
            }
        }
    }
    let path = dir.path().join(kind.filename());
    workbook.save(&path).unwrap();
    read_workbook(path, kind).unwrap()
}

fn individual() -> [(&'static str, Value<'static>); 6] {
    [
        ("person-name", Text("Nguyễn Văn Kiểm Thử")),
        ("person-birth", Date),
        ("person-gender", Text("Nam")),
        ("person-id", Text("001090000029")),
        ("person-permanent", Text("Địa chỉ thử")),
        ("person-phone", Text("0901234567")),
    ]
}

fn organization() -> [(&'static str, Value<'static>); 13] {
    [
        ("organization-name", Text("Công ty Kiểm Thử")),
        ("enterprise-no", Text("001232")),
        ("organization-id", Text("001234")),
        ("registration-no", Text("001246/GCN")),
        ("rep-name", Text("Người Đại Diện")),
        ("rep-birth", Text("27/04/1990")),
        ("rep-gender", Text("Nữ")),
        ("rep-id", Text("001090000100")),
        ("rep-permanent", Text("Thường trú")),
        ("rep-residential", Text("Cư trú")),
        ("delegate-name", Text("Người Được Ủy Quyền")),
        ("authorization-no", Text("001/UQ")),
        ("authorization-scope", Text("Thử nghiệm")),
    ]
}

fn process(store: &LocalStore, input: &WorkbookInput) -> Vec<ImportedRow> {
    let preview = review(input, &store.load().unwrap(), &[]);
    assert!(preview.is_ready(), "{preview:?}");
    match store.commit_excel_import(input, &preview, &[]).unwrap() {
        ImportCommit::Saved { rows, .. } => rows,
        ImportCommit::Changed(new) => panic!("unexpected preview {new:?}"),
    }
}

#[test]
fn excel_import_templates_use_current_schema_and_have_no_data() {
    for kind in ImportKind::ALL {
        let expected = schema::sheets(kind);
        let bytes = template(kind).unwrap();
        let mut generated: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(&bytes)).unwrap();
        let sheet_names: Vec<_> = expected
            .iter()
            .map(|(name, _)| *name)
            .chain(std::iter::once("Hướng dẫn"))
            .collect();
        assert_eq!(generated.sheet_names(), sheet_names);
        for (name, columns) in expected {
            let sheet = generated.worksheet_range(name).unwrap();
            assert_eq!(sheet.height(), 1);
            assert_eq!(sheet.width(), columns.len());
            for (position, column) in columns.iter().enumerate() {
                assert_eq!(sheet[(0, position)].to_string(), column.heading());
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(kind.filename());
        std::fs::write(&path, bytes).unwrap();
        assert!(read_workbook(path, kind).unwrap_err().contains("dòng 2"));
    }
}

#[test]
fn excel_import_subjects_and_individual_case_keep_identifiers_and_outcome() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let data = workbook(
        &dir,
        ImportKind::Individual,
        &[("Cá nhân", 2, &individual())],
    );
    let review_rows = review(&data, &store.load().unwrap(), &[]);
    assert!(review_rows.is_ready());
    assert!(store.load().unwrap().subjects.is_empty());
    let saved = process(&store, &data);
    assert_eq!(saved[0].code, "DT-000001");
    let ledger = store.load().unwrap();
    let SubjectProfile::Individual(person) = &ledger.subjects[0].profile else {
        panic!()
    };
    assert_eq!(person.phone, "0901234567");
    assert_eq!(person.identity_number, "001090000029");
    assert_eq!(person.birth_date.unwrap().to_string(), "1990-04-25");

    let case = workbook(
        &dir,
        ImportKind::IndividualCase,
        &[(
            schema::CASES,
            2,
            &[
                ("case-name", Text("Vụ việc nhắc nhở")),
                ("person-id", Text("001090000029")),
                ("violation-date", Text("01/12/2026")),
                ("violation-location", Text("Địa điểm thử")),
                ("unit", Text("Đơn vị thử")),
                ("outcome", Text("Áp dụng nhắc nhở")),
                ("outcome-basis", Text("Nội dung thử")),
            ],
        )],
    );
    let saved = process(&store, &case);
    let saved_case = store.case_by_code(&saved[0].code).unwrap();
    assert_eq!(saved_case.parties[0].subject_code, "DT-000001");
    assert!(matches!(
        saved_case.outcome,
        Outcome::Other {
            kind: CaseOutcomeKind::Reminder,
            ..
        }
    ));
    let old: Outcome = serde_json::from_str(r#"{"Other":{"basis":"cũ","reference":""}}"#).unwrap();
    assert!(matches!(
        old,
        Outcome::Other {
            kind: CaseOutcomeKind::NoDecision,
            ..
        }
    ));
}

#[test]
fn excel_import_numeric_identifiers_formulas_duplicates_and_row_numbers_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let mut bad = individual();
    bad[3].1 = Number(1090000029.0);
    bad[5].1 = Formula;
    let input = workbook(
        &dir,
        ImportKind::Individual,
        &[
            ("Cá nhân", 2, &bad),
            ("Cá nhân", 4, &individual()),
            ("Cá nhân", 5, &individual()),
        ],
    );
    let preview = review(&input, &store.load().unwrap(), &[]);
    assert_eq!(preview.valid_count(), 0, "{preview:?}");
    assert_eq!(
        preview.rows.iter().map(|row| row.row).collect::<Vec<_>>(),
        [2, 4, 5]
    );
    assert!(
        preview.rows[0]
            .issues
            .iter()
            .any(|issue| issue.location() == "Cá nhân!D2")
    );
    assert!(
        preview.rows[0]
            .issues
            .iter()
            .any(|issue| issue.location() == "Cá nhân!I2" && issue.message.contains("Dán giá trị"))
    );
    assert!(preview.rows[1].issues[0].message.contains("đã xuất hiện"));
    assert!(matches!(
        store.commit_excel_import(&input, &preview, &[]).unwrap(),
        ImportCommit::Changed(_)
    ));
    assert!(store.load().unwrap().subjects.is_empty());
}

#[test]
fn excel_import_organization_lookup_joins_all_fields_and_rechecks_review() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let mut additional = organization();
    additional[0].1 = Text("Tổ chức thứ hai");
    additional[2].1 = Text("001235");
    additional[3].1 = Text("001247/GCN");
    let input = workbook(
        &dir,
        ImportKind::Organization,
        &[("Tổ chức", 2, &organization()), ("Tổ chức", 3, &additional)],
    );
    let rows = process(&store, &input);
    let ledger = store.load().unwrap();
    let subject = ledger.subject(rows[0].id).unwrap();
    let SubjectProfile::Organization(org) = &subject.profile else {
        panic!()
    };
    assert_eq!(org.authorization_no, "001/UQ");
    assert_eq!(org.delegate.as_ref().unwrap().name, "Người Được Ủy Quyền");

    let case_data = |lookup: Vec<(&str, Value<'_>)>| {
        let mut fields = vec![
            ("case-name", Text("Tên vụ việc")),
            ("violation-date", Text("01/12/2026")),
            ("violation-location", Text("Địa điểm thử")),
            ("unit", Text("Đơn vị thử")),
            ("outcome", Text("Không ra quyết định xử phạt")),
            ("outcome-basis", Text("Kết quả thử")),
        ];
        fields.extend(lookup);
        workbook(
            &dir,
            ImportKind::OrganizationCase,
            &[(schema::CASES, 2, &fields)],
        )
    };

    let conflicts = case_data(vec![("enterprise-no", Text("001232"))]);
    assert!(
        review(&conflicts, &ledger, &[]).rows[0].issues[0]
            .message
            .contains("nhiều tổ chức")
    );
    let conflicts = case_data(vec![
        ("organization-id", Text("001234")),
        ("registration-no", Text("001247/GCN")),
    ]);
    assert!(
        review(&conflicts, &ledger, &[]).rows[0].issues[0]
            .message
            .contains("Không có tổ chức")
    );
    let via_identifier = case_data(vec![("organization-id", Text("001234"))]);
    assert!(review(&via_identifier, &ledger, &[]).is_ready());
    let via_certificate = case_data(vec![("registration-no", Text("001246/GCN"))]);
    assert!(review(&via_certificate, &ledger, &[]).is_ready());
    let exact = case_data(vec![
        ("enterprise-no", Text("001232")),
        ("registration-no", Text("001246/GCN")),
    ]);
    let preview = review(&exact, &ledger, &[]);
    assert_eq!(preview.rows[0].identification, "Công ty Kiểm Thử");
    let mut renamed = subject.clone();
    if let SubjectProfile::Organization(org) = &mut renamed.profile {
        org.name = "Tên mới".into();
    }
    store.save_subject(renamed).unwrap();
    let ImportCommit::Changed(updated) = store.commit_excel_import(&exact, &preview, &[]).unwrap()
    else {
        panic!("must preview a changed match");
    };
    assert_eq!(updated.rows[0].identification, "Tên mới");
    assert!(store.load().unwrap().cases.is_empty());
    let ImportCommit::Saved { rows, .. } =
        store.commit_excel_import(&exact, &updated, &[]).unwrap()
    else {
        panic!()
    };
    assert_eq!(rows[0].code, "VV-000001");
    assert!(store.commit_excel_import(&exact, &updated, &[]).is_err());
    assert_eq!(store.load().unwrap().cases.len(), 1);
}

#[test]
fn excel_import_reads_multiple_parties_and_measures() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let mut other = individual();
    other[3].1 = Text("001090000031");
    let subjects = workbook(
        &dir,
        ImportKind::Individual,
        &[("Cá nhân", 2, &individual()), ("Cá nhân", 3, &other)],
    );
    process(&store, &subjects);
    let primary = [
        ("case-name", Text("Vụ việc xử phạt")),
        ("person-id", Text("001090000029")),
        ("violation-date", Text("05/12/2026")),
        ("violation-location", Text("Địa điểm thử")),
        ("unit", Text("Đơn vị thử")),
        ("outcome", Text("Xử phạt")),
        ("decision-number", Text("001/QĐ")),
        ("decision-date", Text("06/12/2026")),
        ("decision-issuer", Text("Cơ quan thử")),
        ("decision-signer", Text("Người ký thử")),
        ("decision-title", Text("Chức vụ thử")),
        ("behavior", Text("Hành vi thử")),
        ("legal-document", Text("Văn bản thử")),
        ("legal-provision", Text("Điều thử")),
        ("sanction", Text("Phạt tiền")),
        ("fine", Number(500000.0)),
        ("reference", Text("001")),
    ];
    let input = workbook(
        &dir,
        ImportKind::IndividualCase,
        &[
            (schema::CASES, 2, &primary),
            (
                schema::PARTIES,
                2,
                &[
                    ("reference", Text("001")),
                    ("person-id", Text("001090000031")),
                ],
            ),
            (
                schema::MEASURES,
                2,
                &[
                    ("reference", Text("001")),
                    ("group", Text("Khắc phục hậu quả")),
                    ("measures", Text("Biện pháp thứ nhất")),
                ],
            ),
            (
                schema::MEASURES,
                3,
                &[
                    ("reference", Text("001")),
                    ("group", Text("Khắc phục hậu quả")),
                    ("measures", Text("Biện pháp thứ hai")),
                ],
            ),
        ],
    );
    let rows = process(&store, &input);
    let case = store.case_by_code(&rows[0].code).unwrap();
    assert_eq!(case.parties.len(), 2);
    assert_eq!(case.decision().unwrap().measures.len(), 2);
    assert_eq!(case.decision().unwrap().main.fine, Some(500000));
}

#[test]
fn excel_import_rolls_back_valid_rows_when_database_rejects_a_later_row() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let mut other = individual();
    other[3].1 = Text("001090000031");
    let input = workbook(
        &dir,
        ImportKind::Individual,
        &[("Cá nhân", 2, &individual()), ("Cá nhân", 3, &other)],
    );
    let preview = review(&input, &store.load().unwrap(), &[]);
    assert!(preview.is_ready());
    let db = rusqlite::Connection::open(store.path()).unwrap();
    db.execute_batch(
        "CREATE TRIGGER test_block_import BEFORE INSERT ON subjects
         WHEN NEW.code='DT-000002' BEGIN SELECT RAISE(ABORT, 'test rollback'); END;",
    )
    .unwrap();
    assert!(store.commit_excel_import(&input, &preview, &[]).is_err());
    assert!(store.load().unwrap().subjects.is_empty());
    db.execute_batch("DROP TRIGGER test_block_import;").unwrap();
    let rows = process(&store, &input);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].code, "DT-000001");
}

#[test]
fn excel_import_accepts_minimal_subjects_and_cases() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalStore::open(dir.path()).unwrap();
    let input = workbook(
        &dir,
        ImportKind::Individual,
        &[(
            "Cá nhân",
            2,
            &[
                ("person-name", Text("Cá nhân kiểm thử")),
                ("person-birth", Date),
                ("person-id", Text("001090123456")),
            ],
        )],
    );
    process(&store, &input);

    for key in ["enterprise-no", "organization-id", "registration-no"] {
        let input = workbook(
            &dir,
            ImportKind::Organization,
            &[(
                "Tổ chức",
                2,
                &[
                    ("organization-name", Text("Tổ chức kiểm thử")),
                    (key, Text("001234")),
                ],
            )],
        );
        process(&store, &input);
    }
    let input = workbook(
        &dir,
        ImportKind::Organization,
        &[(
            "Tổ chức",
            2,
            &[
                ("organization-name", Text("Thiếu định danh")),
                ("headquarters", Text("Địa chỉ trụ sở")),
            ],
        )],
    );
    let ledger = store.load().unwrap();
    assert_eq!(ledger.subjects.len(), 4);
    let preview = review(&input, &ledger, &[]);
    assert_eq!(preview.rows[0].issues.len(), 1);
    assert!(
        preview.rows[0].issues[0]
            .message
            .contains(ORGANIZATION_ID_REQUIREMENT)
    );

    for kind in [ImportKind::IndividualCase, ImportKind::OrganizationCase] {
        let input = workbook(
            &dir,
            kind,
            &[(schema::CASES, 2, &[("case-name", Text("Chỉ có tên"))])],
        );
        let saved = process(&store, &input);
        let case = store.case_by_code(&saved[0].code).unwrap();
        assert!(case.parties.is_empty());
        assert_eq!(case.period.start, None);
        assert_eq!(case.outcome.label(), "Chưa ghi nhận");
    }

    let input = workbook(
        &dir,
        ImportKind::IndividualCase,
        &[(
            schema::CASES,
            2,
            &[
                ("case-name", Text("Thông tin một phần")),
                ("minutes-maker", Text("Người lập")),
                ("sanction", Text("Phạt tiền")),
            ],
        )],
    );
    let saved = process(&store, &input);
    let case = store.case_by_code(&saved[0].code).unwrap();
    assert_eq!(case.minutes.unwrap().date, None);
    let Outcome::Sanctioned(decision) = case.outcome else {
        panic!("expected a decision");
    };
    assert_eq!(decision.date, None);
    assert_eq!(decision.main.kind, Some(SanctionKind::Fine));
    assert_eq!(decision.main.fine, None);
}

#[test]
fn edited_cells_replace_original_values_and_validation_in_the_import_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut row = individual();
    row[3].1 = Number(10_900_000.0);
    let mut input = workbook(&dir, ImportKind::Individual, &[("Cá nhân", 2, &row)]);
    let store = LocalStore::open(dir.path()).unwrap();
    let ledger = store.load().unwrap();
    let preview = review(&input, &ledger, &[]);
    assert!(!preview.is_ready());

    let field = |index: usize| {
        preview.rows[0].details[0].fields[index]
            .address
            .as_ref()
            .unwrap()
    };
    assert!(input.edit_cell(field(1), "31/02/2000").is_err());
    assert!(input.edit_cell(field(0), " ").is_err());
    input.edit_cell(field(3), "001090000029").unwrap();
    input.edit_cell(field(4), "25/04/2010").unwrap();
    let after = review(&input, &ledger, &[]);
    assert!(after.is_ready());
    assert!(store.load().unwrap().subjects.is_empty());
    let original = read_workbook(input.path.clone(), input.kind).unwrap();
    assert!(!review(&original, &ledger, &[]).is_ready());

    let ImportCommit::Saved { ledger, .. } =
        store.commit_excel_import(&input, &after, &[]).unwrap()
    else {
        panic!("expected edited preview to be saved");
    };
    let SubjectProfile::Individual(person) = &ledger.subjects[0].profile else {
        panic!("expected a person");
    };
    assert_eq!(person.identity_number, "001090000029");
    assert_eq!(person.identity_issued_on, parse_date("25/04/2010"));
}
