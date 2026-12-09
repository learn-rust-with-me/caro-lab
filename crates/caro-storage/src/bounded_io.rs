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

/// Read an ordinary local file with an explicit byte limit. Check both
/// metadata and actual bytes, including files that grow after metadata lookup.
/// Inherits path_guard's trusted-directory and non-atomic metadata assumptions.
pub fn read_bounded_file(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        path_guard::directory(parent)?;
    }
    let file = data_transfer::regular(path)?;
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
