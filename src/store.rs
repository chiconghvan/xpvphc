use crate::document_import::{
    ApprovedImport, ApprovedParty, apply_case_fields, profile_identities,
};
use crate::domain::{
    Attachment, Case, DEFAULT_DOCUMENT_BOOK_ID, DocumentBook, FieldError, Id, Ledger,
    NumberedDocument, NumberedDocumentKind, Subject, SubjectSnapshot, validate_case,
    validate_subject,
};
use chrono::NaiveDate;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Hồ sơ không còn trong sổ.")]
    NotFound,
    #[error("Chỉ có thể xóa vĩnh viễn vụ việc trong Thùng rác.")]
    CaseNotTrashed,
    #[error("Còn văn bản đã cấp số liên kết với vụ việc.")]
    CaseHasNumberedDocuments,
    #[error("Chỉ có thể xóa sổ thường chưa có văn bản đã cấp.")]
    DocumentBookInUse,

    #[error("Kiểm tra các trường bắt buộc.")]
    Invalid(Vec<FieldError>),
    #[error("Không mở hoặc ghi được tệp.")]
    Io(#[from] std::io::Error),
    #[error("Không đọc hoặc ghi được cơ sở dữ liệu.")]
    Database(#[from] rusqlite::Error),
    #[error("Tệp được chọn không phải cơ sở dữ liệu Quản lý XP VPHC hợp lệ.")]
    NotAppDatabase,
    #[error("Đã có đối tượng sử dụng CCCD này.")]
    DuplicateIdentity,
    #[error("Không đọc được nội dung hồ sơ.")]
    Encoding(#[from] serde_json::Error),
    #[error("Tệp tài liệu cần dung lượng từ 1 byte đến 32 MB.")]
    AttachmentSize,
    #[error("Nhập tên sổ văn bản.")]
    InvalidDocumentBookName,
    #[error("Tên sổ văn bản này đã được sử dụng.")]
    DuplicateDocumentBookName,
    #[error("Kho dữ liệu đã đạt giới hạn 999 sổ văn bản.")]
    DocumentBookLimit,
    #[error("Sổ văn bản không còn trong kho dữ liệu.")]
    DocumentBookNotFound,
    #[error("Số văn bản này đã được sử dụng trong sổ.")]
    DuplicateDocumentNumber,
    #[error("Nhập số nguyên dương, trích yếu và số phụ là một chữ cái tiếng Anh.")]
    InvalidDocument,
    #[error("Chọn loại văn bản.")]
    MissingDocumentKind,
    #[error("Tệp đã thay đổi kể từ khi đọc. Hãy chọn lại tệp để duyệt thông tin.")]
    ImportSourceChanged,
    #[error("{0}")]
    ImportConflict(&'static str),
}

pub type Result<T> = std::result::Result<T, StoreError>;

const DOCUMENT_BOOK_LIMIT: i64 = 999;

/// One local SQLite database for the single-user desktop app.
#[derive(Debug, Clone)]
pub struct LocalStore {
    path: PathBuf,
}

impl LocalStore {
    pub fn open(directory: &Path) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join("quan-ly-xp-vphc.sqlite3");
        let mut db = open(&path)?;
        db.execute_batch("PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS subjects (id TEXT PRIMARY KEY, code TEXT NOT NULL DEFAULT '', identity_number TEXT NOT NULL DEFAULT '', payload TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS cases (id TEXT PRIMARY KEY, code TEXT NOT NULL DEFAULT '', payload TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS attachments (id TEXT PRIMARY KEY, case_id TEXT NOT NULL, payload BLOB NOT NULL, relative_path TEXT NOT NULL DEFAULT '');
            CREATE TABLE IF NOT EXISTS numbered_documents (id TEXT PRIMARY KEY, case_id TEXT NOT NULL, number INTEGER NOT NULL, suffix TEXT NOT NULL DEFAULT '', issue_date TEXT NOT NULL, summary TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '', file_name TEXT NOT NULL, relative_path TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS subject_attachments (id TEXT PRIMARY KEY, subject_id TEXT NOT NULL, name TEXT NOT NULL, relative_path TEXT NOT NULL);")?;
        ensure_column(&db, "cases", "name")?;
        ensure_column(&db, "cases", "trashed")?;
        ensure_column(&db, "attachments", "relative_path")?;
        migrate_document_books(&mut db)?;
        migrate_numbered_document_metadata(&mut db)?;
        migrate_business_codes(&mut db)?;
        create_case_cleanup_queue(&db)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Open an existing app database without creating or initializing it.
    pub fn open_file(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(StoreError::NotAppDatabase);
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| StoreError::NotAppDatabase)?;
        connection.execute_batch("CREATE TABLE IF NOT EXISTS numbered_documents (id TEXT PRIMARY KEY, case_id TEXT NOT NULL, number INTEGER NOT NULL, suffix TEXT NOT NULL DEFAULT '', issue_date TEXT NOT NULL, summary TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '', file_name TEXT NOT NULL, relative_path TEXT NOT NULL); CREATE TABLE IF NOT EXISTS subject_attachments (id TEXT PRIMARY KEY, subject_id TEXT NOT NULL, name TEXT NOT NULL, relative_path TEXT NOT NULL);")
            .map_err(|_| StoreError::NotAppDatabase)?;
        ensure_column(&connection, "cases", "name").map_err(|_| StoreError::NotAppDatabase)?;
        ensure_column(&connection, "cases", "trashed").map_err(|_| StoreError::NotAppDatabase)?;
        ensure_column(&connection, "attachments", "relative_path")
            .map_err(|_| StoreError::NotAppDatabase)?;
        let integrity: String = connection
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(|_| StoreError::NotAppDatabase)?;
        if integrity != "ok" {
            return Err(StoreError::NotAppDatabase);
        }
        for (table, expected) in [
            ("subjects", &["id", "payload"][..]),
            ("cases", &["id", "payload"][..]),
            (
                "attachments",
                &["id", "case_id", "payload", "relative_path"][..],
            ),
            (
                "numbered_documents",
                &[
                    "id",
                    "case_id",
                    "number",
                    "suffix",
                    "issue_date",
                    "summary",
                    "notes",
                    "file_name",
                    "relative_path",
                ][..],
            ),
            (
                "subject_attachments",
                &["id", "subject_id", "name", "relative_path"][..],
            ),
        ] {
            let sql = format!("SELECT {} FROM {table} LIMIT 0", expected.join(","));
            connection
                .prepare(&sql)
                .map_err(|_| StoreError::NotAppDatabase)?;
        }
        drop(connection);
        let mut connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|_| StoreError::NotAppDatabase)?;
        migrate_document_books(&mut connection)?;
        migrate_numbered_document_metadata(&mut connection)?;
        migrate_business_codes(&mut connection)?;
        create_case_cleanup_queue(&connection)?;
        drop(connection);
        let store = Self {
            path: path.to_path_buf(),
        };
        store.load().map_err(|error| match error {
            StoreError::Database(_) | StoreError::Encoding(_) => StoreError::NotAppDatabase,
            error => error,
        })?;
        Ok(store)
    }

    pub fn copy_to_directory(&self, directory: &Path) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join("quan-ly-xp-vphc.sqlite3");
        open(&self.path)?.backup("main", &path, None)?;
        if let Some(source_root) = self.path.parent() {
            for folder in ["vu-viec", "doi-tuong"] {
                let source = source_root.join(folder);
                if source.exists() {
                    copy_directory(&source, &directory.join(folder))?;
                }
            }
        }
        Ok(Self { path })
    }

    pub fn load(&self) -> Result<Ledger> {
        let db = open(&self.path)?;
        load_ledger(&db)
    }

    pub fn commit_excel_import(
        &self,
        input: &crate::excel_import::WorkbookInput,
        approved: &crate::excel_import::Review,
        sectors: &[String],
    ) -> Result<crate::excel_import::ImportCommit> {
        use crate::excel_import::{ImportCommit, ImportRecord, append_records, review};
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut ledger = load_ledger(&tx)?;
        let current = review(input, &ledger, sectors);
        if !current.same_records(approved) {
            return Ok(ImportCommit::Changed(current));
        }
        let rows = append_records(current, &mut ledger, |record| match record {
            ImportRecord::Subject(subject) => insert_subject(&tx, subject, false),
            ImportRecord::Case(case) => insert_case(&tx, case, false),
        })?;
        let ledger = load_ledger(&tx)?;
        tx.commit()?;
        Ok(ImportCommit::Saved { ledger, rows })
    }

    pub fn subject_by_code(&self, code: &str) -> Result<Subject> {
        let payload = open(&self.path)?.query_row(
            "SELECT payload FROM subjects WHERE code=?1",
            [code],
            |row| row.get::<_, String>(0),
        )?;
        Ok(serde_json::from_str(&payload)?)
    }

    pub fn case_by_code(&self, code: &str) -> Result<Case> {
        let payload = open(&self.path)?.query_row(
            "SELECT payload FROM cases WHERE code=?1",
            [code],
            |row| row.get::<_, String>(0),
        )?;
        Ok(serde_json::from_str(&payload)?)
    }

    pub fn save_subject(&self, subject: Subject) -> Result<Subject> {
        validate_subject(&subject).map_err(StoreError::Invalid)?;
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let identity_number = subject_identity(&subject);
        if !identity_number.is_empty() {
            let duplicate: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM subjects WHERE identity_number=?1 AND id<>?2)",
                params![identity_number, subject.id.to_string()],
                |row| row.get(0),
            )?;
            if duplicate {
                return Err(StoreError::DuplicateIdentity);
            }
        }
        insert_subject(&tx, &subject, true)?;
        tx.commit()?;
        Ok(subject)
    }

    pub fn save_case(&self, mut case: Case, ledger: &Ledger) -> Result<Case> {
        validate_case(&case, ledger).map_err(StoreError::Invalid)?;
        case.parties = case
            .parties
            .iter()
            .map(|snapshot| {
                ledger
                    .subject_by_code(&snapshot.subject_code)
                    .filter(|subject| subject.id == snapshot.id)
                    .or_else(|| ledger.subject(snapshot.id))
                    .map(SubjectSnapshot::from)
                    .ok_or(StoreError::NotFound)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(payload) = tx
            .query_row(
                "SELECT payload FROM cases WHERE id=?1",
                [case.id.to_string()],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            // The file commands own attachments. An older form must not restore deleted files.
            case.attachments = serde_json::from_str::<Case>(&payload)?.attachments;
        }
        insert_case(&tx, &case, true)?;
        tx.commit()?;
        Ok(case)
    }

    pub fn delete_subject_by_code(&self, code: &str) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction()?;
        let subject_id: String = tx
            .query_row("SELECT id FROM subjects WHERE code=?1", [code], |row| {
                row.get(0)
            })
            .map_err(|_| StoreError::NotFound)?;
        let paths = {
            let mut statement =
                tx.prepare("SELECT relative_path FROM subject_attachments WHERE subject_id=?1")?;
            statement
                .query_map([&subject_id], |row| row.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        tx.execute(
            "DELETE FROM subject_attachments WHERE subject_id=?1",
            [&subject_id],
        )?;
        let changed = tx.execute("DELETE FROM subjects WHERE id=?1", [&subject_id])?;
        tx.commit()?;
        if changed == 0 {
            return Err(StoreError::NotFound);
        }
        for path in paths {
            let _ = fs::remove_file(self.path.parent().unwrap_or(Path::new(".")).join(path));
        }
        Ok(())
    }

    pub fn delete_case_by_code(&self, code: &str) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction()?;
        let case_id = tx.query_row("SELECT id FROM cases WHERE code=?1", [code], |row| {
            row.get::<_, String>(0)
        });
        let case_id = case_id.map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => StoreError::NotFound,
            error => StoreError::Database(error),
        })?;
        tx.execute("DELETE FROM attachments WHERE case_id=?1", [&case_id])?;
        let changed = tx.execute("DELETE FROM cases WHERE code=?1", [code])?;
        if changed == 0 {
            return Err(StoreError::NotFound);
        }
        tx.commit()?;
        Ok(())
    }

    pub fn purge_trashed_case(&self, id: Id) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = id.to_string();
        let payload: String = tx
            .query_row("SELECT payload FROM cases WHERE id=?1", [&id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let case: Case = serde_json::from_str(&payload)?;
        if !case.trashed {
            return Err(StoreError::CaseNotTrashed);
        }
        if case_has_numbered_documents(&tx, &id)? {
            return Err(StoreError::CaseHasNumberedDocuments);
        }
        tx.execute(
            "INSERT OR IGNORE INTO case_file_cleanup(path)
             SELECT relative_path FROM attachments WHERE case_id=?1 AND relative_path<>''",
            [&id],
        )?;
        tx.execute("DELETE FROM attachments WHERE case_id=?1", [&id])?;
        tx.execute("DELETE FROM cases WHERE id=?1", [&id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn retry_case_file_cleanup(&self) -> Result<()> {
        let root = self.path.parent().unwrap_or(Path::new("."));
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let paths = {
            let mut query = tx.prepare("SELECT path FROM case_file_cleanup")?;
            query
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        let mut failure = None;
        for relative in paths {
            let referenced: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM attachments WHERE relative_path=?1
                 UNION ALL SELECT 1 FROM subject_attachments WHERE relative_path=?1
                 UNION ALL SELECT 1 FROM numbered_documents WHERE relative_path=?1)",
                [&relative],
                |row| row.get(0),
            )?;
            if referenced {
                tx.execute("DELETE FROM case_file_cleanup WHERE path=?1", [&relative])?;
                continue;
            }
            let path = Path::new(&relative);
            let parts: Vec<_> = path.components().collect();
            if !matches!(parts.as_slice(), [std::path::Component::Normal(folder),
                std::path::Component::Normal(_), std::path::Component::Normal(_)] if *folder == "vu-viec" || *folder == "doi-tuong")
            {
                failure = Some(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Đường dẫn tệp hồ sơ không hợp lệ.",
                ));
                continue;
            }
            let parent = root.join(path.parent().expect("validated file path"));
            let safe_parent = parent.canonicalize().and_then(|actual| {
                let expected = root
                    .canonicalize()?
                    .join(path.parent().expect("validated file path"));
                if actual == expected {
                    Ok(())
                } else {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "Đường dẫn tệp hồ sơ không hợp lệ.",
                    ))
                }
            });
            let result = safe_parent.and_then(|()| fs::remove_file(root.join(path)));
            if let Err(error) = result
                && error.kind() != std::io::ErrorKind::NotFound
            {
                failure = Some(error);
                continue;
            }
            tx.execute("DELETE FROM case_file_cleanup WHERE path=?1", [&relative])?;
        }
        tx.commit()?;
        failure.map_or(Ok(()), |error| Err(error.into()))
    }

    pub fn set_case_trashed(&self, case_id: Id, trashed: bool) -> Result<Case> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = case_id.to_string();
        let payload: String = tx
            .query_row("SELECT payload FROM cases WHERE id=?1", [&id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let mut case: Case = serde_json::from_str(&payload)?;
        case.trashed = trashed;
        tx.execute(
            "UPDATE cases SET payload=?1 WHERE id=?2",
            params![serde_json::to_string(&case)?, id],
        )?;
        tx.commit()?;
        Ok(case)
    }

    pub fn create_incomplete_case(
        &self,
        name: &str,
        subject_id: Option<Id>,
        ledger: &Ledger,
    ) -> Result<Case> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let case = Self::insert_incomplete_case(&tx, name, subject_id, ledger)?;
        tx.commit()?;
        Ok(case)
    }

    fn insert_incomplete_case(
        db: &Connection,
        name: &str,
        subject_id: Option<Id>,
        ledger: &Ledger,
    ) -> Result<Case> {
        let name = name.trim();
        if name.is_empty() {
            return Err(StoreError::InvalidDocument);
        }
        let mut codes = db.prepare("SELECT code FROM cases")?;
        let mut codes = codes
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<HashSet<String>, _>>()?;
        let case = Case {
            id: Id::new_v4(),
            code: next_unique_code("VV", &mut codes),
            name: name.to_owned(),
            trashed: false,
            parties: subject_id
                .and_then(|id| ledger.subject(id))
                .map(crate::domain::SubjectSnapshot::from)
                .into_iter()
                .collect(),
            period: crate::domain::Period {
                start: None,
                end: None,
            },
            location: String::new(),
            unit: String::new(),
            sector: String::new(),
            behavior: String::new(),
            minutes: None,
            outcome: crate::domain::Outcome::Other {
                kind: crate::domain::CaseOutcomeKind::Pending,
                basis: String::new(),
                reference: String::new(),
            },
            notes: String::new(),
            attachments: Vec::new(),
        };
        let payload = serde_json::to_string(&case)?;
        db.execute(
            "INSERT INTO cases(id,code,payload) VALUES (?1,?2,?3)",
            params![case.id.to_string(), case.code, payload],
        )?;
        Ok(case)
    }

    pub fn discard_incomplete_case(&self, case_id: Id) -> Result<()> {
        let db = open(&self.path)?;
        let payload: String = db
            .query_row(
                "SELECT payload FROM cases WHERE id=?1",
                [case_id.to_string()],
                |row| row.get(0),
            )
            .map_err(|_| StoreError::NotFound)?;
        let case: Case = serde_json::from_str(&payload)?;
        if !case.attachments.is_empty() || case.trashed {
            return Err(StoreError::InvalidDocument);
        }
        db.execute("DELETE FROM cases WHERE id=?1", [case_id.to_string()])?;
        Ok(())
    }

    pub fn attach_file(
        &self,
        case: Case,
        source: &Path,
        kind: String,
        folio: String,
        ledger: &Ledger,
    ) -> Result<Case> {
        validate_case(&case, ledger).map_err(StoreError::Invalid)?;
        self.attach_case_file(case.id, source, kind, folio)
    }

    pub(crate) fn attach_case_file(
        &self,
        id: Id,
        source: &Path,
        kind: String,
        folio: String,
    ) -> Result<Case> {
        let bytes = fs::read(source)?;
        if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
            return Err(StoreError::AttachmentSize);
        }
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = id.to_string();
        let payload: String = tx
            .query_row("SELECT payload FROM cases WHERE id=?1", [&id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let mut case: Case = serde_json::from_str(&payload)?;
        if case.trashed {
            return Err(StoreError::NotFound);
        }
        let filename = source.file_name().map_or_else(
            || "Tài liệu".into(),
            |name| name.to_string_lossy().into_owned(),
        );
        let document = Attachment {
            id: Id::new_v4(),
            name: filename.clone(),
            document_type: kind,
            folio,
            bytes: bytes.len() as u64,
            sha256: String::new(),
        };
        let relative_path = format!("vu-viec/{}/{}-{filename}", case.code, document.id);
        let destination = self
            .path
            .parent()
            .unwrap_or(Path::new("."))
            .join(&relative_path);
        let attachment_id = document.id.to_string();
        case.attachments.push(document);
        tx.execute(
            "UPDATE cases SET payload=?1 WHERE id=?2",
            params![serde_json::to_string(&case)?, id],
        )?;
        tx.execute(
            "INSERT INTO attachments(id,case_id,payload,relative_path) VALUES (?1,?2,?3,?4)",
            params![attachment_id, id, bytes, relative_path],
        )?;
        fs::create_dir_all(destination.parent().expect("relative case path"))?;
        if let Err(error) = fs::write(&destination, &bytes) {
            let _ = fs::remove_file(&destination);
            return Err(error.into());
        }
        if let Err(error) = tx.commit() {
            let _ = fs::remove_file(&destination);
            return Err(error.into());
        }
        Ok(case)
    }

    pub(crate) fn delete_case_file(&self, case_id: Id, file_id: Id) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let case_id = case_id.to_string();
        let file_id = file_id.to_string();
        let path: String = tx
            .query_row(
                "SELECT relative_path FROM attachments WHERE id=?1 AND case_id=?2",
                params![file_id, case_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        detach_case_file(&tx, &case_id, Some(&file_id), &path)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn detach_numbered_file(&self, id: Id) -> Result<Option<(Id, Id)>> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (case_id, path, attachment_id): (String, String, Option<String>) = tx
            .query_row(
                "SELECT case_id,relative_path,NULLIF(attachment_id,'') FROM numbered_documents
                 WHERE id=?1 AND relative_path<>''",
                [id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let removed = if let Some(file_id) = &attachment_id {
            Some((
                case_id.parse().map_err(|_| StoreError::NotFound)?,
                file_id.parse().map_err(|_| StoreError::NotFound)?,
            ))
        } else {
            None
        };
        if attachment_id.is_none() {
            tx.execute(
                "UPDATE numbered_documents SET file_name='',relative_path='' WHERE id=?1",
                [id.to_string()],
            )?;
        }
        detach_case_file(&tx, &case_id, attachment_id.as_deref(), &path)?;
        tx.commit()?;
        Ok(removed)
    }

    pub fn extract_file(&self, case_id: Id, attachment_id: Id, destination: &Path) -> Result<()> {
        let db = open(&self.path)?;
        let bytes = db.query_row(
            "SELECT payload FROM attachments WHERE id=?1 AND case_id=?2",
            params![attachment_id.to_string(), case_id.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )?;
        fs::write(destination, bytes)?;
        Ok(())
    }

    pub fn document_books(&self) -> Result<Vec<DocumentBook>> {
        let db = open(&self.path)?;
        let mut statement =
            db.prepare("SELECT id, code, name FROM document_books ORDER BY created_order DESC")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (id, code, name) = row?;
            Ok(DocumentBook {
                id: id.parse().map_err(|_| StoreError::DocumentBookNotFound)?,
                code,
                name,
            })
        })
        .collect()
    }

    pub fn create_document_book(&self, name: &str) -> Result<DocumentBook> {
        let name = name.trim();
        if name.is_empty() {
            return Err(StoreError::InvalidDocumentBookName);
        }
        let id = Id::new_v4();
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let last_order: i64 = tx.query_row(
            "SELECT max(last_order, (SELECT coalesce(max(created_order),0) FROM document_books))
             FROM document_book_sequence WHERE singleton=1",
            [],
            |row| row.get(0),
        )?;
        if last_order >= DOCUMENT_BOOK_LIMIT {
            return Err(StoreError::DocumentBookLimit);
        }
        let code = tx
            .query_row(
                "INSERT INTO document_books(id, name, created_order) VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO NOTHING RETURNING code",
                params![id.to_string(), name, last_order + 1],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::DuplicateDocumentBookName)?;
        tx.execute(
            "UPDATE document_book_sequence SET last_order=?1 WHERE singleton=1",
            [last_order + 1],
        )?;
        tx.commit()?;
        Ok(DocumentBook {
            id,
            code,
            name: name.to_owned(),
        })
    }

    pub fn rename_document_book(&self, id: Id, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(StoreError::InvalidDocumentBookName);
        }
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_document_book(&tx, id)?;
        let id = id.to_string();
        let collision: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM document_books WHERE name=?1 AND id<>?2)",
            params![name, id],
            |row| row.get(0),
        )?;
        if collision {
            return Err(StoreError::DuplicateDocumentBookName);
        }
        tx.execute(
            "UPDATE document_books SET name=?1 WHERE id=?2",
            params![name, id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn can_delete_document_book(&self, id: Id) -> Result<bool> {
        document_book_removable(&open(&self.path)?, id)
    }

    pub fn delete_document_book(&self, id: Id) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_document_book(&tx, id)?;
        if !document_book_removable(&tx, id)? {
            return Err(StoreError::DocumentBookInUse);
        }
        tx.execute("DELETE FROM document_books WHERE id=?1", [id.to_string()])?;
        tx.commit()?;
        Ok(())
    }

    pub fn next_document_number(&self, book_id: Id) -> Result<u64> {
        let db = open(&self.path)?;
        require_document_book(&db, book_id)?;
        let mut statement = db.prepare(
            "SELECT DISTINCT number FROM numbered_documents WHERE book_id=?1 ORDER BY number",
        )?;
        let numbers = statement.query_map([book_id.to_string()], |row| row.get::<_, u64>(0))?;
        let mut next = 1;
        for number in numbers {
            match number? {
                number if number == next => next += 1,
                number if number > next => break,
                _ => {}
            }
        }
        Ok(next)
    }

    pub fn document_number_available(
        &self,
        book_id: Id,
        number: u64,
        suffix: Option<char>,
        except: Option<Id>,
    ) -> Result<bool> {
        let db = open(&self.path)?;
        require_document_book(&db, book_id)?;
        let suffix = suffix
            .map(|value| value.to_ascii_lowercase().to_string())
            .unwrap_or_default();
        number_available(&db, book_id, number, &suffix, except)
    }

    pub fn save_numbered_document(
        &self,
        document: NumberedDocument,
        source: &Path,
    ) -> Result<NumberedDocument> {
        self.issue_document(document, Some(source), None, None)
    }

    pub(crate) fn save_numbered_document_optional(
        &self,
        document: NumberedDocument,
        source: Option<&Path>,
    ) -> Result<NumberedDocument> {
        self.issue_document(document, source, None, None)
    }

    pub(crate) fn save_numbered_document_with_case(
        &self,
        document: NumberedDocument,
        source: &Path,
        name: &str,
        subject_id: Option<Id>,
        ledger: &Ledger,
    ) -> Result<NumberedDocument> {
        self.issue_document(
            document,
            Some(source),
            Some((name, subject_id, ledger)),
            None,
        )
    }

    pub(crate) fn save_numbered_document_with_case_optional(
        &self,
        document: NumberedDocument,
        source: Option<&Path>,
        name: &str,
        subject_id: Option<Id>,
        ledger: &Ledger,
    ) -> Result<NumberedDocument> {
        self.issue_document(document, source, Some((name, subject_id, ledger)), None)
    }

    pub(crate) fn issue_document_with_import(
        &self,
        document: NumberedDocument,
        source: &Path,
        new_case: Option<(&str, Option<Id>, &Ledger)>,
        approved: &ApprovedImport,
    ) -> Result<NumberedDocument> {
        self.issue_document(document, Some(source), new_case, Some(approved))
    }

    fn issue_document(
        &self,
        mut document: NumberedDocument,
        source: Option<&Path>,
        new_case: Option<(&str, Option<Id>, &Ledger)>,
        approved: Option<&ApprovedImport>,
    ) -> Result<NumberedDocument> {
        let kind = document.kind.ok_or(StoreError::MissingDocumentKind)?;
        if document.number == 0
            || document.summary.trim().is_empty()
            || document
                .suffix
                .is_some_and(|value| !value.is_ascii_alphabetic())
        {
            return Err(StoreError::InvalidDocument);
        }
        let attachment = if let Some(source) = source {
            const MAX_SIZE: u64 = 32 * 1024 * 1024;
            let mut bytes = Vec::new();
            fs::File::open(source)?
                .take(MAX_SIZE + 1)
                .read_to_end(&mut bytes)?;
            if bytes.is_empty() || bytes.len() as u64 > MAX_SIZE {
                return Err(StoreError::AttachmentSize);
            }
            let extension = source
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ![
                "pdf", "doc", "docx", "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff",
            ]
            .contains(&extension.as_str())
            {
                return Err(StoreError::InvalidDocument);
            }
            Some((source, bytes, extension))
        } else {
            None
        };
        if let Some(approved) = approved {
            if approved.kind != kind {
                return Err(StoreError::ImportConflict(
                    "Loại văn bản đã thay đổi. Hãy duyệt lại thông tin.",
                ));
            }
            if attachment
                .as_ref()
                .is_none_or(|(_, bytes, _)| bytes.as_slice() != approved.source.as_ref())
            {
                return Err(StoreError::ImportSourceChanged);
            }
        }
        let suffix = document
            .suffix
            .map(|value| value.to_ascii_lowercase().to_string())
            .unwrap_or_default();
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_document_book(&tx, document.book_id)?;
        if !number_available(&tx, document.book_id, document.number, &suffix, None)? {
            return Err(StoreError::DuplicateDocumentNumber);
        }
        if let Some((name, subject_id, ledger)) = new_case {
            let current = approved.map(|_| load_ledger(&tx)).transpose()?;
            let ledger = current.as_ref().unwrap_or(ledger);
            if approved.is_some() && subject_id.is_some_and(|id| ledger.subject(id).is_none()) {
                return Err(StoreError::ImportConflict(
                    "Đối tượng đã chọn không còn trong sổ.",
                ));
            }
            document.case_id = Self::insert_incomplete_case(&tx, name, subject_id, ledger)?.id;
        }
        let case_code: String = tx
            .query_row(
                "SELECT code FROM cases WHERE id=?1",
                [document.case_id.to_string()],
                |row| row.get(0),
            )
            .map_err(|_| StoreError::NotFound)?;
        let directory = self
            .path
            .parent()
            .unwrap_or(Path::new("."))
            .join("vu-viec")
            .join(&case_code);
        let filename = attachment
            .as_ref()
            .map(|(_, _, extension)| format!("document-{}.{extension}", document.id));
        document.file_name = attachment
            .as_ref()
            .map_or_else(String::new, |(source, _, _)| {
                source.file_name().map_or_else(
                    || "Tài liệu".into(),
                    |name| name.to_string_lossy().into_owned(),
                )
            });
        document.relative_path = filename.as_ref().map_or_else(String::new, |filename| {
            format!("vu-viec/{case_code}/{filename}")
        });
        let case_payload: String = tx.query_row(
            "SELECT payload FROM cases WHERE id=?1",
            [document.case_id.to_string()],
            |row| row.get(0),
        )?;
        let mut case: Case = serde_json::from_str(&case_payload)?;
        if case.trashed {
            return Err(StoreError::NotFound);
        }

        if let Some(approved) = approved {
            apply_numbering_import(&tx, &mut case, approved)?;
        }
        let numbered_at = crate::now_in_vietnam();
        let attachment_id = attachment.as_ref().map(|_| Id::new_v4());
        document.attachment_id = attachment_id;
        document.numbered_at = Some(numbered_at);
        document.suffix = suffix.chars().next();
        crate::document_import::apply_issued_document(&mut case, &document)
            .map_err(StoreError::ImportConflict)?;
        if let (Some(attachment_id), Some((_, bytes, _))) = (attachment_id, attachment.as_ref()) {
            case.attachments.push(Attachment {
                id: attachment_id,
                name: document.file_name.clone(),
                document_type: "Văn bản cấp số".into(),
                folio: String::new(),
                bytes: bytes.len() as u64,
                sha256: String::new(),
            });
        }
        tx.execute(
            "UPDATE cases SET payload=?1 WHERE id=?2",
            params![serde_json::to_string(&case)?, document.case_id.to_string()],
        )?;
        if let (Some(attachment_id), Some((_, bytes, _))) = (attachment_id, attachment.as_ref()) {
            tx.execute(
                "INSERT INTO attachments(id,case_id,payload,relative_path) VALUES (?1,?2,?3,?4)",
                params![
                    attachment_id.to_string(),
                    document.case_id.to_string(),
                    bytes,
                    document.relative_path
                ],
            )?;
        }
        tx.execute(
            "INSERT INTO numbered_documents(id,book_id,case_id,number,suffix,issue_date,summary,notes,file_name,relative_path,kind,numbered_at,attachment_id)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![document.id.to_string(), document.book_id.to_string(), document.case_id.to_string(),
                document.number, suffix, document.issue_date.to_string(), document.summary,
                document.notes, document.file_name, document.relative_path, kind.code(),
                numbered_at.to_rfc3339(), attachment_id.map_or_else(String::new, |id| id.to_string())],
        )?;
        let path = filename.map(|filename| directory.join(filename));
        if let (Some(path), Some((_, bytes, _))) = (&path, &attachment) {
            publish_numbered_file(path, bytes)?;
        }
        if let Err(error) = tx.commit() {
            if let Some(path) = path {
                let _ = fs::remove_file(path);
            }
            return Err(error.into());
        }
        Ok(document)
    }

    pub fn delete_numbered_document(&self, id: Id) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (relative_path, case_id, attachment_id): (String, String, Option<String>) = tx
            .query_row(
                "SELECT relative_path,case_id,NULLIF(attachment_id,'') FROM numbered_documents WHERE id=?1",
                [id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        detach_case_file(&tx, &case_id, attachment_id.as_deref(), &relative_path)?;
        tx.execute(
            "DELETE FROM numbered_documents WHERE id=?1",
            [id.to_string()],
        )?;
        tx.commit()?;
        // A cleanup failure is retried separately from the committed deletion.
        let _ = self.retry_case_file_cleanup();
        Ok(())
    }

    pub fn update_numbered_document(
        &self,
        document: &NumberedDocument,
        source: Option<&Path>,
    ) -> Result<()> {
        if document.number == 0
            || document.summary.trim().is_empty()
            || document
                .suffix
                .is_some_and(|value| !value.is_ascii_alphabetic())
        {
            return Err(StoreError::InvalidDocument);
        }
        let suffix = document
            .suffix
            .map(|value| value.to_ascii_lowercase().to_string())
            .unwrap_or_default();
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (case_id, old_path, mut attachment_id, old_kind): (String, String, String, String) = tx
            .query_row(
                "SELECT case_id,relative_path,attachment_id,kind FROM numbered_documents WHERE id=?1 AND book_id=?2",
                params![document.id.to_string(), document.book_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let kind = match document.kind {
            Some(kind) => kind.code(),
            None => old_kind.as_str(),
        };
        if !number_available(
            &tx,
            document.book_id,
            document.number,
            &suffix,
            Some(document.id),
        )? {
            return Err(StoreError::DuplicateDocumentNumber);
        }
        let root = self.path.parent().unwrap_or(Path::new("."));
        let replacement = if let Some(source) = source {
            let bytes = fs::read(source)?;
            if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
                return Err(StoreError::AttachmentSize);
            }
            let extension = source
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ![
                "pdf", "doc", "docx", "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff",
            ]
            .contains(&extension.as_str())
            {
                return Err(StoreError::InvalidDocument);
            }
            let case_code: String =
                tx.query_row("SELECT code FROM cases WHERE id=?1", [&case_id], |row| {
                    row.get(0)
                })?;
            let path = format!("vu-viec/{case_code}/document-{}.{extension}", Id::new_v4());
            let name = source.file_name().map_or_else(
                || "Tài liệu".into(),
                |name| name.to_string_lossy().into_owned(),
            );
            Some((path, name, bytes))
        } else {
            None
        };
        if let Some((path, name, bytes)) = &replacement {
            let mut case: Case = serde_json::from_str(&tx.query_row::<String, _, _>(
                "SELECT payload FROM cases WHERE id=?1",
                [&case_id],
                |row| row.get(0),
            )?)?;
            if case.trashed {
                return Err(StoreError::NotFound);
            }
            if let Some(attachment) = case
                .attachments
                .iter_mut()
                .find(|attachment| attachment.id.to_string() == attachment_id)
            {
                tx.execute(
                    "UPDATE attachments SET payload=?1,relative_path=?2 WHERE id=?3 AND case_id=?4",
                    params![bytes, path, attachment_id, case_id],
                )?;
                attachment.name.clone_from(name);
                attachment.bytes = bytes.len() as u64;
                attachment.folio.clear();
            } else {
                let id = Id::new_v4();
                attachment_id = id.to_string();
                case.attachments.push(Attachment {
                    id,
                    name: name.clone(),
                    document_type: "Văn bản cấp số".into(),
                    folio: String::new(),
                    bytes: bytes.len() as u64,
                    sha256: String::new(),
                });
                tx.execute(
                    "INSERT INTO attachments(id,case_id,payload,relative_path) VALUES (?1,?2,?3,?4)",
                    params![attachment_id, case_id, bytes, path],
                )?;
            }
            tx.execute(
                "UPDATE cases SET payload=?1 WHERE id=?2",
                params![serde_json::to_string(&case)?, case_id],
            )?;
            queue_file_deletion(&tx, &old_path)?;
        }
        tx.execute(
            "UPDATE numbered_documents SET number=?1,suffix=?2,issue_date=?3,summary=?4,notes=?5,
                 file_name=COALESCE(?6,file_name),relative_path=COALESCE(?7,relative_path),
                 kind=?8,attachment_id=?9 WHERE id=?10",
            params![
                document.number,
                suffix,
                document.issue_date.to_string(),
                document.summary,
                document.notes,
                replacement.as_ref().map(|(_, name, _)| name),
                replacement.as_ref().map(|(path, _, _)| path),
                kind,
                attachment_id,
                document.id.to_string()
            ],
        )?;
        if let Some((path, _, bytes)) = replacement {
            let path = root.join(path);
            publish_numbered_file(&path, &bytes)?;
            if let Err(error) = tx.commit() {
                let _ = fs::remove_file(path);
                return Err(error.into());
            }
            let _ = self.retry_case_file_cleanup();
        } else {
            tx.commit()?;
        }
        Ok(())
    }

    pub fn attach_subject_file(&self, subject_id: Id, source: &Path) -> Result<()> {
        let bytes = fs::read(source)?;
        if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
            return Err(StoreError::AttachmentSize);
        }
        let code: String = open(&self.path)?
            .query_row(
                "SELECT code FROM subjects WHERE id=?1",
                [subject_id.to_string()],
                |row| row.get(0),
            )
            .map_err(|_| StoreError::NotFound)?;
        let id = Id::new_v4();
        let name = source.file_name().map_or_else(
            || "Tài liệu".into(),
            |name| name.to_string_lossy().into_owned(),
        );
        let extension = source
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("bin");
        let filename = format!("{id}.{extension}");
        let relative = format!("doi-tuong/{code}/{filename}");
        let destination = self.path.parent().unwrap_or(Path::new(".")).join(&relative);
        fs::create_dir_all(destination.parent().unwrap())?;
        fs::write(destination, bytes)?;
        open(&self.path)?.execute("INSERT INTO subject_attachments(id,subject_id,name,relative_path) VALUES (?1,?2,?3,?4)", params![id.to_string(), subject_id.to_string(), name, relative])?;
        Ok(())
    }

    pub fn subject_files(&self, subject_id: Id) -> Result<Vec<(Id, String, String)>> {
        let db = open(&self.path)?;
        let mut query = db.prepare("SELECT id,name,relative_path FROM subject_attachments WHERE subject_id=?1 ORDER BY rowid DESC")?;
        let rows = query.query_map([subject_id.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (id, name, path) = row?;
            Ok((id.parse().map_err(|_| StoreError::NotFound)?, name, path))
        })
        .collect()
    }

    pub fn delete_subject_file(&self, id: Id) -> Result<()> {
        self.queue_subject_file_deletion(id)?;
        self.retry_case_file_cleanup()
    }

    pub(crate) fn queue_subject_file_deletion(&self, id: Id) -> Result<()> {
        let mut db = open(&self.path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = id.to_string();
        let relative_path: String = tx
            .query_row(
                "SELECT relative_path FROM subject_attachments WHERE id=?1",
                [&id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        queue_file_deletion(&tx, &relative_path)?;
        tx.execute("DELETE FROM subject_attachments WHERE id=?1", [&id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn numbered_documents(&self) -> Result<Vec<NumberedDocument>> {
        let db = open(&self.path)?;
        let mut statement = db.prepare(
            "SELECT id,case_id,number,suffix,issue_date,summary,notes,file_name,relative_path,book_id,
                    kind,numbered_at,NULLIF(attachment_id,'')
             FROM numbered_documents ORDER BY number, suffix, id",
        )?;
        let rows = statement.query_map([], |row| {
            let suffix: String = row.get(3)?;
            let issue_date: String = row.get(4)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, u64>(2)?,
                suffix,
                issue_date,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, Option<String>>(12)?,
            ))
        })?;
        rows.map(|row| {
            let (
                id,
                case_id,
                number,
                suffix,
                date,
                summary,
                notes,
                file_name,
                relative_path,
                book_id,
                kind,
                numbered_at,
                attachment_id,
            ) = row?;
            Ok(NumberedDocument {
                id: id.parse().map_err(|_| StoreError::NotFound)?,
                book_id: book_id
                    .parse()
                    .map_err(|_| StoreError::DocumentBookNotFound)?,
                case_id: case_id.parse().map_err(|_| StoreError::NotFound)?,
                number,
                suffix: suffix.chars().next(),
                issue_date: NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                    .map_err(|_| StoreError::NotFound)?,
                kind: NumberedDocumentKind::ALL
                    .into_iter()
                    .find(|value| value.code() == kind),
                numbered_at: if numbered_at.is_empty() {
                    None
                } else {
                    Some(
                        chrono::DateTime::parse_from_rfc3339(&numbered_at)
                            .map_err(|_| StoreError::InvalidDocument)?,
                    )
                },
                attachment_id: attachment_id
                    .map(|id| id.parse())
                    .transpose()
                    .map_err(|_| StoreError::NotFound)?,
                summary,
                notes,
                file_name,
                relative_path,
            })
        })
        .collect()
    }
}

fn publish_numbered_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path.parent().expect("numbered file path has a parent");
    fs::create_dir_all(directory)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(bytes)?;
    temporary
        .persist_noclobber(path)
        .map_err(|error| error.error)?;
    Ok(())
}

fn copy_directory(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_directory(&entry.path(), &target)?;
        } else if entry.file_type()?.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn apply_numbering_import(
    db: &Connection,
    case: &mut Case,
    approved: &ApprovedImport,
) -> Result<()> {
    apply_case_fields(case, &approved.case_fields, approved.kind)
        .map_err(StoreError::ImportConflict)?;
    let mut ledger = load_ledger(db)?;
    let mut codes: HashSet<_> = ledger
        .subjects
        .iter()
        .map(|subject| subject.code.clone())
        .collect();
    for party in &approved.parties {
        let snapshot = match party {
            ApprovedParty::Existing(id, identity) => {
                let subject = ledger
                    .subject(*id)
                    .filter(|subject| identity.matches(subject))
                    .ok_or(StoreError::ImportConflict(
                        "Định danh đối tượng đã thay đổi. Hãy duyệt lại thông tin.",
                    ))?;
                SubjectSnapshot::from(subject)
            }
            ApprovedParty::New(profile) => {
                let identities = profile_identities(profile);
                if ledger
                    .subjects
                    .iter()
                    .any(|subject| identities.iter().any(|id| id.matches(subject)))
                {
                    return Err(StoreError::ImportConflict(
                        "Đã có hồ sơ trùng định danh. Hãy duyệt lại để liên kết đối tượng.",
                    ));
                }
                let subject = Subject {
                    id: Id::new_v4(),
                    code: next_unique_code("DT", &mut codes),
                    profile: profile.clone(),
                };
                validate_subject(&subject).map_err(StoreError::Invalid)?;
                insert_subject(db, &subject, false)?;
                let snapshot = SubjectSnapshot::from(&subject);
                ledger.subjects.push(subject);
                snapshot
            }
        };
        if !case.parties.iter().any(|party| party.id == snapshot.id) {
            case.parties.push(snapshot);
        }
    }
    validate_case(case, &ledger).map_err(StoreError::Invalid)?;
    Ok(())
}

fn load_ledger(db: &Connection) -> Result<Ledger> {
    let mut subjects = db.prepare("SELECT payload FROM subjects ORDER BY rowid DESC")?;
    let subjects = subjects
        .query_map([], |row| row.get::<_, String>(0))?
        .map(|row| serde_json::from_str(&row?).map_err(StoreError::Encoding))
        .collect::<Result<Vec<Subject>>>()?;
    let mut cases = db.prepare("SELECT payload FROM cases ORDER BY rowid DESC")?;
    let cases = cases
        .query_map([], |row| row.get::<_, String>(0))?
        .map(|row| serde_json::from_str(&row?).map_err(StoreError::Encoding))
        .collect::<Result<Vec<Case>>>()?;
    Ok(Ledger { subjects, cases })
}

fn subject_identity(subject: &Subject) -> &str {
    match &subject.profile {
        crate::domain::SubjectProfile::Individual(person) => &person.identity_number,
        crate::domain::SubjectProfile::Organization(_) => "",
    }
}

fn insert_subject(db: &Connection, subject: &Subject, update: bool) -> Result<()> {
    let insert = "INSERT INTO subjects(id,code,identity_number,payload) VALUES (?1,?2,?3,?4)";
    let conflict = " ON CONFLICT(id) DO UPDATE SET code=excluded.code,identity_number=excluded.identity_number,payload=excluded.payload";
    let payload = serde_json::to_string(subject)?;
    db.execute(
        &format!("{insert}{}", if update { conflict } else { "" }),
        params![
            subject.id.to_string(),
            subject.code,
            subject_identity(subject),
            payload
        ],
    )?;
    Ok(())
}

fn insert_case(db: &Connection, case: &Case, update: bool) -> Result<()> {
    let insert = "INSERT INTO cases(id,code,payload) VALUES (?1,?2,?3)";
    let conflict = " ON CONFLICT(id) DO UPDATE SET code=excluded.code,payload=excluded.payload";
    let payload = serde_json::to_string(case)?;
    db.execute(
        &format!("{insert}{}", if update { conflict } else { "" }),
        params![case.id.to_string(), case.code, payload],
    )?;
    Ok(())
}

fn open(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?)
}

fn migrate_document_books(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS document_books (
            created_order INTEGER PRIMARY KEY,
            id TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK(length(trim(name)) > 0)
        );",
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO document_books(id, name) VALUES (?1, ?2)",
        params![DEFAULT_DOCUMENT_BOOK_ID.to_string(), "Sổ văn bản mặc định"],
    )?;
    let has_code: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_xinfo('document_books') WHERE name = 'code')",
        [],
        |row| row.get(0),
    )?;
    if !has_code {
        tx.execute_batch(&format!(
            "ALTER TABLE document_books ADD COLUMN code TEXT
             GENERATED ALWAYS AS (printf('S%03d', created_order)) VIRTUAL NOT NULL
             CHECK(created_order BETWEEN 1 AND {DOCUMENT_BOOK_LIMIT});"
        ))?;
    }
    let has_book_id = {
        let mut columns = tx.prepare("PRAGMA table_info(numbered_documents)")?;
        let names = columns.query_map([], |row| row.get::<_, String>(1))?;
        names
            .collect::<std::result::Result<Vec<_>, _>>()?
            .iter()
            .any(|name| name == "book_id")
    };
    if !has_book_id {
        tx.execute_batch(&format!(
            "ALTER TABLE numbered_documents ADD COLUMN book_id TEXT NOT NULL DEFAULT '{DEFAULT_DOCUMENT_BOOK_ID}';"
        ))?;
    }
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS numbered_documents_book_number
             ON numbered_documents(book_id, number, lower(suffix));",
    )?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS document_book_sequence (singleton INTEGER PRIMARY KEY CHECK(singleton=1), last_order INTEGER NOT NULL);
         INSERT OR IGNORE INTO document_book_sequence(singleton, last_order)
             SELECT 1, coalesce(max(created_order), 0) FROM document_books;",
    )?;
    tx.commit()?;
    Ok(())
}

