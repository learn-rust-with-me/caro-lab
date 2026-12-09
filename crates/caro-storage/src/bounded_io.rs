//! Bounded reads for untrusted persisted JSON. Limits include physical delimiters.
//! Callers must abort a scan on an oversized line, not parse its truncated prefix.
use crate::{data_transfer, path_guard};
use std::{
    io::{self, BufRead, Read},
    path::Path,
};

pub const MAX_JSONL_BYTES: usize = 1024 * 1024;

fn oversized() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Oversized persisted JSON; source retained",
    )
}

/// True for a nonempty physical read (including a blank newline).
/// Accept a final unterminated line, as legacy history did.
/// At most limit + 1 bytes are accumulated before rejecting an oversized line.
pub(crate) fn line(reader: &mut impl BufRead, buffer: &mut Vec<u8>) -> io::Result<bool> {
    buffer.clear();
    let n = reader
        .take(MAX_JSONL_BYTES as u64 + 1)
        .read_until(b'\n', buffer)?;
    if n > MAX_JSONL_BYTES {
        return Err(oversized());
    }
    Ok(n != 0)
}

/// Check existing managed directories before opening a file beneath them.
/// Missing paths are allowed. This is a non-atomic, best-effort check,
/// not a substitute for an owned root and cooperating writers.
pub fn check_data_directory(path: &Path) -> io::Result<()> {
    path_guard::directory(path)
}

/// Open an ordinary data file after checking its immediate parent.
/// The caller must check any additional managed ancestor components.
pub fn open_data_file(path: &Path) -> io::Result<std::fs::File> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        check_data_directory(parent)?;
    }
    data_transfer::regular(path)
}

/// Bound the Rust-owned TEXT copy before allocating it. SQLite may already
/// have materialized the value internally; this is not a SQLite heap limit.
pub(crate) fn sqlite_text(
    row: &rusqlite::Row<'_>,
    column: usize,
    limit: usize,
) -> rusqlite::Result<String> {
    use rusqlite::types::{Type, ValueRef};
    let value = row.get_ref(column)?;
    let ValueRef::Text(bytes) = value else {
        return Err(rusqlite::Error::InvalidColumnType(
            column,
            format!("column {column}"),
            value.data_type(),
        ));
    };
    if bytes.len() > limit {
        return Err(rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Text,
            Box::new(oversized()),
        ));
    }
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(e)))
}

pub(crate) fn encode_json<T: serde::Serialize>(value: &T, limit: usize) -> io::Result<String> {
    let payload = serde_json::to_string(value).map_err(io::Error::other)?;
    if payload.len() > limit {
        return Err(oversized());
    }
    Ok(payload)
}

/// Read an ordinary local file with an explicit byte limit. Check both
/// metadata and actual bytes, including files that grow after metadata lookup.
/// Inherits path_guard's trusted-directory and non-atomic metadata assumptions.
pub fn read_bounded_file(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let file = open_data_file(path)?;
    let limit_u64 = u64::try_from(limit).map_err(io::Error::other)?;
    let allowance = limit_u64.checked_add(1).ok_or_else(oversized)?;
    if file.metadata()?.len() > limit_u64 {
        return Err(oversized());
    }
    let mut bytes = Vec::new();
    file.take(allowance).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(oversized());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn accepts_exact_physical_limit_and_preserves_next_line() {
        let mut input = vec![b' '; MAX_JSONL_BYTES - 1];
        input.extend_from_slice(b"\n{}\n");
        let mut reader = Cursor::new(input);
        let mut buffer = Vec::new();
        assert!(line(&mut reader, &mut buffer).unwrap());
        assert_eq!(buffer.len(), MAX_JSONL_BYTES);
        assert!(line(&mut reader, &mut buffer).unwrap());
        assert_eq!(buffer, b"{}\n");
        assert!(!line(&mut reader, &mut buffer).unwrap());
        assert!(buffer.is_empty());
    }

    #[test]
    fn oversized_line_stops_after_limit_plus_one() {
        let mut reader = Cursor::new(vec![b'x'; MAX_JSONL_BYTES * 2]);
        let mut buffer = Vec::new();
        assert_eq!(
            line(&mut reader, &mut buffer).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(buffer.len(), MAX_JSONL_BYTES + 1);
        assert_eq!(reader.position(), (MAX_JSONL_BYTES + 1) as u64);
    }

    #[test]
    fn accepts_blank_crlf_and_unterminated_tail() {
        let mut reader = Cursor::new(b"\n{}\r\n{}");
        let mut buffer = Vec::new();
        for expected in [b"\n".as_slice(), b"{}\r\n".as_slice(), b"{}".as_slice()] {
            assert!(line(&mut reader, &mut buffer).unwrap());
            assert_eq!(buffer, expected);
        }
        assert!(!line(&mut reader, &mut buffer).unwrap());
    }

    #[test]
    fn sqlite_text_checks_utf8_bytes_and_rejects_non_text() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        let text = db
            .query_row("SELECT ?1", ["é"], |row| sqlite_text(row, 0, 2))
            .unwrap();
        assert_eq!(text, "é");
        assert!(db
            .query_row("SELECT ?1", ["é"], |row| sqlite_text(row, 0, 1))
            .is_err());
        assert!(db
            .query_row("SELECT CAST(X'FF' AS TEXT)", [], |row| sqlite_text(
                row, 0, 10
            ))
            .is_err());
        assert!(db
            .query_row("SELECT X'7B7D'", [], |row| sqlite_text(row, 0, 10))
            .is_err());
    }

    #[test]
    fn serialized_json_limit_includes_escaping() {
        assert_eq!(encode_json(&"a", 3).unwrap(), "\"a\"");
        assert!(encode_json(&"a", 2).is_err());
        assert!(encode_json(&"\n", 3).is_err());
    }

    #[test]
    fn bounded_file_checks_exact_and_oversized_lengths() {
        let dir = std::env::temp_dir().join(crate::test_id());
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("slot.json");
        std::fs::write(&path, b"1234").unwrap();
        assert_eq!(read_bounded_file(&path, 4).unwrap(), b"1234");
        assert_eq!(
            read_bounded_file(&path, 3).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"1234");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
