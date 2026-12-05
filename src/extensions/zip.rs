/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A reader for the ZIP archives inside extension packages.
//!
//! <https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT>
//!
//! It reads the central directory and supports the two methods extension
//! packages use: stored (0) and deflate (8). Every entry's size and CRC-32 are
//! checked. ZIP64, encryption and multi-disk archives are refused.

use std::fmt;
use std::io::Read;

use flate2::Crc;
use flate2::read::DeflateDecoder;

const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;
const CENTRAL_DIRECTORY_ENTRY: u32 = 0x0201_4b50;
const LOCAL_FILE_HEADER: u32 = 0x0403_4b50;
/// The largest total size of the files in one archive, to stop archives
/// that inflate without end.
const MAX_UNCOMPRESSED_TOTAL: u64 = 256 << 20;
/// The most a file's declared size can make the reader allocate up front.
const MAX_PREALLOCATION: usize = 16 << 20;
/// The shortest archive: an empty end-of-central-directory record.
const END_RECORD_LENGTH: usize = 22;

#[derive(Debug, Eq, PartialEq)]
pub enum ZipError {
    Truncated,
    NoEndOfCentralDirectory,
    BadSignature(&'static str),
    Unsupported(String),
    UnsafePath(String),
    Corrupt(String),
    TooLarge,
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZipError::Truncated => f.write_str("the archive is truncated"),
            ZipError::NoEndOfCentralDirectory => f.write_str("the archive has no directory"),
            ZipError::BadSignature(what) => write!(f, "bad {what} signature"),
            ZipError::Unsupported(what) => write!(f, "unsupported: {what}"),
            ZipError::UnsafePath(path) => write!(f, "unsafe path {path:?}"),
            ZipError::Corrupt(path) => write!(f, "{path} is corrupt"),
            ZipError::TooLarge => f.write_str("the archive is too large once inflated"),
        }
    }
}

impl std::error::Error for ZipError {}

/// One file read from an archive.
#[derive(Debug, Eq, PartialEq)]
pub struct ZipFile {
    /// The path inside the archive, with `/` separators.
    pub path: String,
    pub contents: Vec<u8>,
}

struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn at(data: &'a [u8], position: usize) -> Reader<'a> {
        Reader { data, position }
    }

    fn bytes(&mut self, length: usize) -> Result<&'a [u8], ZipError> {
        let end = self
            .position
            .checked_add(length)
            .filter(|&end| end <= self.data.len())
            .ok_or(ZipError::Truncated)?;
        let bytes = &self.data[self.position..end];
        self.position = end;
        Ok(bytes)
    }

    fn u16(&mut self) -> Result<u16, ZipError> {
        let bytes = self.bytes(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, ZipError> {
        let bytes = self.bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

/// Reads every file in `archive`. Directories are left out.
pub fn read_archive(archive: &[u8]) -> Result<Vec<ZipFile>, ZipError> {
    if archive.len() < END_RECORD_LENGTH {
        return Err(ZipError::NoEndOfCentralDirectory);
    }
    // The end record is 22 bytes plus a comment of up to 64 KiB.
    let search_start = archive.len().saturating_sub(END_RECORD_LENGTH + 0xFFFF);
    let end_record = (search_start..=archive.len() - END_RECORD_LENGTH)
        .rev()
        .find(|&position| archive[position..position + 4] == END_OF_CENTRAL_DIRECTORY.to_le_bytes())
        .ok_or(ZipError::NoEndOfCentralDirectory)?;

    let mut end = Reader::at(archive, end_record + 4);
    let disk = end.u16()?;
    let directory_disk = end.u16()?;
    let _entries_on_disk = end.u16()?;
    let entries = end.u16()?;
    let _directory_size = end.u32()?;
    let directory_offset = end.u32()?;
    if disk != 0 || directory_disk != 0 {
        return Err(ZipError::Unsupported("multi-disk archives".into()));
    }
    if entries == 0xFFFF || directory_offset == 0xFFFF_FFFF {
        return Err(ZipError::Unsupported("ZIP64".into()));
    }

    let mut files = Vec::with_capacity(entries.into());
    let mut total: u64 = 0;
    // Entries of a real archive do not overlap, so their compressed data
    // adds up to less than the archive. Entries that share compressed bytes
    // could otherwise make the reader inflate the same bytes many times.
    let mut compressed_total: u64 = 0;
    let mut directory = Reader::at(archive, directory_offset as usize);
    for _ in 0..entries {
        if directory.u32()? != CENTRAL_DIRECTORY_ENTRY {
            return Err(ZipError::BadSignature("central directory"));
        }
        let _made_by = directory.u16()?;
        let _needed = directory.u16()?;
        let flags = directory.u16()?;
        let method = directory.u16()?;
        let _time = directory.u16()?;
        let _date = directory.u16()?;
        let crc = directory.u32()?;
        let compressed_size = directory.u32()?;
        let size = directory.u32()?;
        let name_length = directory.u16()?;
        let extra_length = directory.u16()?;
        let comment_length = directory.u16()?;
        let _disk = directory.u16()?;
        let _internal = directory.u16()?;
        let _external = directory.u32()?;
        let local_offset = directory.u32()?;
        let name = directory.bytes(name_length.into())?;
        directory.bytes(usize::from(extra_length) + usize::from(comment_length))?;

        let path = String::from_utf8(name.to_vec())
            .map_err(|_| ZipError::Unsupported("a file name that is not UTF-8".into()))?;
        if flags & 1 != 0 {
            return Err(ZipError::Unsupported("encrypted entries".into()));
        }
        if path.ends_with('/') {
            continue;
        }
        check_path(&path)?;

        total += u64::from(size);
        compressed_total += u64::from(compressed_size);
        if total > MAX_UNCOMPRESSED_TOTAL || compressed_total > archive.len() as u64 {
            return Err(ZipError::TooLarge);
        }

        let mut local = Reader::at(archive, local_offset as usize);
        if local.u32()? != LOCAL_FILE_HEADER {
            return Err(ZipError::BadSignature("local file header"));
        }
        local.bytes(22)?;
        let local_name_length = local.u16()?;
        let local_extra_length = local.u16()?;
        local.bytes(usize::from(local_name_length) + usize::from(local_extra_length))?;
        let compressed = local.bytes(compressed_size as usize)?;

        let contents = match method {
            0 => compressed.to_vec(),
            8 => {
                let mut contents = Vec::with_capacity((size as usize).min(MAX_PREALLOCATION));
                DeflateDecoder::new(compressed)
                    .take(u64::from(size) + 1)
                    .read_to_end(&mut contents)
                    .map_err(|_| ZipError::Corrupt(path.clone()))?;
                contents
            },
            other => return Err(ZipError::Unsupported(format!("compression method {other}"))),
        };
        let mut checksum = Crc::new();
        checksum.update(&contents);
        if contents.len() != size as usize || checksum.sum() != crc {
            return Err(ZipError::Corrupt(path));
        }
        files.push(ZipFile { path, contents });
    }
    Ok(files)
}

/// Refuses paths that could escape the extension's directory.
fn check_path(path: &str) -> Result<(), ZipError> {
    let unsafe_path = path.starts_with('/') ||
        path.contains('\\') ||
        path.contains(':') ||
        path.split('/').any(|part| part == ".." || part.is_empty());
    if unsafe_path {
        return Err(ZipError::UnsafePath(path.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    use super::*;

    /// Builds an archive of `files`; deflated when `deflate` is set.
    pub(crate) fn build_archive(files: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut archive = Vec::new();
        let mut directory = Vec::new();
        for (path, contents) in files {
            let mut crc = Crc::new();
            crc.update(contents);
            let stored = if deflate {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(contents).unwrap();
                encoder.finish().unwrap()
            } else {
                contents.to_vec()
            };
            let method: u16 = if deflate { 8 } else { 0 };
            let offset = archive.len() as u32;
            let mut fields = Vec::new();
            fields.extend_from_slice(&20u16.to_le_bytes()); // version needed
            fields.extend_from_slice(&0u16.to_le_bytes()); // flags
            fields.extend_from_slice(&method.to_le_bytes());
            fields.extend_from_slice(&[0; 4]); // time and date
            fields.extend_from_slice(&crc.sum().to_le_bytes());
            fields.extend_from_slice(&(stored.len() as u32).to_le_bytes());
            fields.extend_from_slice(&(contents.len() as u32).to_le_bytes());
            fields.extend_from_slice(&(path.len() as u16).to_le_bytes());
            fields.extend_from_slice(&0u16.to_le_bytes()); // extra length

            archive.extend_from_slice(&LOCAL_FILE_HEADER.to_le_bytes());
            archive.extend_from_slice(&fields);
            archive.extend_from_slice(path.as_bytes());
            archive.extend_from_slice(&stored);

            directory.extend_from_slice(&CENTRAL_DIRECTORY_ENTRY.to_le_bytes());
            directory.extend_from_slice(&20u16.to_le_bytes()); // made by
            directory.extend_from_slice(&fields);
            directory.extend_from_slice(&[0; 6]); // comment length, disk, internal attributes
            directory.extend_from_slice(&[0; 4]); // external attributes
            directory.extend_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(path.as_bytes());
        }
        let directory_offset = archive.len() as u32;
        archive.extend_from_slice(&directory);
        archive.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
        archive.extend_from_slice(&[0; 4]); // disk numbers
        archive.extend_from_slice(&(files.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(files.len() as u16).to_le_bytes());
        archive.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        archive.extend_from_slice(&directory_offset.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes()); // comment length
        archive
    }

    /// Central directory entries that all point at the same file data are
    /// refused, rather than decoded once each.
    #[test]
    fn refuses_entries_sharing_file_data() {
        let single = build_archive(&[("a.txt", &[b'x'; 1000])], false);
        let entry_length = 46 + "a.txt".len();
        let directory_offset = single.len() - 22 - entry_length;
        let entry = &single[directory_offset..directory_offset + entry_length];
        let copies: u16 = 3;
        let mut archive = single[..directory_offset].to_vec();
        for _ in 0..copies {
            archive.extend_from_slice(entry);
        }
        archive.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
        archive.extend_from_slice(&[0; 4]);
        archive.extend_from_slice(&copies.to_le_bytes());
        archive.extend_from_slice(&copies.to_le_bytes());
        archive.extend_from_slice(&((entry_length as u32) * u32::from(copies)).to_le_bytes());
        archive.extend_from_slice(&(directory_offset as u32).to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(read_archive(&archive), Err(ZipError::TooLarge));
    }

    #[test]
    fn reads_stored_and_deflated_files() {
        for deflate in [false, true] {
            let archive = build_archive(
                &[("manifest.json", b"{}"), ("js/a.js", &[b'x'; 1000])],
                deflate,
            );
            let files = read_archive(&archive).unwrap();
            assert_eq!(files.len(), 2);
            assert_eq!(files[0].path, "manifest.json");
            assert_eq!(files[0].contents, b"{}");
            assert_eq!(files[1].contents, vec![b'x'; 1000]);
        }
    }

    #[test]
    fn rejects_unsafe_paths() {
        for path in ["../evil", "/abs", "a//b", "c:\\x", "a/../b"] {
            let archive = build_archive(&[(path, b"x")], false);
            assert!(
                matches!(read_archive(&archive), Err(ZipError::UnsafePath(_))),
                "{path}"
            );
        }
    }

    #[test]
    fn detects_corruption_and_truncation() {
        let mut archive = build_archive(&[("a.txt", b"hello")], false);
        // The file's contents follow its 30-byte header and 5-byte name.
        archive[35] ^= 1;
        assert_eq!(
            read_archive(&archive),
            Err(ZipError::Corrupt("a.txt".into()))
        );
        assert_eq!(
            read_archive(b"not a zip"),
            Err(ZipError::NoEndOfCentralDirectory)
        );
        for short in [&b""[..], b"P", b"PK", b"PK\x05\x06"] {
            assert_eq!(read_archive(short), Err(ZipError::NoEndOfCentralDirectory));
        }
        let archive = build_archive(&[("a.txt", b"hello")], false);
        assert!(read_archive(&archive[10..]).is_err());
    }
}