fn create_case_cleanup_queue(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS case_file_cleanup (path TEXT PRIMARY KEY);")?;
    Ok(())
}

fn migrate_numbered_document_metadata(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let already_linked: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('numbered_documents') WHERE name='attachment_id')",
        [],
        |row| row.get(0),
    )?;
    ensure_column(&tx, "numbered_documents", "kind")?;
    ensure_column(&tx, "numbered_documents", "numbered_at")?;
    ensure_column(&tx, "numbered_documents", "attachment_id")?;
    if !already_linked {
        // A legacy path can identify a file only when both tables agree on one row.
        tx.execute_batch(
            "WITH files AS (
                 SELECT case_id,relative_path,MIN(id) AS id FROM attachments
                 WHERE relative_path<>'' GROUP BY case_id,relative_path HAVING COUNT(*)=1
             ), documents AS (
                 SELECT case_id,relative_path,MIN(id) AS id FROM numbered_documents
                 WHERE relative_path<>'' GROUP BY case_id,relative_path HAVING COUNT(*)=1
             )
             UPDATE numbered_documents AS numbered SET attachment_id=files.id
             FROM documents JOIN files USING(case_id,relative_path)
             WHERE numbered.id=documents.id;",
        )?;
    }
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS numbered_documents_attachment
         ON numbered_documents(attachment_id) WHERE attachment_id<>'';",
    )?;
    tx.commit()?;
    Ok(())
}

