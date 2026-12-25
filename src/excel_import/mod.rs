mod schema;
mod validation;

use crate::domain::{Case, Id, Ledger, Subject, parse_date};
use calamine::{Data, DataType, Reader, Xlsx, open_workbook_from_rs};
use schema::{CellKind, Column};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

pub use schema::template;
pub use validation::review;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Individual,
    Organization,
    IndividualCase,
    OrganizationCase,
}

impl ImportKind {
    pub const ALL: [Self; 4] = [
        Self::Individual,
        Self::Organization,
        Self::IndividualCase,
        Self::OrganizationCase,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Individual => "Đối tượng - Cá nhân",
            Self::Organization => "Đối tượng - Tổ chức",
            Self::IndividualCase => "Vụ việc - Cá nhân",
            Self::OrganizationCase => "Vụ việc - Tổ chức",
        }
    }

    pub const fn filename(self) -> &'static str {
        match self {
            Self::Individual => "Mau_nhap_doi_tuong_ca_nhan.xlsx",
            Self::Organization => "Mau_nhap_doi_tuong_to_chuc.xlsx",
            Self::IndividualCase => "Mau_nhap_vu_viec_ca_nhan.xlsx",
            Self::OrganizationCase => "Mau_nhap_vu_viec_to_chuc.xlsx",
        }
    }

    pub const fn is_case(self) -> bool {
        matches!(self, Self::IndividualCase | Self::OrganizationCase)
    }

    pub const fn is_individual(self) -> bool {
        matches!(self, Self::Individual | Self::IndividualCase)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub sheet: &'static str,
    pub row: u32,
    pub column: String,
    pub message: String,
}

impl Issue {
    pub fn location(&self) -> String {
        format!("{}!{}{}", self.sheet, self.column, self.row)
    }
}

#[derive(Debug, Clone)]
pub struct WorkbookInput {
    pub kind: ImportKind,
    pub path: PathBuf,
    sheets: Vec<SheetInput>,
}

#[derive(Debug, Clone)]
struct SheetInput {
    name: &'static str,
    rows: Vec<InputRow>,
}

#[derive(Debug, Clone)]
struct InputRow {
    sheet: &'static str,
    row: u32,
    ids: [Id; 3],
    fields: Vec<InputField>,
    issues: Vec<Issue>,
}

#[derive(Debug, Clone)]
struct InputField {
    key: &'static str,
    kind: CellKind,
    required: bool,
    name: &'static str,
    column: String,
    value: String,
}

impl InputRow {
    fn value(&self, key: &str) -> &str {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map_or("", |field| field.value.as_str())
    }

    fn text(&self, key: &str) -> String {
        self.value(key).to_owned()
    }

    fn has(&self, key: &str) -> bool {
        !self.value(key).is_empty()
    }

    fn date(&self, key: &str) -> Option<chrono::NaiveDate> {
        parse_date(self.value(key))
    }

    fn issue(&self, key: &str, message: impl Into<String>) -> Issue {
        let field = self.fields.iter().find(|field| field.key == key);
        let message = message.into();
        Issue {
            sheet: self.sheet,
            row: self.row,
            column: field.map_or_else(|| "A".to_owned(), |field| field.column.clone()),
            message: field.map_or_else(
                || message.clone(),
                |field| format!("{} · {message}", field.name),
            ),
        }
    }

    fn details(&self) -> Vec<DetailField> {
        self.details_matching(|_| true)
    }

