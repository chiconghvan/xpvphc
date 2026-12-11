use super::ImportKind;
use rust_xlsxwriter::{Color, DataValidation, Format, FormatAlign, Note, Workbook, XlsxError};

pub(super) const CASES: &str = "Vụ việc";
pub(super) const PARTIES: &str = "Đối tượng bổ sung";
pub(super) const MEASURES: &str = "Biện pháp";

#[derive(Debug, Clone, Copy)]
pub(super) enum CellKind {
    Text,
    Identifier,
    Date,
    Money,
    List(&'static [&'static str]),
}

#[derive(Clone, Copy)]
pub(super) struct Column {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: CellKind,
    pub required: bool,
    pub note: &'static str,
}

use crate::domain::{
    CaseOutcomeKind, GENDERS, MEASURE_GROUP_LABELS, ORGANIZATION_ID_REQUIREMENT, SANCTION_LABELS,
};
use CellKind::*;

const fn col(key: &'static str, name: &'static str, kind: CellKind) -> Column {
    Column {
        key,
        name,
        kind,
        required: false,
        note: "",
    }
}

impl Column {
    const fn required(mut self) -> Self {
        self.required = true;
        self
    }

    const fn when(mut self, note: &'static str) -> Self {
        self.note = note;
        self
    }

    pub fn heading(self) -> String {
        if self.required {
            format!("{} *", self.name)
        } else {
            self.name.to_owned()
        }
    }
}

const PERSONAL: &[Column] = &[
    col("person-name", "Họ và tên", Text).required(),
    col("person-birth", "Ngày sinh", Date).required(),
    col("person-gender", "Giới tính", List(GENDERS)),
    col("person-id", "Số CCCD", Identifier).required(),
    col("person-id-date", "Ngày cấp CCCD", Date),
    col("person-id-issuer", "Nơi cấp CCCD", Text),
    col("person-permanent", "Địa chỉ thường trú", Text),
    col("person-residential", "Địa chỉ cư trú", Text),
    col("person-phone", "Số điện thoại", Identifier),
];

const ORG: &[Column] = &[
    col("organization-name", "Tên tổ chức", Text).required(),
    col("enterprise-no", "Mã số doanh nghiệp", Identifier).when(ORGANIZATION_ID_REQUIREMENT),
    col("organization-id", "Mã định danh tổ chức", Identifier).when(ORGANIZATION_ID_REQUIREMENT),
    col("headquarters", "Địa chỉ trụ sở", Text),
    col("registration-no", "Số GCN đăng ký kinh doanh", Identifier)
        .when(ORGANIZATION_ID_REQUIREMENT),
    col("registration-date", "Ngày cấp GCN", Date),
    col("registration-issuer", "Nơi cấp GCN", Text),
    col("rep-name", "Người đại diện - Họ và tên", Text),
    col("rep-birth", "Người đại diện - Ngày sinh", Date),
    col("rep-gender", "Người đại diện - Giới tính", List(GENDERS)),
    col("rep-id", "Người đại diện - Số CCCD", Identifier),
    col("rep-id-date", "Người đại diện - Ngày cấp CCCD", Date),
    col("rep-id-issuer", "Người đại diện - Nơi cấp CCCD", Text),
    col("rep-permanent", "Người đại diện - Địa chỉ thường trú", Text),
    col("rep-residential", "Người đại diện - Địa chỉ cư trú", Text),
    col("rep-phone", "Người đại diện - Số điện thoại", Identifier),
    col("rep-title", "Người đại diện - Chức vụ", Text),
    col("delegate-name", "Người được ủy quyền - Họ và tên", Text),
    col("delegate-birth", "Người được ủy quyền - Ngày sinh", Date),
    col(
        "delegate-gender",
        "Người được ủy quyền - Giới tính",
        List(GENDERS),
    ),
    col("delegate-id", "Người được ủy quyền - Số CCCD", Identifier),
    col(
        "delegate-id-date",
        "Người được ủy quyền - Ngày cấp CCCD",
        Date,
    ),
    col(
        "delegate-id-issuer",
        "Người được ủy quyền - Nơi cấp CCCD",
        Text,
    ),
    col(
        "delegate-permanent",
        "Người được ủy quyền - Địa chỉ thường trú",
        Text,
    ),
    col(
        "delegate-residential",
        "Người được ủy quyền - Địa chỉ cư trú",
        Text,
    ),
    col(
        "delegate-phone",
        "Người được ủy quyền - Số điện thoại",
        Identifier,
    ),
    col("authorization-no", "Số văn bản ủy quyền", Identifier),
    col("authorization-scope", "Phạm vi ủy quyền", Text),
];

const LOOKUP_PERSON: &[Column] = &[col("person-id", "Số CCCD", Identifier)
    .when("Dùng CCCD của cá nhân đã có trong sổ nếu muốn liên kết.")];
