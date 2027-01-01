use libsqlite3_sys as sql;
use std::{
    ffi::{CStr, CString},
    path::Path,
    ptr, slice,
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    None,
    Whole(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl From<i64> for Cell {
    fn from(number: i64) -> Self {
        Self::Whole(number)
    }
}

impl From<f64> for Cell {
    fn from(number: f64) -> Self {
        Self::Real(number)
    }
}

impl From<&str> for Cell {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<Vec<u8>> for Cell {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(bytes)
    }
}

impl Cell {
    pub fn whole(&self) -> i64 {
        match self {
            Self::Whole(number) => *number,
            _ => 0,
        }
    }

    pub fn real(&self) -> f64 {
        match self {
            Self::Real(number) => *number,
            Self::Whole(number) => *number as f64,
            _ => 0.,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Bytes(bytes) => bytes,
            _ => &[],
        }
    }
}

pub type Rows = Vec<Vec<Cell>>;

#[derive(Debug)]
pub struct Fault {
    code: i32,
    text: String,
}

impl Fault {
    pub fn new(code: i32, text: impl ToString) -> Self {
        Self {
            code,
            text: text.to_string(),
        }
    }

    fn corrupt(text: &str) -> Self {
        Self::new(sql::SQLITE_CORRUPT, text)
    }

    pub fn broken(&self) -> bool {
        matches!(
            self.code & 0xff,
            sql::SQLITE_ERROR | sql::SQLITE_CORRUPT | sql::SQLITE_NOTADB
        )
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl From<Fault> for String {
    fn from(fault: Fault) -> Self {
        fault.text
    }
}

pub struct Table(*mut sql::sqlite3);

struct Statement(*mut sql::sqlite3_stmt);

impl Drop for Statement {
    fn drop(&mut self) {
        unsafe { sql::sqlite3_finalize(self.0) };
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        unsafe { sql::sqlite3_close(self.0) };
    }
}

impl Table {
    pub fn open(file: &Path) -> Result<Self, Fault> {
        let name = file.to_str().and_then(|name| CString::new(name).ok());
        let name =
            name.ok_or_else(|| Fault::new(sql::SQLITE_CANTOPEN, "The path is not plain text."))?;
        let flags = sql::SQLITE_OPEN_READWRITE | sql::SQLITE_OPEN_CREATE;
        let mut table = Self(ptr::null_mut());
        let code =
            unsafe { sql::sqlite3_open_v2(name.as_ptr(), &raw mut table.0, flags, ptr::null()) };
        table.check(code)?;
        unsafe { sql::sqlite3_busy_timeout(table.0, PATIENCE.as_millis() as i32) };
        Ok(table)
    }

    pub fn sound(&self) -> Result<(), Fault> {
        let found = self.run("PRAGMA quick_check(1)", &[])?;
        match found.first().and_then(|row| row[0].text()) {
            Some("ok") => Ok(()),
            other => Err(Fault::corrupt(other.unwrap_or_default())),
        }
    }

    fn check(&self, code: i32) -> Result<(), Fault> {
        if matches!(code, sql::SQLITE_OK | sql::SQLITE_ROW | sql::SQLITE_DONE) {
            return Ok(());
        }
        let text = unsafe { CStr::from_ptr(sql::sqlite3_errmsg(self.0)) };
        Err(Fault::new(code, text.to_string_lossy()))
    }

    fn prepare(&self, order: &str) -> Result<Statement, Fault> {
        let mut made = Statement(ptr::null_mut());
        let length = i32::try_from(order.len()).map_err(|e| Fault::new(sql::SQLITE_TOOBIG, e))?;
        let code = unsafe {
            sql::sqlite3_prepare_v2(
                self.0,
                order.as_ptr().cast(),
                length,
                &raw mut made.0,
                ptr::null_mut(),
            )
        };
        self.check(code)?;
        Ok(made)
    }

    pub fn run(&self, order: &str, with: &[Cell]) -> Result<Rows, Fault> {
        let made = self.prepare(order)?;
        for (at, cell) in (1..).zip(with) {
            let code = unsafe {
                match cell {
                    Cell::None => sql::sqlite3_bind_null(made.0, at),
                    Cell::Whole(number) => sql::sqlite3_bind_int64(made.0, at, *number),
                    Cell::Real(number) => sql::sqlite3_bind_double(made.0, at, *number),
                    Cell::Text(text) => sql::sqlite3_bind_text64(
                        made.0,
                        at,
                        text.as_ptr().cast(),
                        text.len() as u64,
                        sql::SQLITE_TRANSIENT(),
                        sql::SQLITE_UTF8 as u8,
                    ),
                    Cell::Bytes(bytes) => sql::sqlite3_bind_blob64(
                        made.0,
                        at,
                        bytes.as_ptr().cast(),
                        bytes.len() as u64,
                        sql::SQLITE_TRANSIENT(),
                    ),
                }
            };
            self.check(code)?;
        }
        let mut rows = vec![];
        loop {
            let code = unsafe { sql::sqlite3_step(made.0) };
            self.check(code)?;
            if code != sql::SQLITE_ROW {
                return Ok(rows);
            }
            let count = unsafe { sql::sqlite3_column_count(made.0) };
            rows.push((0..count).map(|at| made.cell(at)).collect());
        }
    }

    pub fn together<T>(&self, work: impl FnOnce() -> Result<T, Fault>) -> Result<T, Fault> {
        self.run("BEGIN IMMEDIATE", &[])?;
        let done = work().and_then(|done| self.run("COMMIT", &[]).map(|_| done));
        if done.is_err() {
            let _ = self.run("ROLLBACK", &[]);
        }
        done
    }

    pub fn changed(&self) -> i32 {
        unsafe { sql::sqlite3_changes(self.0) }
    }

    pub fn last(&self) -> i64 {
        unsafe { sql::sqlite3_last_insert_rowid(self.0) }
    }
}

impl Statement {
    fn cell(&self, at: i32) -> Cell {
        unsafe {
            let bytes = |start: *const u8| {
                let length = sql::sqlite3_column_bytes(self.0, at) as usize;
                if start.is_null() {
                    &[][..]
                } else {
                    slice::from_raw_parts(start, length)
                }
            };
            match sql::sqlite3_column_type(self.0, at) {
                sql::SQLITE_INTEGER => Cell::Whole(sql::sqlite3_column_int64(self.0, at)),
                sql::SQLITE_FLOAT => Cell::Real(sql::sqlite3_column_double(self.0, at)),
                sql::SQLITE_TEXT => {
                    let text = bytes(sql::sqlite3_column_text(self.0, at));
                    Cell::Text(String::from_utf8_lossy(text).into_owned())
                }
                sql::SQLITE_BLOB => {
                    Cell::Bytes(bytes(sql::sqlite3_column_blob(self.0, at).cast()).to_vec())
                }
                _ => Cell::None,
            }
        }
    }
}
