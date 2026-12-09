use crate::domain::{
    Attachment, Case, FieldError, Id, Ledger, Subject, SubjectSnapshot, validate_case,
    validate_subject,
};
use rusqlite::{Connection, OpenFlags, params};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Hồ sơ không còn trong sổ.")]
    NotFound,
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
}

pub type Result<T> = std::result::Result<T, StoreError>;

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
            CREATE TABLE IF NOT EXISTS attachments (id TEXT PRIMARY KEY, case_id TEXT NOT NULL, payload BLOB NOT NULL);")?;
        migrate_business_codes(&mut db)?;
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
        let integrity: String = connection
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(|_| StoreError::NotAppDatabase)?;
        if integrity != "ok" {
            return Err(StoreError::NotAppDatabase);
        }
        for (table, expected) in [
            ("subjects", &["id", "payload"][..]),
            ("cases", &["id", "payload"][..]),
            ("attachments", &["id", "case_id", "payload"][..]),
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
        migrate_business_codes(&mut connection)?;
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
        Ok(Self { path })
    }

    pub fn load(&self) -> Result<Ledger> {
        let db = open(&self.path)?;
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
        let payload = serde_json::to_string(&subject)?;
        let identity_number = match &subject.profile {
            crate::domain::SubjectProfile::Individual(person) => person.identity_number.as_str(),
            crate::domain::SubjectProfile::Organization(_) => "",
        };
        let db = open(&self.path)?;
        if !identity_number.is_empty() {
            let duplicate: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM subjects WHERE identity_number=?1 AND id<>?2)",
                params![identity_number, subject.id.to_string()],
                |row| row.get(0),
            )?;
            if duplicate {
                return Err(StoreError::DuplicateIdentity);
            }
        }
        db.execute("INSERT INTO subjects(id,code,identity_number,payload) VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET code=excluded.code,identity_number=excluded.identity_number,payload=excluded.payload",
            params![subject.id.to_string(), subject.code, identity_number, payload])?;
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
        let payload = serde_json::to_string(&case)?;
        open(&self.path)?.execute("INSERT INTO cases(id,code,payload) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET code=excluded.code,payload=excluded.payload",
            params![case.id.to_string(), case.code, payload])?;
        Ok(case)
    }

    pub fn delete_subject_by_code(&self, code: &str) -> Result<()> {
        let changed = open(&self.path)?.execute("DELETE FROM subjects WHERE code=?1", [code])?;
        if changed == 0 {
            return Err(StoreError::NotFound);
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

    pub fn attach_file(
        &self,
        mut case: Case,
        source: &Path,
        kind: String,
        folio: String,
        ledger: &Ledger,
    ) -> Result<Case> {
        let bytes = fs::read(source)?;
        if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
            return Err(StoreError::AttachmentSize);
        }
        let document = Attachment {
            id: Id::new_v4(),
            name: source.file_name().map_or_else(
                || "Tài liệu".into(),
                |name| name.to_string_lossy().into_owned(),
            ),
            document_type: kind,
            folio,
            bytes: bytes.len() as u64,
            sha256: String::new(),
        };
        let attachment_id = document.id.to_string();
        case.attachments.push(document);
        let case = self.save_case(case, ledger)?;
        open(&self.path)?.execute(
            "INSERT INTO attachments(id,case_id,payload) VALUES (?1,?2,?3)",
            params![attachment_id, case.id.to_string(), bytes],
        )?;
        Ok(case)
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
}

fn open(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?)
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
        case.parties = case
            .parties
            .iter()
            .map(|party| {
                subjects_by_id
                    .get(&party.id.to_string())
                    .map(SubjectSnapshot::from)
                    .ok_or(StoreError::NotFound)
            })
            .collect::<Result<Vec<_>>>()?;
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
}