const LOOKUP_ORG_NOTE: &str = "Khi liên kết tổ chức, điền ít nhất một trong ba trường. Các giá trị đã điền phải khớp cùng một tổ chức trong sổ.";
const LOOKUP_ORG: &[Column] = &[
    col("enterprise-no", "Mã số doanh nghiệp", Identifier).when(LOOKUP_ORG_NOTE),
    col("organization-id", "Mã định danh tổ chức", Identifier).when(LOOKUP_ORG_NOTE),
    col("registration-no", "Số GCN đăng ký kinh doanh", Identifier).when(LOOKUP_ORG_NOTE),
];

const LINK: Column = col("reference", "Mã tham chiếu trong tệp", Identifier);
const MINUTES_NOTE: &str = "Điền nếu có thông tin biên bản.";
const DECISION_NOTE: &str = "Dùng cho quyết định xử phạt. Nếu để trống kết quả và điền thông tin quyết định, ứng dụng ghi nhận kết quả Xử phạt.";
const FINE_NOTE: &str =
    "Dùng cho Phạt tiền. Nếu chỉ điền số tiền, ứng dụng nhận diện hình thức là Phạt tiền.";
const CASE_NAME: Column = col("case-name", "Tên vụ việc", Text).required();
const CASE_FIELDS: &[Column] = &[
    col("violation-date", "Ngày vi phạm", Date),
    col("violation-end", "Đến ngày", Date),
    col("violation-location", "Địa điểm vi phạm", Text),
    col("unit", "Cơ quan lưu hồ sơ", Text),
    col("sector", "Lĩnh vực", Text).when("Chọn tên theo danh mục Lĩnh vực xử phạt trong Cài đặt."),
    col("outcome", "Kết quả xử lý", List(CaseOutcomeKind::LABELS)).when("Nếu bỏ trống và có thông tin quyết định hoặc biện pháp, ứng dụng ghi nhận Xử phạt. Nếu các thông tin này cũng trống, kết quả là Chưa ghi nhận."),
    col("notes", "Ghi chú", Text),
    col("minutes-number", "Số biên bản", Identifier).when(MINUTES_NOTE),
    col("minutes-maker", "Người lập", Text).when(MINUTES_NOTE),
    col("minutes-date", "Ngày lập", Date).when(MINUTES_NOTE),
    col("minutes-location", "Địa điểm lập", Text).when(MINUTES_NOTE),
    col(
        "minutes-violation-location",
        "Địa điểm vi phạm ghi trên biên bản",
        Text,
    )
    .when(MINUTES_NOTE),
    col("decision-number", "Số quyết định", Identifier).when(DECISION_NOTE),
    col("decision-date", "Ngày ban hành", Date).when(DECISION_NOTE),
    col("decision-issuer", "Cơ quan ban hành", Text).when(DECISION_NOTE),
    col("decision-signer", "Người ký", Text).when(DECISION_NOTE),
    col("decision-title", "Chức vụ hoặc chức danh", Text).when(DECISION_NOTE),
    col("behavior", "Hành vi vi phạm", Text).when(DECISION_NOTE),
    col("legal-document", "Văn bản làm căn cứ", Text).when(DECISION_NOTE),
    col("legal-provision", "Điều, khoản, điểm", Text).when(DECISION_NOTE),
    col("sanction", "Hình thức xử phạt chính", List(SANCTION_LABELS)).when(DECISION_NOTE),
    col("fine", "Mức phạt chính (đồng)", Money).when(FINE_NOTE),
    col("circumstances", "Tình tiết tăng nặng hoặc giảm nhẹ", Text),
    col("outcome-basis", "Căn cứ và nội dung kết quả", Text)
        .when("Dùng để ghi nội dung kết quả ngoài quyết định xử phạt."),
    col("outcome-reference", "Số văn bản liên quan", Identifier),
    LINK.when(
        "Bắt buộc khi có đối tượng bổ sung hoặc biện pháp. Mỗi mã xác định một vụ việc trong tệp.",
    ),
];

const MEASURE_FIELDS: &[Column] = &[
    LINK.required(),
    col("group", "Nhóm biện pháp", List(MEASURE_GROUP_LABELS)).required(),
    col("measures", "Tên biện pháp", Text).when(
        "Nếu bỏ trống tên biện pháp bổ sung, ứng dụng dùng tên hình thức xử phạt bổ sung đã chọn.",
    ),
    col("extra", "Hình thức xử phạt bổ sung", List(SANCTION_LABELS)).when("Dùng cho nhóm Bổ sung."),
    col("extra-fine", "Mức phạt bổ sung (đồng)", Money).when(FINE_NOTE),
    col("prevention-reason", "Lý do áp dụng", Text),
    col("prevention-date", "Ngày áp dụng", Date),
];