    fn details_matching(&self, include: impl Fn(&str) -> bool) -> Vec<DetailField> {
        self.fields
            .iter()
            .filter(|field| include(field.key))
            .map(|field| {
                let value = match field.kind {
                    CellKind::Date => parse_date(&field.value)
                        .map_or_else(|| field.value.clone(), crate::domain::format_date),
                    CellKind::Money => crate::domain::parse_money(&field.value)
                        .map_or_else(|| field.value.clone(), crate::domain::money),
                    _ => field.value.clone(),
                };
                DetailField {
                    address: Some(CellAddress {
                        sheet: self.sheet,
                        row: self.row,
                        column: field.column.clone(),
                    }),
                    name: field.name.to_owned(),
                    value,
                    is_money: matches!(field.kind, CellKind::Money),
                    options: match field.kind {
                        CellKind::List(options) => options,
                        _ => &[],
                    },
                }
            })
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImportRecord {
    Subject(Box<Subject>),
    Case(Box<Case>),
}

#[derive(Debug)]
pub struct ReviewRow {
    pub id: Id,
    pub row: u32,
    pub name: String,
    pub identification: String,
    pub date: String,
    pub outcome: String,
    pub details: Vec<DetailGroup>,
    pub issues: Vec<Issue>,
    pub(crate) record: Option<ImportRecord>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DetailTab {
    #[default]
    Overview,
    Minutes,
    Outcome,
    Measures,
}

impl DetailTab {
    pub const ALL: [Self; 4] = [Self::Overview, Self::Minutes, Self::Outcome, Self::Measures];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Thông tin",
            Self::Minutes => "Biên bản",
            Self::Outcome => "Kết quả",
            Self::Measures => "Biện pháp",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DetailGroup {
    pub id: Id,
    pub tab: DetailTab,
    pub title: String,
    pub fields: Vec<DetailField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellAddress {
    pub sheet: &'static str,
    pub row: u32,
    pub column: String,
}

impl CellAddress {
    pub fn location(&self) -> String {
        format!("{}!{}{}", self.sheet, self.column, self.row)
    }

    pub(crate) fn matches(&self, issue: &Issue) -> bool {
        self.sheet == issue.sheet && self.row == issue.row && self.column == issue.column
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DetailField {
    pub address: Option<CellAddress>,
    pub name: String,
    pub value: String,
    pub is_money: bool,
    pub options: &'static [&'static str],
}

impl DetailField {
    fn read_only(name: &str, value: String) -> Self {
        Self {
            address: None,
            name: name.into(),
            value,
            is_money: false,
            options: &[],
        }
    }
}

impl WorkbookInput {
    pub(crate) fn edit_cell(
        &mut self,
        address: &CellAddress,
        value: &str,
    ) -> Result<(), &'static str> {
        let missing = "Ô này không còn trong bản rà soát.";
        let row = self
            .sheets
            .iter_mut()
            .find(|sheet| sheet.name == address.sheet)
            .and_then(|sheet| sheet.rows.iter_mut().find(|row| row.row == address.row))
            .ok_or(missing)?;
        let field = row
            .fields
            .iter_mut()
            .find(|field| field.column == address.column)
            .ok_or(missing)?;
        let column = Column {
            key: field.key,
            name: field.name,
            kind: field.kind,
            required: field.required,
            note: "",
        };
        let value = value.trim();
        let data = if value.is_empty() {
            Data::Empty
        } else {
            Data::String(value.into())
        };
        field.value = cell_value(&data, column)?;
        row.issues.retain(|issue| !address.matches(issue));
        Ok(())
    }
}

#[derive(Debug)]
pub struct Review {
    pub rows: Vec<ReviewRow>,
    pub unlinked_issues: Vec<Issue>,
}

impl Review {
    pub fn valid_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.issues.is_empty() && row.record.is_some())
            .count()
    }

    pub fn is_ready(&self) -> bool {
        !self.rows.is_empty()
            && self.unlinked_issues.is_empty()
            && self.valid_count() == self.rows.len()
    }

    pub(crate) fn same_records(&self, other: &Self) -> bool {
        self.is_ready()
            && other.is_ready()
            && self
                .rows
                .iter()
                .map(|row| &row.record)
                .eq(other.rows.iter().map(|row| &row.record))
            && self
                .rows
                .iter()
                .map(|row| &row.details)
                .eq(other.rows.iter().map(|row| &row.details))
    }
}

pub enum ImportCommit {
    Changed(Review),
    Saved {
        ledger: Ledger,
        rows: Vec<ImportedRow>,
    },
}

#[derive(Debug)]
pub struct ImportedRow {
    pub id: Id,
    pub row: u32,
    pub code: String,
    pub name: String,
}

const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DATA_ROWS: usize = 20_000;

pub fn read_workbook(path: PathBuf, kind: ImportKind) -> Result<WorkbookInput, String> {
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err("Chọn một tệp Excel có đuôi .xlsx.".into());
    }
    let file = File::open(&path).map_err(|_| "Không mở được tệp Excel.")?;
    let size = file
        .metadata()
        .map_err(|_| "Không đọc được thông tin tệp Excel.")?
        .len();
    if !(1..=MAX_FILE_BYTES).contains(&size) {
        return Err("Chọn tệp Excel có dung lượng từ 1 byte đến 32 MB.".into());
    }
    let mut workbook: Xlsx<_> = open_workbook_from_rs(BufReader::new(file))
        .map_err(|_| "Tệp Excel không hợp lệ hoặc không đọc được.")?;
    let mut sheets = Vec::new();
    for (index, (name, columns)) in schema::sheets(kind).into_iter().enumerate() {
        if !workbook.sheet_names().iter().any(|sheet| sheet == name) {
            if index > 0 {
                continue;
            }
            return Err(format!(
                "Thiếu sheet «{name}». Dùng mẫu của loại nhập đã chọn."
            ));
        }
        sheets.push(read_sheet(&mut workbook, name, &columns)?);
    }
    if sheets[0].rows.is_empty() {
        return Err("Tệp chưa có dữ liệu. Bắt đầu điền từ dòng 2.".into());
    }
    Ok(WorkbookInput { kind, path, sheets })
}

fn read_sheet(
    workbook: &mut Xlsx<BufReader<File>>,
    name: &'static str,
    columns: &[Column],
) -> Result<SheetInput, String> {
    let read_error = || format!("Không đọc được dữ liệu trong sheet «{name}».");
    let mut formulas = BTreeMap::new();
    let mut reader = workbook
        .worksheet_cells_reader(name)
        .map_err(|_| read_error())?;
    while let Some(cell) = reader.next_formula().map_err(|_| read_error())? {
        if cell.get_value().is_empty() {
            continue;
        }
        formulas.insert(cell.get_position(), ());
        if formulas.len() > MAX_DATA_ROWS {
            return Err(format!(
                "Sheet «{name}» có quá nhiều ô chứa công thức. Hãy dán dưới dạng giá trị."
            ));
        }
    }

    drop(reader);
    let mut cells = BTreeMap::<u32, HashMap<u32, Data>>::new();
    let mut reader = workbook
        .worksheet_cells_reader(name)
        .map_err(|_| read_error())?;
    while let Some(cell) = reader.next_cell().map_err(|_| read_error())? {
        let (row, column) = cell.get_position();
        let value = Data::from(cell.get_value().clone());
        if value.is_empty()
            || value
                .as_string()
                .is_some_and(|value| value.trim().is_empty())
        {
            continue;
        }
        if column >= columns.len() as u32 {
            return Err(format!(
                "{name}!{}{} nằm ngoài các cột của mẫu.",
                column_name(column),
                row + 1
            ));
        }
        cells.entry(row).or_default().insert(column, value);
        if cells.len() > MAX_DATA_ROWS + 1 {
            return Err(format!(
                "Sheet «{name}» vượt giới hạn {MAX_DATA_ROWS} dòng dữ liệu."
            ));
        }
    }
    for &(row, column) in formulas.keys() {
        if row == 0 || column >= columns.len() as u32 {
            return Err(format!(
                "{name}!{}{} phải là văn bản hoặc giá trị, không dùng công thức.",
                column_name(column),
                row + 1
            ));
        }
        cells.entry(row).or_default();
    }
    if cells.len() > MAX_DATA_ROWS + 1 {
        return Err(format!(
            "Sheet «{name}» vượt giới hạn {MAX_DATA_ROWS} dòng dữ liệu."
        ));
    }
    let mut header = cells.remove(&0).unwrap_or_default();
    let mut mapping = Vec::with_capacity(columns.len());
    for column in columns {
        let positions: Vec<u32> = header
            .iter()
            .filter_map(|(&index, value)| match value {
                Data::String(text)
                    if text.trim().trim_end_matches('*').trim_end() == column.name =>
                {
                    Some(index)
                }
                _ => None,
            })
            .collect();
        match positions.as_slice() {
            [index] => {
                mapping.push((*index, *column));
                header.remove(index);
            }
            [] => {
                return Err(format!(
                    "{name}!1 thiếu cột «{}». Dùng mẫu của loại nhập đã chọn.",
                    column.name
                ));
            }
            _ => return Err(format!("{name}!1 có nhiều cột «{}».", column.name)),
        }
    }

    let rows = cells
        .into_iter()
        .map(|(row, mut values)| {
            let mut input = InputRow {
                sheet: name,
                row: row + 1,
                ids: std::array::from_fn(|_| Id::new_v4()),
                fields: Vec::with_capacity(mapping.len()),
                issues: Vec::new(),
            };
            for &(index, column) in &mapping {
                let raw = values.remove(&index).unwrap_or_default();
                let parsed = if formulas.contains_key(&(row, index)) {
                    Err("Dán giá trị vào ô này trước khi nhập.")
                } else {
                    cell_value(&raw, column)
                };
                let value = parsed.as_ref().cloned().unwrap_or_else(|_| raw.to_string());
                input.fields.push(InputField {
                    key: column.key,
                    kind: column.kind,
                    required: column.required,
                    name: column.name,
                    column: column_name(index),
                    value,
                });
                if let Err(message) = parsed {
                    input.issues.push(input.issue(column.key, message));
                }
            }
            input
        })
        .collect();
    Ok(SheetInput { name, rows })
}

fn cell_value(data: &Data, column: Column) -> Result<String, &'static str> {
    if data.is_empty() {
        return if column.required {
            Err("Cần nhập giá trị.")
        } else {
            Ok(String::new())
        };
    }
    let text = match data {
        Data::String(text) => text.trim().to_owned(),
        Data::Int(_) | Data::Float(_) if matches!(column.kind, CellKind::Identifier) => {
            return Err("Định dạng ô là Văn bản và nhập lại giá trị gốc để giữ đủ chữ số.");
        }
        Data::DateTime(_) | Data::DateTimeIso(_) if matches!(column.kind, CellKind::Date) => data
            .as_date()
            .and_then(|date| parse_date(&date.to_string()))
            .map(|date| date.to_string())
            .ok_or("Nhập một ngày hợp lệ theo dd/mm/yyyy.")?,
        Data::Int(_) | Data::Float(_)
            if matches!(column.kind, CellKind::Money | CellKind::Text) =>
        {
            data.to_string()
        }
        _ => return Err("Kiểu dữ liệu không phù hợp với cột."),
    };
    match column.kind {
        CellKind::Date => parse_date(&text)
            .map(|date| date.to_string())
            .ok_or("Nhập một ngày hợp lệ theo dd/mm/yyyy."),
        CellKind::Money => (match data {
            Data::Float(value) if value.fract() != 0. => None,
            _ => crate::domain::parse_money(&text),
        })
        .filter(|amount| (1..=999_999_999_999).contains(amount))
        .map(|amount| amount.to_string())
        .ok_or("Nhập số tiền nguyên dương bằng đồng."),
        CellKind::List(options) if !options.contains(&text.as_str()) => {
            Err("Chọn một giá trị trong danh sách của mẫu.")
        }
        _ => Ok(text),
    }
}

fn column_name(mut index: u32) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push((b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    letters.into_iter().rev().collect()
}

pub fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn append_records(
    review: Review,
    ledger: &mut Ledger,
    mut insert: impl FnMut(&ImportRecord) -> crate::store::Result<()>,
) -> crate::store::Result<Vec<ImportedRow>> {
    let mut rows = Vec::with_capacity(review.rows.len());
    let mut subject_number = next_number(&ledger.next_subject_code());
    let mut case_number = next_number(&ledger.next_case_code());
    for row in review.rows {
        let mut record = row.record.expect("review must be ready");
        let summary = match &mut record {
            ImportRecord::Subject(subject) => {
                subject.code = format!("DT-{subject_number:06}");
                subject_number += 1;
                ImportedRow {
                    id: subject.id,
                    row: row.row,
                    code: subject.code.clone(),
                    name: subject.name().to_owned(),
                }
            }
            ImportRecord::Case(case) => {
                case.code = format!("VV-{case_number:06}");
                case_number += 1;
                ImportedRow {
                    id: case.id,
                    row: row.row,
                    code: case.code.clone(),
                    name: case.name.clone(),
                }
            }
        };
        insert(&record)?;
        match record {
            ImportRecord::Subject(subject) => ledger.subjects.push(*subject),
            ImportRecord::Case(case) => ledger.cases.push(*case),
        }
        rows.push(summary);
    }
    Ok(rows)
}

fn next_number(code: &str) -> u64 {
    code[3..].parse().expect("generated business code")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[test]
fn money_cells_accept_grouped_text_and_reject_fractional_numbers() {
    let column = Column {
        key: "fine",
        name: "Mức phạt",
        kind: CellKind::Money,
        required: true,
        note: "",
    };
    assert_eq!(
        cell_value(&Data::String("1.250.000".into()), column),
        Ok("1250000".into())
    );
    assert_eq!(
        cell_value(&Data::Float(1_250_000.), column),
        Ok("1250000".into())
    );
    assert!(cell_value(&Data::Float(1.125), column).is_err());
    assert!(cell_value(&Data::String("12.50".into()), column).is_err());
}
