//! Zips: .pkpass passes, .pkpasses bundles, Plenty Wallet's own backup and Catima's (with or without its AES
//! password), read with 0.20.4's limits so a small file can't unpack into gigabytes, and written.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

/// The most one pass unpacks to (30 MB).
pub const PASS_LIMIT: u64 = 30 * 1024 * 1024;
/// The most a .pkpasses bundle unpacks to (200 MB).
pub const BUNDLE_LIMIT: u64 = 200 * 1024 * 1024;
/// The most files in a zip.
pub const MAX_FILES: usize = 20_000;

/// Why a zip couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipProblem {
    /// Not a zip at all, or broken.
    NotZip,
    /// It has a password, and none (or the wrong one) was given.
    NeedsPassword,
    /// It unpacks to more than the limit.
    TooBig,
    /// More than [`MAX_FILES`] files.
    TooMany,
}

/// Starts like a zip ("PK").
pub fn is_zip(b: &[u8]) -> bool {
    b.len() > 4 && b.starts_with(b"PK")
}

/// Every file in a zip, by name in its order (folders left out), opened with `password` if it has one, unpacking
/// to no more than `limit` in all.
pub fn unzip(
    bytes: &[u8],
    limit: u64,
    password: Option<&str>,
) -> Result<Vec<(String, Vec<u8>)>, ZipProblem> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ZipProblem::NotZip)?;
    let mut out = Vec::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let pw = password.filter(|p| !p.is_empty());
        let locked = matches!(
            z.by_index(i),
            Err(zip::result::ZipError::InvalidPassword
                | zip::result::ZipError::UnsupportedArchive(_))
        );
        let file = match (locked, pw) {
            (false, _) => z.by_index(i),
            (true, None) => return Err(ZipProblem::NeedsPassword),
            (true, Some(p)) => z.by_index_decrypt(i, p.as_bytes()),
        };
        let mut file = match file {
            Ok(f) => f,
            Err(zip::result::ZipError::InvalidPassword) => return Err(ZipProblem::NeedsPassword),
            Err(_) => return Err(ZipProblem::NotZip),
        };
        if file.is_dir() {
            continue;
        }
        if out.len() >= MAX_FILES {
            return Err(ZipProblem::TooMany);
        }
        let name = String::from_utf8_lossy(file.name_raw()).to_string();
        let left = limit.saturating_sub(total);
        let mut data = Vec::new();
        let read = file
            .by_ref()
            .take(left.saturating_add(1))
            .read_to_end(&mut data);
        match read {
            Ok(_) => {}
            Err(_) if pw.is_some() => return Err(ZipProblem::NeedsPassword),
            Err(_) => return Err(ZipProblem::NotZip),
        }
        total += data.len() as u64;
        if total > limit {
            return Err(ZipProblem::TooBig);
        }
        out.push((name.strip_prefix('/').unwrap_or(&name).to_string(), data));
    }
    Ok(out)
}

/// The names in a zip, without unpacking anything (an empty list for a broken zip).
pub fn names(bytes: &[u8]) -> Option<Vec<String>> {
    let z = ZipArchive::new(Cursor::new(bytes)).ok()?;
    Some(
        z.file_names()
            .filter_map(|n| n.ok().map(|n| n.to_string()))
            .collect(),
    )
}

/// A zip of these files, in order, deflated; each locked with AES-256 when a password is given (as Zip4j did
/// for Catima's backups).
pub fn zip(files: &[(String, Vec<u8>)], password: Option<&str>) -> Option<Vec<u8>> {
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    let pw = password.filter(|p| !p.is_empty());
    for (name, data) in files {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let options = match pw {
            Some(p) => options.with_aes_encryption(AesMode::Aes256, p),
            None => options,
        };
        w.start_file(name.as_str(), options).ok()?;
        w.write_all(data).ok()?;
    }
    Some(w.finish().ok()?.into_inner())
}

/// The file called `name`.
pub fn get<'a>(files: &'a [(String, Vec<u8>)], name: &str) -> Option<&'a [u8]> {
    files
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, d)| d.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: &str, d: &[u8]) -> (String, Vec<u8>) {
        (n.to_string(), d.to_vec())
    }

    #[test]
    fn both_ways() {
        let z = zip(
            &[f("pass.json", b"{}"), f("en.lproj/pass.strings", b"x")],
            None,
        )
        .unwrap();
        assert!(is_zip(&z));
        let back = unzip(&z, PASS_LIMIT, None).unwrap();
        assert_eq!(
            back,
            [f("pass.json", b"{}"), f("en.lproj/pass.strings", b"x")]
        );
        assert_eq!(get(&back, "pass.json"), Some(&b"{}"[..]));
        assert_eq!(names(&z).unwrap(), ["pass.json", "en.lproj/pass.strings"]);
    }

    #[test]
    fn locked() {
        let z = zip(&[f("catima.csv", b"2\r\n")], Some("hunter2")).unwrap();
        assert_eq!(unzip(&z, PASS_LIMIT, None), Err(ZipProblem::NeedsPassword));
        assert_eq!(
            unzip(&z, PASS_LIMIT, Some("")),
            Err(ZipProblem::NeedsPassword)
        );
        assert_eq!(
            unzip(&z, PASS_LIMIT, Some("wrong")),
            Err(ZipProblem::NeedsPassword)
        );
        assert_eq!(
            unzip(&z, PASS_LIMIT, Some("hunter2")).unwrap(),
            [f("catima.csv", b"2\r\n")]
        );
    }

    #[test]
    fn limits_and_broken_files() {
        let big = vec![0u8; 5000];
        let z = zip(&[f("a", &big)], None).unwrap();
        assert_eq!(unzip(&z, 4999, None), Err(ZipProblem::TooBig));
        assert!(unzip(&z, 5000, None).is_ok());
        assert_eq!(
            unzip(b"PK\x03\x04 broken", PASS_LIMIT, None),
            Err(ZipProblem::NotZip)
        );
        assert_eq!(unzip(b"", PASS_LIMIT, None), Err(ZipProblem::NotZip));
        assert!(!is_zip(b"PK"));
        assert!(names(b"nope").is_none());
    }
}