pub(super) fn sheets(kind: ImportKind) -> Vec<(&'static str, Vec<Column>)> {
    match kind {
        ImportKind::Individual => vec![("Cá nhân", PERSONAL.to_vec())],
        ImportKind::Organization => vec![("Tổ chức", ORG.to_vec())],
        ImportKind::IndividualCase | ImportKind::OrganizationCase => {
            let lookup = if kind == ImportKind::IndividualCase {
                LOOKUP_PERSON
            } else {
                LOOKUP_ORG
            };
            let main = [CASE_NAME]
                .into_iter()
                .chain(lookup.iter().copied())
                .chain(CASE_FIELDS.iter().copied())
                .collect();
            let parties = [LINK.required()]
                .into_iter()
                .chain(lookup.iter().copied().map(|column| {
                    if kind == ImportKind::IndividualCase {
                        column.required()
                    } else {
                        column
                    }
                }))
                .collect();
            vec![
                (CASES, main),
                (PARTIES, parties),
                (MEASURES, MEASURE_FIELDS.to_vec()),
            ]
        }
    }
}

pub fn template(kind: ImportKind) -> Result<Vec<u8>, XlsxError> {
    let mut workbook = Workbook::new();
    let normal = Format::new()
        .set_bold()
        .set_background_color(0xE9EDF3)
        .set_text_wrap()
        .set_align(FormatAlign::VerticalCenter);
    let required = normal
        .clone()
        .set_background_color(0xA9212D)
        .set_font_color(Color::White);
    let text = Format::new().set_num_format("@");
    let date = Format::new().set_num_format("dd/mm/yyyy");
    let money = Format::new().set_num_format("#,##0");
    let definitions = sheets(kind);
    for (name, columns) in &definitions {
        let sheet = workbook.add_worksheet().set_name(*name)?;
        sheet.set_freeze_panes(1, 0)?.set_row_height(0, 34)?;
        sheet
            .set_landscape()
            .set_print_fit_to_pages(1, 0)
            .set_repeat_rows(0, 0)?;
        for (index, column) in columns.iter().enumerate() {
            let index = index as u16;
            let heading = column.heading();
            sheet.write_string_with_format(
                0,
                index,
                &heading,
                if column.required { &required } else { &normal },
            )?;
            let width = (heading.chars().count() as f64 + 4.0).clamp(19.0, 38.0);
            sheet.set_column_width(index, width)?;
            match column.kind {
                Identifier => {
                    sheet.set_column_format(index, &text)?;
                }
                Date => {
                    sheet.set_column_format(index, &date)?;
                }
                Money => {
                    sheet.set_column_format(index, &money)?;
                }
                List(values) => {
                    let validation = DataValidation::new().allow_list_strings(values)?;
                    sheet.add_data_validation(1, index, 1_048_575, index, &validation)?;
                }
                Text => {}
            }
            if !column.note.is_empty() {
                sheet.insert_note(0, index, &Note::new(column.note))?;
            }
        }
    }
    let guide = workbook.add_worksheet().set_name("Hướng dẫn")?;
    guide.set_landscape().set_print_fit_to_pages(1, 0);
    let wrap = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    for (index, width) in [24, 46, 23, 32, 78].into_iter().enumerate() {
        guide.set_column_width(index as u16, width)?;
    }
    let mut instructions = vec![
        "Giữ nguyên tiêu đề ở dòng 1. Điền dữ liệu từ dòng 2. Dấu * trên nền đỏ đánh dấu cột bắt buộc trong sheet tương ứng.",
        "Dùng giá trị hiển thị trong danh sách chọn, giữ nguyên dấu tiếng Việt và khoảng trắng giữa các từ. Dán giá trị nếu dữ liệu nguồn là công thức.",
    ];
    if kind.is_case() {
        instructions.extend([
            "Mỗi dòng trong sheet Vụ việc là một vụ việc. Chỉ cần Tên vụ việc. Các sheet Đối tượng bổ sung và Biện pháp có thể để trống.",
            "Nếu liên kết đối tượng, hồ sơ đối tượng phải có trong sổ. Nếu thêm dòng ở sheet phụ, điền mã tham chiếu trùng với mã của vụ việc tương ứng.",
        ]);
    }
    if kind == ImportKind::Organization {
        instructions.push(ORGANIZATION_ID_REQUIREMENT);
    }
    guide.merge_range(0, 0, 0, 4, "Hướng dẫn nhập Excel", &normal)?;
    guide.set_row_height(0, 25)?;
    for (index, message) in instructions.iter().enumerate() {
        let row = index as u32 + 1;
        guide.merge_range(row, 0, row, 4, message, &wrap)?;
        guide.set_row_height(row, 26)?;
    }
    let header = instructions.len() as u32 + 2;
    guide
        .set_freeze_panes(header + 1, 0)?
        .set_repeat_rows(header, header)?;
    for (index, label) in [
        "Sheet",
        "Cột",
        "Kiểu dữ liệu",
        "Ví dụ",
        "Quy tắc và giá trị chấp nhận",
    ]
    .into_iter()
    .enumerate()
    {
        guide.write_string_with_format(header, index as u16, label, &normal)?;
    }
    let mut row = header + 1;
    for (name, columns) in definitions {
        for column in columns {
            let (kind, example, rule) = guidance(column);
            let mut lines = Vec::new();
            if column.required {
                lines.push("Bắt buộc.".into());
            }
            if !rule.is_empty() {
                lines.push(rule);
            }
            if !column.note.is_empty() {
                lines.push(column.note.into());
            }
            let rule = if lines.is_empty() {
                "Có thể để trống.".into()
            } else {
                lines.join("\n")
            };
            let height = rule
                .lines()
                .map(|line| line.chars().count().div_ceil(69).max(1))
                .sum::<usize>();
            guide.set_row_height(row, ((height + 1).max(3) * 17 + 4) as f64)?;
            for (index, value) in [name, column.name, kind, example, &rule]
                .into_iter()
                .enumerate()
            {
                guide.write_string_with_format(row, index as u16, value, &wrap)?;
            }
            row += 1;
        }
    }
    workbook.save_to_buffer()
}

