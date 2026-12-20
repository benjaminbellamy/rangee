//! Films among the files of a card: which files are films, and when one
//! was recorded.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::{Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};

use crate::names::split_extension;

/// Only the MP4 of a Fujifilm camera has been tested against a real file.
pub const FILM_EXTENSIONS: [&str; 5] = ["mp4", "mov", "avi", "m4v", "mts"];

/// Whether a file is a film, by its name.
pub fn is_film(name: &str) -> bool {
    split_extension(name)
        .1
        .is_some_and(|extension| FILM_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// When a film was recorded, in the time of this computer; `None` when the
/// file does not say. Only failures to read the file are errors.
///
/// The file gives a UTC time and not where it was recorded, so a film made
/// in another time zone than this computer's is off by the difference.
pub fn recorded_at(path: &Path) -> io::Result<Option<NaiveDateTime>> {
    let utc = recorded_at_utc(&mut File::open(path)?)?;
    Ok(utc.map(|utc| {
        Utc.from_utc_datetime(&utc)
            .with_timezone(&Local)
            .naive_local()
    }))
}

/// The UTC time an MP4 or MOV file says it was made at, in the header of
/// its `moov` box; `None` for any other file, and for one that leaves that
/// time at zero.
pub fn recorded_at_utc(file: &mut (impl Read + Seek)) -> io::Result<Option<NaiveDateTime>> {
    let mut at = 0u64;
    // Where the `moov` box ends, once inside it.
    let mut end = None;
    while end.is_none_or(|end| at < end) {
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0u8; 16];
        if !filled(file, &mut header[..8])? {
            return Ok(None);
        }
        let mut size = u64::from(u32::from_be_bytes([
            header[0], header[1], header[2], header[3],
        ]));
        let mut header_len = 8;
        // A size of 1 says the real one follows, on eight bytes.
        if size == 1 {
            if !filled(file, &mut header[8..])? {
                return Ok(None);
            }
            size = u64::from_be_bytes(header[8..].try_into().expect("eight bytes"));
            header_len = 16;
        }
        match &header[4..8] {
            b"moov" => {
                // A size of 0 says the box runs to the end of the file.
                end = Some(if size == 0 { u64::MAX } else { at + size });
                at += header_len;
                continue;
            }
            b"mvhd" => {
                // One byte of version, three of flags, then the time: on
                // eight bytes in version 1, on four otherwise.
                let mut start = [0u8; 12];
                if !filled(file, &mut start)? {
                    return Ok(None);
                }
                let seconds = if start[0] == 1 {
                    u64::from_be_bytes(start[4..].try_into().expect("eight bytes"))
                } else {
                    u64::from(u32::from_be_bytes([start[4], start[5], start[6], start[7]]))
                };
                return Ok(since_1904(seconds));
            }
            _ => {}
        }
        // Not a file made of boxes, or a box that runs to the end.
        if size < header_len {
            return Ok(None);
        }
        at += size;
    }
    Ok(None)
}

/// Fills the buffer from the file; false when the file ends before.
fn filled(file: &mut impl Read, buffer: &mut [u8]) -> io::Result<bool> {
    match file.read_exact(buffer) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

/// These files count time in seconds from the start of 1904.
fn since_1904(seconds: u64) -> Option<NaiveDateTime> {
    if seconds == 0 {
        return None;
    }
    NaiveDate::from_ymd_opt(1904, 1, 1)?
        .and_hms_opt(0, 0, 0)?
        .checked_add_signed(TimeDelta::try_seconds(i64::try_from(seconds).ok()?)?)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn boxed(kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let mut bytes = ((content.len() + 8) as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(kind);
        bytes.extend_from_slice(content);
        bytes
    }

    /// A film as a camera writes it, whose header says it was made
    /// `seconds` after the start of 1904.
    fn film(seconds: u32) -> Vec<u8> {
        let mut header = vec![0u8; 4];
        header.extend_from_slice(&seconds.to_be_bytes());
        header.extend_from_slice(&[0u8; 92]);
        let mut bytes = boxed(b"ftyp", b"mp42\0\0\0\0mp42");
        bytes.extend(boxed(b"moov", &boxed(b"mvhd", &header)));
        bytes.extend(boxed(b"mdat", &[7u8; 40]));
        bytes
    }

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn a_file_is_a_film_when_its_name_ends_like_one_whatever_the_case() {
        assert!(is_film("DSCF9573.MP4"));
        assert!(is_film("clip.mov"));
        assert!(!is_film("DSCF9573.JPG"));
        assert!(!is_film("mp4"));
    }

    #[test]
    fn the_time_a_film_was_made_is_read_from_its_header() {
        // What the X-T4 wrote in DSCF9573.MP4.
        let seconds = (at("2026-06-20 14:31:48") - at("1904-01-01 00:00:00")).num_seconds();
        let found = recorded_at_utc(&mut Cursor::new(film(seconds as u32))).unwrap();
        assert_eq!(found, Some(at("2026-06-20 14:31:48")));
    }

    #[test]
    fn the_time_is_found_when_the_header_comes_after_the_pictures() {
        let mut bytes = boxed(b"ftyp", b"mp42\0\0\0\0mp42");
        bytes.extend(boxed(b"mdat", &[7u8; 40]));
        let mut header = vec![1u8, 0, 0, 0];
        header.extend_from_slice(&86_400u64.to_be_bytes());
        header.extend_from_slice(&[0u8; 100]);
        bytes.extend(boxed(b"moov", &boxed(b"mvhd", &header)));
        let found = recorded_at_utc(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(found, Some(at("1904-01-02 00:00:00")));
    }

    #[test]
    fn a_film_that_leaves_its_time_at_zero_has_none() {
        assert_eq!(recorded_at_utc(&mut Cursor::new(film(0))).unwrap(), None);
    }

    #[test]
    fn a_file_that_is_not_made_of_boxes_has_no_time() {
        for bytes in [
            &b"RIFF\x10\0\0\0AVI LIST"[..],
            &b""[..],
            &[0xFFu8; 64][..],
            &[0u8; 64][..],
        ] {
            assert_eq!(recorded_at_utc(&mut Cursor::new(bytes)).unwrap(), None);
        }
    }

    #[test]
    fn a_film_cut_short_has_no_time() {
        let bytes = film(1000);
        // Cut inside the header of the `moov` box.
        assert_eq!(
            recorded_at_utc(&mut Cursor::new(&bytes[..40])).unwrap(),
            None
        );
    }
}