fn case_has_numbered_documents(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM numbered_documents WHERE case_id=?1)",
        [id],
        |row| row.get(0),
    )?)
}

fn document_book_removable(db: &Connection, id: Id) -> Result<bool> {
    if id == DEFAULT_DOCUMENT_BOOK_ID {
        return Ok(false);
    }
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM numbered_documents WHERE book_id=?1)",
        [id.to_string()],
        |row| row.get(0),
    )?)
}

fn require_document_book(db: &Connection, id: Id) -> Result<()> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM document_books WHERE id=?1)",
        [id.to_string()],
        |row| row.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(StoreError::DocumentBookNotFound)
    }
}

fn number_available(
    db: &Connection,
    book_id: Id,
    number: u64,
    suffix: &str,
    except: Option<Id>,
) -> Result<bool> {
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM numbered_documents
         WHERE book_id=?1 AND number=?2 AND lower(suffix)=?3 AND (?4 IS NULL OR id<>?4))",
        params![
            book_id.to_string(),
            number,
            suffix,
            except.map(|id| id.to_string())
        ],
        |row| row.get(0),
    )?)
}

fn queue_file_deletion(db: &Connection, path: &str) -> Result<()> {
    if !path.is_empty() {
        db.execute(
            "INSERT OR IGNORE INTO case_file_cleanup(path) VALUES (?1)",
            [path],
        )?;
    }
    Ok(())
}