fn guidance(column: Column) -> (&'static str, &'static str, String) {
    match column.kind {
        Date => (
            "Ngày",
            "10/12/2026",
            "Dùng ô ngày trong Excel hoặc nhập dd/mm/yyyy. Cũng chấp nhận yyyy-mm-dd.".into(),
        ),
        Money => (
            "Số nguyên dương",
            "500000",
            "Đơn vị là đồng. Nhập số nguyên từ 1 đến 999999999999, không thêm ký hiệu tiền tệ."
                .into(),
        ),
        List(values) => (
            "Danh sách chọn",
            if column.key == "sanction" || column.key == "extra" {
                "Phạt tiền"
            } else {
                values[0]
            },
            format!(
                "Nhập đúng một trong các giá trị dưới đây\n{}",
                values.join("\n")
            ),
        ),
        Identifier => {
            let example = match column.key {
                "person-id" | "rep-id" | "delegate-id" => "001090000099",
                "person-phone" | "rep-phone" | "delegate-phone" => "0901234567",
                "enterprise-no" => "0123456789",
                "organization-id" => "ORG-001",
                "registration-no" => "001/GCN",
                "reference" => "VV001",
                "minutes-number" => "001/BB-VPHC",
                "decision-number" => "002/QĐ-XPHC",
                "authorization-no" => "003/UQ",
                _ => "004/CV",
            };
            (
                "Văn bản",
                example,
                if matches!(column.key, "person-id" | "rep-id" | "delegate-id") {
                    "Nhập đủ 12 chữ số dưới dạng văn bản để giữ số 0 ở đầu.".into()
                } else {
                    "Giữ ô ở định dạng Văn bản để Excel giữ nguyên số 0 ở đầu và ký hiệu.".into()
                },
            )
        }
        Text => {
            let example = match column.key {
                "person-name" | "rep-name" | "delegate-name" | "minutes-maker"
                | "decision-signer" => "Nguyễn Văn An",
                "organization-name" => "Công ty TNHH Minh An",
                "case-name" => "Kiểm tra việc chấp hành quy định",
                "unit" | "decision-issuer" => "Đơn vị A",
                "person-id-issuer"
                | "rep-id-issuer"
                | "delegate-id-issuer"
                | "registration-issuer" => "Cơ quan cấp A",
                "person-permanent"
                | "person-residential"
                | "rep-permanent"
                | "rep-residential"
                | "delegate-permanent"
                | "delegate-residential"
                | "headquarters"
                | "violation-location"
                | "minutes-location"
                | "minutes-violation-location" => "12 đường Hoa Mai, phường A",
                "rep-title" | "decision-title" => "Giám đốc",
                "authorization-scope" => "Làm việc với cơ quan xử lý",
                "sector" => "Môi trường",
                "behavior" => "Mô tả hành vi ghi trong hồ sơ",
                "legal-document" => "Văn bản A",
                "legal-provision" => "Điểm a khoản 1 Điều 5",
                "circumstances" => "Tự nguyện khắc phục hậu quả",
                "outcome-basis" => "Nội dung kết quả ghi trong hồ sơ",
                "measures" => "Khôi phục tình trạng ban đầu",
                "prevention-reason" => "Bảo đảm việc xác minh",
                _ => "Thông tin bổ sung trong hồ sơ",
            };
            ("Văn bản", example, String::new())
        }
    }
}