fn detach_case_file(
    db: &Connection,
    case_id: &str,
    file_id: Option<&str>,
    path: &str,
) -> Result<()> {
    queue_file_deletion(db, path)?;
    let Some(file_id) = file_id else {
        return Ok(());
    };
    let payload: String =
        db.query_row("SELECT payload FROM cases WHERE id=?1", [case_id], |row| {
            row.get(0)
        })?;
    let mut case: Case = serde_json::from_str(&payload)?;
    case.attachments
        .retain(|file| file.id.to_string() != file_id);
    db.execute(
        "DELETE FROM attachments WHERE id=?1 AND case_id=?2",
        params![file_id, case_id],
    )?;
    db.execute(
        "UPDATE numbered_documents SET file_name='',relative_path='',attachment_id=''
         WHERE case_id=?1 AND attachment_id=?2",
        params![case_id, file_id],
    )?;
    db.execute(
        "UPDATE cases SET payload=?1 WHERE id=?2",
        params![serde_json::to_string(&case)?, case_id],
    )?;
    Ok(())
}

fn migrate_business_codes(db: &mut Connection) -> Result<()> {
    let tx = db.transaction()?;
    ensure_column(&tx, "subjects", "code")?;
    ensure_column(&tx, "subjects", "identity_number")?;
    ensure_column(&tx, "cases", "code")?;

    let subject_rows = {
        let mut statement = tx.prepare("SELECT id,code,payload FROM subjects ORDER BY rowid")?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?
    };
    let mut used_subject_codes = HashSet::new();
    let mut subjects_by_id = HashMap::new();
    for (id, stored_code, payload) in subject_rows {
        let mut subject: Subject = serde_json::from_str(&payload)?;
        if subject.code.is_empty() {
            subject.code = stored_code;
        }
        if subject.code.is_empty() || !used_subject_codes.insert(subject.code.clone()) {
            subject.code = next_unique_code("DT", &mut used_subject_codes);
        }
        let payload = serde_json::to_string(&subject)?;
        let identity_number = match &subject.profile {
            crate::domain::SubjectProfile::Individual(person) => person.identity_number.as_str(),
            crate::domain::SubjectProfile::Organization(_) => "",
        };
        tx.execute(
            "UPDATE subjects SET code=?1,identity_number=?2,payload=?3 WHERE id=?4",
            params![subject.code, identity_number, payload, id],
        )?;
        subjects_by_id.insert(subject.id.to_string(), subject);
    }

    let case_rows = {
        let mut statement = tx.prepare("SELECT id,code,payload FROM cases ORDER BY rowid")?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?
    };
    let mut used_case_codes = HashSet::new();
    for (id, stored_code, payload) in case_rows {
        let mut case: Case = serde_json::from_str(&payload)?;
        if case.code.is_empty() {
            case.code = stored_code;
        }
        if case.code.is_empty() || !used_case_codes.insert(case.code.clone()) {
            case.code = next_unique_code("VV", &mut used_case_codes);
        }
        for party in &mut case.parties {
            if let Some(subject) = subjects_by_id.get(&party.id.to_string()) {
                *party = SubjectSnapshot::from(subject);
            }
        }
        let payload = serde_json::to_string(&case)?;
        tx.execute(
            "UPDATE cases SET code=?1,payload=?2 WHERE id=?3",
            params![case.code, payload, id],
        )?;
    }
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_subjects_code ON subjects(code);
         CREATE UNIQUE INDEX IF NOT EXISTS idx_cases_code ON cases(code);
         CREATE INDEX IF NOT EXISTS idx_subjects_identity_number ON subjects(identity_number) WHERE identity_number<>'';",
    )?;
    tx.commit()?;
    Ok(())
}

fn ensure_column(db: &Connection, table: &str, column: &str) -> Result<()> {
    let mut statement = db.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !names.iter().any(|name| name == column) {
        db.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} TEXT NOT NULL DEFAULT ''"),
            [],
        )?;
    }
    Ok(())
}

fn next_unique_code(prefix: &str, used: &mut HashSet<String>) -> String {
    let highest = used
        .iter()
        .filter_map(|code| {
            code.strip_prefix(&format!("{prefix}-"))?
                .parse::<u64>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    let mut sequence = highest + 1;
    loop {
        let candidate = format!("{prefix}-{sequence:06}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        sequence += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn purge_checks_case_status_and_linked_numbers_then_cleans_stored_files() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let case = store
            .create_incomplete_case("Vụ việc thử nghiệm", None, &Ledger::default())
            .unwrap();
        let source = directory.path().join("bien-ban.pdf");
        fs::write(&source, b"test fixture").unwrap();
        let case = store
            .attach_case_file(case.id, &source, "Biên bản VPHC".into(), String::new())
            .unwrap();
        let file = directory
            .path()
            .join("vu-viec")
            .join(&case.code)
            .join(format!("{}-bien-ban.pdf", case.attachments[0].id));
        let book = store.create_document_book("Sổ thử nghiệm").unwrap();
        let issued = store
            .save_numbered_document(
                NumberedDocument {
                    id: Id::new_v4(),
                    book_id: book.id,
                    case_id: case.id,
                    number: 1,
                    suffix: None,
                    issue_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
                    kind: Some(NumberedDocumentKind::ViolationMinutes),
                    numbered_at: None,
                    attachment_id: None,
                    summary: "Văn bản được cấp".into(),
                    notes: String::new(),
                    file_name: String::new(),
                    relative_path: String::new(),
                },
                &source,
            )
            .unwrap();

        assert!(matches!(
            store.purge_trashed_case(case.id),
            Err(StoreError::CaseNotTrashed)
        ));
        store.set_case_trashed(case.id, true).unwrap();
        assert!(matches!(
            store.purge_trashed_case(case.id),
            Err(StoreError::CaseHasNumberedDocuments)
        ));
        assert!(file.exists());
        assert!(matches!(
            store.delete_document_book(book.id),
            Err(StoreError::DocumentBookInUse)
        ));
        assert!(matches!(
            store.delete_document_book(DEFAULT_DOCUMENT_BOOK_ID),
            Err(StoreError::DocumentBookInUse)
        ));

        store
            .rename_document_book(book.id, "Sổ đã đổi tên")
            .unwrap();
        assert_eq!(store.document_books().unwrap()[0].code, book.code);
        assert_eq!(store.numbered_documents().unwrap()[0].book_id, book.id);
        store.delete_numbered_document(issued.id).unwrap();
        store.delete_document_book(book.id).unwrap();
        assert_eq!(
            store.create_document_book("Sổ tiếp theo").unwrap().code,
            "S003"
        );

        store.purge_trashed_case(case.id).unwrap();
        assert!(store.load().unwrap().case(case.id).is_none());
        assert!(file.exists());
        let reopened = LocalStore::open_file(store.path()).unwrap();
        reopened.retry_case_file_cleanup().unwrap();
        assert!(!file.exists());
        reopened.retry_case_file_cleanup().unwrap();
    }

    #[test]
    fn opens_existing_app_database_and_rejects_other_files() {
        let directory = tempfile::tempdir().unwrap();
        let source = LocalStore::open(directory.path()).unwrap();
        let selected = LocalStore::open_file(source.path()).unwrap();
        assert!(selected.load().unwrap().subjects.is_empty());

        let invalid_path = directory.path().join("not-a-database.sqlite3");
        fs::write(&invalid_path, b"not sqlite").unwrap();
        assert!(matches!(
            LocalStore::open_file(&invalid_path),
            Err(StoreError::NotAppDatabase)
        ));
    }

    #[test]
    fn adds_business_codes_to_legacy_database_and_indexes_lookup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("legacy.sqlite3");
        let mut ledger = demo::ledger();
        for subject in &mut ledger.subjects {
            subject.code.clear();
        }
        for case in &mut ledger.cases {
            case.code.clear();
            for party in &mut case.parties {
                party.subject_code.clear();
            }
        }
        {
            let mut db = Connection::open(&path).unwrap();
            db.execute_batch(
                "CREATE TABLE subjects (id TEXT PRIMARY KEY, payload TEXT NOT NULL);
                 CREATE TABLE cases (id TEXT PRIMARY KEY, payload TEXT NOT NULL);
                 CREATE TABLE attachments (id TEXT PRIMARY KEY, case_id TEXT NOT NULL, payload BLOB NOT NULL);",
            )
            .unwrap();
            let tx = db.transaction().unwrap();
            for subject in &ledger.subjects {
                tx.execute(
                    "INSERT INTO subjects(id,payload) VALUES (?1,?2)",
                    params![
                        subject.id.to_string(),
                        serde_json::to_string(subject).unwrap()
                    ],
                )
                .unwrap();
            }
            for case in &ledger.cases {
                tx.execute(
                    "INSERT INTO cases(id,payload) VALUES (?1,?2)",
                    params![case.id.to_string(), serde_json::to_string(case).unwrap()],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }

        let store = LocalStore::open_file(&path).unwrap();
        let migrated = store.load().unwrap();
        let case = &migrated.cases[0];
        let subject = migrated.subject(case.parties[0].id).unwrap();
        assert!(subject.code.starts_with("DT-"));
        assert!(case.code.starts_with("VV-"));
        assert_eq!(store.subject_by_code(&subject.code).unwrap().id, subject.id);
        assert_eq!(store.case_by_code(&case.code).unwrap().id, case.id);
        assert_eq!(case.parties[0].subject_code, subject.code);
    }

    #[test]
    fn opens_database_with_a_missing_subject_and_preserves_its_case_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let ledger = demo::ledger();
        let case = &ledger.cases[0];
        let snapshot = &case.parties[0];
        let subject = ledger.subject(snapshot.id).unwrap();
        store.save_subject(subject.clone()).unwrap();
        let saved_case = store
            .create_incomplete_case("Vụ việc thử nghiệm", Some(subject.id), &ledger)
            .unwrap();
        store.set_case_trashed(saved_case.id, true).unwrap();
        store.delete_subject_by_code(&subject.code).unwrap();
        let mut replacement = subject.clone();
        replacement.id = Id::new_v4();
        store.save_subject(replacement.clone()).unwrap();

        let reopened = LocalStore::open_file(store.path()).unwrap().load().unwrap();
        let restored_case = reopened.case(saved_case.id).unwrap();
        assert!(restored_case.trashed);
        assert_eq!(restored_case.parties, saved_case.parties);
        assert_eq!(reopened.subject_cases(replacement.id).count(), 0);
    }

    #[test]
    fn rejects_a_second_individual_with_the_same_cccd() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let mut subject = demo::ledger().subjects.remove(0);
        let duplicate = subject.clone();
        store.save_subject(subject.clone()).unwrap();

        subject.id = Id::new_v4();
        subject.code = "DT-999999".into();
        assert!(matches!(
            store.save_subject(subject),
            Err(StoreError::DuplicateIdentity)
        ));

        assert!(store.save_subject(duplicate).is_ok());
    }

    #[test]
    fn numbering_import_rolls_back_conflicts_and_publishes_approved_data_together() {
        use crate::document_import::{ApprovedImport, ApprovedParty, Key, PartyIdentity};
        use crate::domain::{Organization, SubjectProfile};

        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let source = directory.path().join("bien-ban.docx");
        fs::write(&source, b"reviewed content").unwrap();
        let ledger = store.load().unwrap();
        let case = store
            .create_incomplete_case("Vụ việc đang có", None, &ledger)
            .unwrap();
        let book = store.create_document_book("Sổ thử nghiệm").unwrap();
        let kind = NumberedDocumentKind::ViolationMinutes;
        let document = NumberedDocument {
            id: Id::new_v4(),
            book_id: book.id,
            case_id: case.id,
            number: 1,
            suffix: None,
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            kind: Some(kind),
            numbered_at: None,
            attachment_id: None,
            summary: "Trích yếu".into(),
            notes: String::new(),
            file_name: String::new(),
            relative_path: String::new(),
        };
        let approved = ApprovedImport {
            source: std::sync::Arc::from(b"reviewed content".as_slice()),
            kind,
            parties: vec![ApprovedParty::New(SubjectProfile::Organization(Box::new(
                Organization {
                    name: "Doanh nghiệp mẫu".into(),
                    enterprise_number: "0123456789".into(),
                    ..Organization::default()
                },
            )))],
            case_fields: [(Key::Behavior, "Nội dung đã duyệt".into())].into(),
        };

        fs::write(&source, b"new content").unwrap();
        assert!(matches!(
            store.issue_document_with_import(document.clone(), &source, None, &approved),
            Err(StoreError::ImportSourceChanged)
        ));
        fs::write(&source, b"reviewed content").unwrap();

        let mut changed = case.clone();
        changed.behavior = "Dữ liệu đang có".into();
        changed.minutes = Some(crate::domain::Minutes {
            id: Id::new_v4(),
            number: "Số đã ghi trong hồ sơ".into(),
            date: NaiveDate::from_ymd_opt(2026, 12, 8),
            maker: String::new(),
            location: String::new(),
            violation_location: String::new(),
        });
        store.save_case(changed.clone(), &ledger).unwrap();
        assert!(matches!(
            store.issue_document_with_import(document.clone(), &source, None, &approved),
            Err(StoreError::ImportConflict(_))
        ));
        let after_conflict = store.load().unwrap();
        assert_eq!(after_conflict.case(case.id), Some(&changed));
        assert!(after_conflict.subjects.is_empty());
        assert!(store.numbered_documents().unwrap().is_empty());

        let mut approved = approved;
        approved.case_fields = [(Key::Maker, "Người lập đã duyệt".into())].into();
        let case_directory = directory.path().join("vu-viec").join(&case.code);
        fs::create_dir_all(case_directory.parent().unwrap()).unwrap();
        fs::write(&case_directory, b"blocks publication").unwrap();
        assert!(matches!(
            store.issue_document_with_import(document.clone(), &source, None, &approved),
            Err(StoreError::Io(_))
        ));
        let after_io_error = store.load().unwrap();
        assert_eq!(after_io_error.case(case.id), Some(&changed));
        assert!(after_io_error.subjects.is_empty());
        assert!(store.numbered_documents().unwrap().is_empty());
        fs::remove_file(case_directory).unwrap();

        let issued = store
            .issue_document_with_import(document.clone(), &source, None, &approved)
            .unwrap();
        let saved = store.load().unwrap();
        let saved_case = saved.case(case.id).unwrap();
        assert_eq!(saved_case.behavior, "Dữ liệu đang có");
        let minutes = saved_case.minutes.as_ref().unwrap();
        assert_eq!(minutes.maker, "Người lập đã duyệt");
        assert_eq!(minutes.number, document.display_number());
        assert_eq!(minutes.date, Some(document.issue_date));
        assert_eq!(issued.number, 1);
        assert_eq!(issued.issue_date, document.issue_date);
        assert_eq!(saved_case.parties[0].id, saved.subjects[0].id);
        assert_eq!(
            fs::read(directory.path().join(&issued.relative_path)).unwrap(),
            b"reviewed content"
        );

        assert!(matches!(
            store.issue_document_with_import(
                document.clone(),
                &source,
                Some(("Vụ việc mới", None, &saved)),
                &approved
            ),
            Err(StoreError::DuplicateDocumentNumber)
        ));
        assert_eq!(store.load().unwrap().cases.len(), 1);

        let next = NumberedDocument {
            id: Id::new_v4(),
            number: 2,
            ..document
        };
        approved.case_fields.clear();
        approved.parties = vec![ApprovedParty::Existing(
            saved.subjects[0].id,
            PartyIdentity::Enterprise("0123456789".into()),
        )];
        store
            .issue_document_with_import(next, &source, None, &approved)
            .unwrap();
        let saved = store.load().unwrap();
        assert_eq!(saved.subjects.len(), 1);
        assert_eq!(saved.case(case.id).unwrap().parties.len(), 1);
    }

    #[test]
    fn issuance_without_file_sets_only_the_corresponding_number_and_date() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let ledger = store.load().unwrap();
        let minutes = store
            .save_numbered_document_with_case_optional(
                NumberedDocument {
                    id: Id::new_v4(),
                    book_id: DEFAULT_DOCUMENT_BOOK_ID,
                    case_id: Id::nil(),
                    number: 7,
                    suffix: Some('A'),
                    issue_date: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
                    kind: Some(NumberedDocumentKind::ViolationMinutes),
                    numbered_at: None,
                    attachment_id: None,
                    summary: "Biên bản".into(),
                    notes: String::new(),
                    file_name: String::new(),
                    relative_path: String::new(),
                },
                None,
                "Hồ sơ mẫu",
                None,
                &ledger,
            )
            .unwrap();
        let decision = store
            .save_numbered_document_optional(
                NumberedDocument {
                    id: Id::new_v4(),
                    number: 9,
                    suffix: None,
                    issue_date: NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
                    kind: Some(NumberedDocumentKind::SanctionDecision),
                    ..minutes.clone()
                },
                None,
            )
            .unwrap();
        let ledger = store.load().unwrap();
        let case = ledger.case(minutes.case_id).unwrap();
        let bb = case.minutes.as_ref().unwrap();
        assert_eq!(bb.number, "7/a");
        assert_eq!(bb.date, Some(minutes.issue_date));
        let qd = case.decision().unwrap();
        assert_eq!(qd.number, "9");
        assert_eq!(qd.date, Some(decision.issue_date));
        assert_eq!(case.period.start, None);
    }

    #[test]
    fn numbered_documents_use_book_sequences_and_distinct_attachments() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let mut ledger = Ledger::default();
        let case = store
            .create_incomplete_case("Vụ việc thử nghiệm", None, &ledger)
            .unwrap();
        ledger.cases.push(case.clone());
        let source = directory.path().join("van-ban.pdf");
        fs::write(&source, b"pdf bytes").unwrap();
        let document = NumberedDocument {
            id: Id::new_v4(),
            book_id: DEFAULT_DOCUMENT_BOOK_ID,
            case_id: case.id,
            number: 1,
            suffix: Some('a'),
            issue_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            kind: Some(NumberedDocumentKind::Minutes),
            numbered_at: None,
            attachment_id: None,
            summary: "Trích yếu thử nghiệm".into(),
            notes: String::new(),
            file_name: String::new(),
            relative_path: String::new(),
        };
        assert!(matches!(
            store.save_numbered_document(
                NumberedDocument {
                    kind: None,
                    ..document.clone()
                },
                &source
            ),
            Err(StoreError::MissingDocumentKind)
        ));
        fs::write(directory.path().join("vu-viec"), b"blocked storage path").unwrap();
        assert!(matches!(
            store.save_numbered_document_with_case(
                document.clone(),
                &source,
                "Vụ việc tạo nhanh",
                None,
                &ledger
            ),
            Err(StoreError::Io(_))
        ));
        assert_eq!(store.load().unwrap().cases.len(), 1);
        assert!(store.numbered_documents().unwrap().is_empty());
        fs::remove_file(directory.path().join("vu-viec")).unwrap();

        let saved = store.save_numbered_document(document, &source).unwrap();
        assert!(saved.numbered_at.is_some());
        assert_eq!(saved.kind, Some(NumberedDocumentKind::Minutes));
        assert_eq!(
            saved.attachment_id,
            Some(store.load().unwrap().cases[0].attachments[0].id)
        );
        let book = store.create_document_book(" Sổ 2027 ").unwrap();
        assert_eq!(store.document_books().unwrap()[0], book);
        assert_eq!(book.code, "S002");
        assert_eq!(book.name, "Sổ 2027");
        assert!(matches!(
            store.create_document_book("Sổ 2027"),
            Err(StoreError::DuplicateDocumentBookName)
        ));
        assert_eq!(store.next_document_number(book.id).unwrap(), 1);
        let other_source = directory.path().join("van-ban-khac.pdf");
        fs::write(&other_source, b"other pdf bytes").unwrap();
        let other = store
            .save_numbered_document(
                NumberedDocument {
                    id: Id::new_v4(),
                    book_id: book.id,
                    ..saved.clone()
                },
                &other_source,
            )
            .unwrap();
        assert_ne!(other.relative_path, saved.relative_path);
        assert_eq!(store.next_document_number(book.id).unwrap(), 2);
        assert!(matches!(
            store.save_numbered_document(
                NumberedDocument {
                    id: Id::new_v4(),
                    ..other.clone()
                },
                &other_source
            ),
            Err(StoreError::DuplicateDocumentNumber)
        ));
        assert_eq!(
            store
                .next_document_number(DEFAULT_DOCUMENT_BOOK_ID)
                .unwrap(),
            2
        );
        assert!(
            !store
                .document_number_available(DEFAULT_DOCUMENT_BOOK_ID, 1, Some('A'), None)
                .unwrap()
        );
        let path = directory.path().join(&saved.relative_path);
        assert!(path.is_file());
        assert_eq!(store.load().unwrap().cases[0].attachments.len(), 2);
        let mut edited = saved.clone();
        edited.relative_path.clear();
        edited.number = 3;
        edited.suffix = Some('b');
        edited.kind = Some(NumberedDocumentKind::SanctionDecision);
        edited.numbered_at = None;
        store.update_numbered_document(&edited, None).unwrap();
        let edited = store
            .numbered_documents()
            .unwrap()
            .into_iter()
            .find(|document| document.id == saved.id)
            .unwrap();
        assert_eq!(edited.display_number(), "3/b");
        assert_eq!(edited.kind, Some(NumberedDocumentKind::SanctionDecision));
        assert_eq!(edited.numbered_at, saved.numbered_at);
        assert_eq!(edited.relative_path, saved.relative_path);
        assert_eq!(edited.attachment_id, saved.attachment_id);
        assert!(
            store.load().unwrap().cases[0].attachments[0]
                .folio
                .is_empty()
        );

        let replacement_source = directory.path().join("thay-the.pdf");
        fs::write(&replacement_source, b"replacement").unwrap();
        store
            .update_numbered_document(&edited, Some(&replacement_source))
            .unwrap();
        let replaced = store
            .numbered_documents()
            .unwrap()
            .into_iter()
            .find(|document| document.id == saved.id)
            .unwrap();
        assert_eq!(replaced.attachment_id, saved.attachment_id);
        assert_eq!(replaced.numbered_at, saved.numbered_at);
        assert_eq!(replaced.kind, edited.kind);
        let replacement_path = directory.path().join(&replaced.relative_path);
        assert_eq!(fs::read(&replacement_path).unwrap(), b"replacement");
        assert!(!path.exists());
        store.delete_numbered_document(saved.id).unwrap();
        assert!(!replacement_path.exists());
        let ledger = store.load().unwrap();
        assert_eq!(ledger.cases[0].attachments.len(), 1);
        assert_eq!(ledger.cases[0].attachments[0].name, "van-ban-khac.pdf");
        assert_eq!(
            fs::read(directory.path().join(&other.relative_path)).unwrap(),
            b"other pdf bytes"
        );
        assert_eq!(store.numbered_documents().unwrap(), vec![other]);
        assert_eq!(
            store
                .next_document_number(DEFAULT_DOCUMENT_BOOK_ID)
                .unwrap(),
            1
        );
    }

    #[test]
    fn legacy_documents_keep_their_number_and_path_in_the_default_book() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let id = Id::new_v4();
        let case_id = Id::new_v4();
        let attachment_id = Id::new_v4();
        let db = open(store.path()).unwrap();
        db.execute_batch(
            "DROP TABLE numbered_documents;
             DROP TABLE document_books;
             CREATE TABLE numbered_documents (
                 id TEXT PRIMARY KEY, case_id TEXT NOT NULL, number INTEGER NOT NULL,
                 suffix TEXT NOT NULL, issue_date TEXT NOT NULL, summary TEXT NOT NULL,
                 notes TEXT NOT NULL, file_name TEXT NOT NULL, relative_path TEXT NOT NULL
             );",
        )
        .unwrap();
        let path = "vu-viec/VV-1/1-a.pdf";
        db.execute(
            "INSERT INTO attachments(id,case_id,payload,relative_path) VALUES (?1,?2,?3,?4)",
            params![
                attachment_id.to_string(),
                case_id.to_string(),
                b"legacy bytes",
                path
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO numbered_documents VALUES (?1,?2,1,'a','2026-12-09','Trích yếu','','Tệp.pdf',?3)",
            params![id.to_string(), case_id.to_string(), path],
        ).unwrap();
        drop(db);

        for _ in 0..2 {
            let reopened = LocalStore::open_file(store.path()).unwrap();
            let books = reopened.document_books().unwrap();
            assert_eq!(books.len(), 1);
            assert_eq!(books[0].id, DEFAULT_DOCUMENT_BOOK_ID);
            assert_eq!(books[0].code, "S001");
            let documents = reopened.numbered_documents().unwrap();
            assert_eq!(documents[0].id, id);
            assert_eq!(documents[0].book_id, books[0].id);
            assert_eq!(documents[0].number, 1);
            assert_eq!(documents[0].suffix, Some('a'));
            assert_eq!(documents[0].relative_path, path);
            assert_eq!(documents[0].attachment_id, Some(attachment_id));
            assert!(documents[0].kind.is_none());
            assert!(documents[0].numbered_at.is_none());
            assert_eq!(reopened.next_document_number(books[0].id).unwrap(), 2);
        }
    }

    #[test]
    fn adds_short_codes_to_existing_books_in_creation_order() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let existing = store.create_document_book("Sổ hiện hành").unwrap();
        open(store.path())
            .unwrap()
            .execute("ALTER TABLE document_books DROP COLUMN code", [])
            .unwrap();

        let reopened = LocalStore::open_file(store.path()).unwrap();
        let books = reopened.document_books().unwrap();
        assert_eq!(books[0], existing);
        assert_eq!(books[0].code, "S002");
        assert_eq!(books[1].code, "S001");
        let new_book = reopened.create_document_book("Sổ tiếp theo").unwrap();
        assert_eq!(new_book.code, "S003");
        assert_eq!(reopened.next_document_number(new_book.id).unwrap(), 1);

        open(reopened.path())
            .unwrap()
            .execute(
                "UPDATE document_books SET name = 'Tên mới' WHERE id = ?1",
                [existing.id.to_string()],
            )
            .unwrap();
        let books = LocalStore::open_file(reopened.path())
            .unwrap()
            .document_books()
            .unwrap();
        assert_eq!(books[1].id, existing.id);
        assert_eq!(books[1].code, existing.code);
        assert_eq!(books[1].name, "Tên mới");
    }

    #[test]
    fn stops_creating_books_at_the_four_character_limit() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        open(store.path())
            .unwrap()
            .execute(
                "INSERT INTO document_books(created_order, id, name) VALUES (998, ?1, 'Sổ 998')",
                [Id::new_v4().to_string()],
            )
            .unwrap();
        assert_eq!(store.create_document_book("Sổ cuối").unwrap().code, "S999");
        assert!(matches!(
            store.create_document_book("Sổ vượt giới hạn"),
            Err(StoreError::DocumentBookLimit)
        ));
    }

    #[test]
    fn discards_quick_case_even_when_it_has_a_selected_subject() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let ledger = demo::ledger();
        let subject_id = ledger.subjects[0].id;
        let case = store
            .create_incomplete_case("Vụ việc nhanh", Some(subject_id), &ledger)
            .unwrap();
        assert_eq!(case.parties[0].id, subject_id);
        store.discard_incomplete_case(case.id).unwrap();
        assert!(store.load().unwrap().cases.is_empty());
    }

    #[test]
    fn copies_case_and_subject_document_folders_with_the_database() {
        let source_dir = tempfile::tempdir().unwrap();
        let target_dir = tempfile::tempdir().unwrap();
        let store = LocalStore::open(source_dir.path()).unwrap();
        let case_file = source_dir.path().join("vu-viec/VV-000001/scan.pdf");
        let subject_file = source_dir.path().join("doi-tuong/DT-000001/id.png");
        fs::create_dir_all(case_file.parent().unwrap()).unwrap();
        fs::create_dir_all(subject_file.parent().unwrap()).unwrap();
        fs::write(&case_file, b"case document").unwrap();
        fs::write(&subject_file, b"subject document").unwrap();

        let copied = store.copy_to_directory(target_dir.path()).unwrap();

        assert!(copied.path().is_file());
        assert_eq!(
            fs::read(target_dir.path().join("vu-viec/VV-000001/scan.pdf")).unwrap(),
            b"case document"
        );
        assert_eq!(
            fs::read(target_dir.path().join("doi-tuong/DT-000001/id.png")).unwrap(),
            b"subject document"
        );
    }

    #[test]
    fn subject_files_are_saved_in_the_subject_folder_and_can_be_removed() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let subject = demo::ledger().subjects.remove(0);
        let subject = store.save_subject(subject).unwrap();
        let first = directory.path().join("first.pdf");
        let second = directory.path().join("second.png");
        fs::write(&first, b"first file").unwrap();
        fs::write(&second, b"second file").unwrap();

        store.attach_subject_file(subject.id, &first).unwrap();
        store.attach_subject_file(subject.id, &second).unwrap();
        let files = store.subject_files(subject.id).unwrap();
        assert_eq!(files.len(), 2);
        assert!(
            files
                .iter()
                .all(|(_, _, path)| path.starts_with(&format!("doi-tuong/{}/", subject.code)))
        );
        let (file_id, _, relative_path) = files[0].clone();
        let absolute_path = directory.path().join(relative_path);
        assert!(absolute_path.is_file());
        store.delete_subject_file(file_id).unwrap();
        assert!(!absolute_path.exists());
        assert_eq!(store.subject_files(subject.id).unwrap().len(), 1);
    }

    #[test]
    fn case_attachments_are_written_to_the_case_folder_and_remain_exportable() {
        let directory = tempfile::tempdir().unwrap();
        let store = LocalStore::open(directory.path()).unwrap();
        let mut ledger = demo::ledger();
        let mut case = ledger.cases.remove(0);
        case.name = "Vụ việc thử nghiệm".into();
        {
            let db = open(store.path()).unwrap();
            for subject in &ledger.subjects {
                db.execute(
                    "INSERT INTO subjects(id,code,identity_number,payload) VALUES (?1,?2,'',?3)",
                    params![
                        subject.id.to_string(),
                        subject.code,
                        serde_json::to_string(subject).unwrap()
                    ],
                )
                .unwrap();
            }
            db.execute(
                "INSERT INTO cases(id,code,payload) VALUES (?1,?2,?3)",
                params![
                    case.id.to_string(),
                    case.code,
                    serde_json::to_string(&case).unwrap()
                ],
            )
            .unwrap();
        }
        ledger.cases.push(case.clone());
        let source = directory.path().join("minutes.pdf");
        fs::write(&source, b"minutes").unwrap();

        let saved = store
            .attach_file(case, &source, "Biên bản".into(), "01".into(), &ledger)
            .unwrap();
        let attachment = saved.attachments.last().unwrap();
        let relative_path: String = open(store.path())
            .unwrap()
            .query_row(
                "SELECT relative_path FROM attachments WHERE id=?1",
                [attachment.id.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert!(relative_path.starts_with(&format!("vu-viec/{}/", saved.code)));
        assert_eq!(
            fs::read(directory.path().join(&relative_path)).unwrap(),
            b"minutes"
        );
        let exported = directory.path().join("exported.pdf");
        store
            .extract_file(saved.id, attachment.id, &exported)
            .unwrap();
        assert_eq!(fs::read(exported).unwrap(), b"minutes");
        store.delete_case_file(saved.id, attachment.id).unwrap();
        store.retry_case_file_cleanup().unwrap();
        assert!(!directory.path().join(relative_path).exists());
        assert!(source.exists());
        let id = saved.id;
        assert!(
            store
                .save_case(saved, &ledger)
                .unwrap()
                .attachments
                .is_empty()
        );
        assert!(
            store
                .load()
                .unwrap()
                .case(id)
                .unwrap()
                .attachments
                .is_empty()
        );
    }
}
