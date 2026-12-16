/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A redb [`StorageBackend`] that encrypts the database file page by page.
//!
//! IndexedDB needs its keys in order for ranges and cursors, so the records
//! can't be stored under hashed keys as `localStorage` and the HTTP disk cache
//! do. Instead the whole file is encrypted below redb: redb sees a plain file,
//! and what reaches the disk is AES-256-GCM.
//!
//! The logical file is cut into units, each sealed with a random nonce, and
//! authenticated with its place in the file, so units can't be moved or
//! swapped:
//!
//! - The first page, which holds redb's header, is cut into units of
//!   [`SMALL_UNIT`] bytes, and the logical length is one more such unit. Each
//!   of these units is kept twice, the two copies in different 4 KiB blocks,
//!   each copy with a sequence number. The first write after the file was
//!   synced goes to the copy that does not hold the value last synced, with a
//!   higher sequence number, and later writes go to that copy again until the
//!   next sync. Writes that are torn by a crash leave the copy that was synced,
//!   so the unit reads as it was then, just as redb expects of the header when
//!   the writes did not happen.
//! - Every other page is one unit of [`PAGE`] bytes. redb never writes over a
//!   page that a committed transaction refers to, so a torn page only loses
//!   what was not committed. A unit that was never written is all zeros on
//!   disk, and reads as zeros.
//!
//! A unit whose plaintext does not change is not written again.
//!
//! The file is locked while it is open, so two processes can't use it at once.

use std::fs::{File, OpenOptions};
use std::io;
use std::ops::Bound;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _};
use redb::{BackendError, StorageBackend};

/// The first bytes of an encrypted database file.
const MAGIC: &[u8; 8] = b"SATLIDB\x01";
/// The size of the plain file header: the magic, then reserved bytes.
const FILE_HEADER: u64 = 16;
/// The size of a page, and of a unit after the first page.
pub(crate) const PAGE: usize = 4096;
/// The size of a unit of the first page.
const SMALL_UNIT: usize = 64;
/// The number of small units: one for the logical length, then the first page.
const SMALL_UNITS: usize = 1 + PAGE / SMALL_UNIT;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
const SEQUENCE_LEN: usize = 8;
/// One copy of a small unit: its sequence number, nonce, ciphertext and tag.
const SMALL_COPY: usize = SEQUENCE_LEN + NONCE_LEN + SMALL_UNIT + TAG_LEN;
/// The size of the region that holds one copy of every small unit, in whole
/// pages, so that the two copies of a unit are never in the same block.
const COPY_REGION: u64 = ((SMALL_UNITS * SMALL_COPY).div_ceil(PAGE) * PAGE) as u64;
/// Where the first copies of the small units start, after the file header's
/// block.
const COPIES_START: u64 = PAGE as u64;
/// Where the units after the first page start.
const PAGES_START: u64 = COPIES_START + 2 * COPY_REGION;
/// One unit after the first page: its nonce, ciphertext and tag.
const PAGE_UNIT: usize = NONCE_LEN + PAGE + TAG_LEN;

const SMALL_KIND: u8 = 0;
const PAGE_KIND: u8 = 1;

#[derive(Clone, Copy)]
struct SmallUnit {
    sequence: u64,
    /// Which of the two copies holds this value.
    copy: usize,
    /// Whether this value was synced to the disk.
    synced: bool,
    plain: [u8; SMALL_UNIT],
}

struct State {
    file: File,
    small: Vec<SmallUnit>,
    len: u64,
    closed: bool,
}

pub(crate) struct EncryptedBackend {
    cipher: Aes256Gcm,
    state: Mutex<State>,
    refuse_writes: Arc<AtomicBool>,
}

impl std::fmt::Debug for EncryptedBackend {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("EncryptedBackend").finish()
    }
}

fn invalid_data(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl EncryptedBackend {
    /// Open the encrypted file at `path`, or create it, with `key`.
    ///
    /// Returns whether the file was created. A file that is open elsewhere fails
    /// with [`io::ErrorKind::WouldBlock`], and one that is not an encrypted
    /// database, or was not encrypted with `key`, with
    /// [`io::ErrorKind::InvalidData`].
    pub(crate) fn open(path: &Path, key: &[u8; 32]) -> io::Result<(Self, bool)> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path)?;
        file.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => io::Error::from(io::ErrorKind::WouldBlock),
            std::fs::TryLockError::Error(error) => error,
        })?;
        let cipher = Aes256Gcm::new_from_slice(key).expect("32-byte AES-256 key");
        let created = file.metadata()?.len() == 0;
        let mut state = State {
            file,
            small: Vec::with_capacity(SMALL_UNITS),
            len: 0,
            closed: false,
        };
        let backend_cipher = cipher.clone();
        if created {
            let mut header = [0; FILE_HEADER as usize];
            header[..MAGIC.len()].copy_from_slice(MAGIC);
            write_at(&state.file, 0, &header)?;
            for index in 0..SMALL_UNITS {
                let unit = SmallUnit {
                    sequence: 1,
                    copy: 0,
                    synced: true,
                    plain: [0; SMALL_UNIT],
                };
                write_small(&cipher, &state.file, index, &unit)?;
                state.small.push(unit);
            }
            state.file.sync_all()?;
        } else {
            // A browser that crashed may have left writes that never reached the
            // disk. The newer copies of the header units are taken for synced
            // below, and the older ones are written over, so sync them first.
            state.file.sync_all()?;
            let mut header = [0; FILE_HEADER as usize];
            read_at(&state.file, 0, &mut header)
                .map_err(|_| invalid_data("not an encrypted IndexedDB database"))?;
            if &header[..MAGIC.len()] != MAGIC {
                return Err(invalid_data("not an encrypted IndexedDB database"));
            }
            for index in 0..SMALL_UNITS {
                state.small.push(read_small(&cipher, &state.file, index)?);
            }
            let mut len = [0; 8];
            len.copy_from_slice(&state.small[0].plain[..8]);
            state.len = u64::from_le_bytes(len);
        }
        Ok((
            Self {
                cipher: backend_cipher,
                state: Mutex::new(state),
                refuse_writes: Default::default(),
            },
            created,
        ))
    }

    /// Once this is set, every write fails, so the file stays as it is.
    pub(crate) fn refuse_writes(&self) -> Arc<AtomicBool> {
        self.refuse_writes.clone()
    }

    fn check_writable(&self) -> Result<(), BackendError> {
        if self.refuse_writes.load(Ordering::SeqCst) {
            return Err(BackendError::Io(io::Error::other(
                "the IndexedDB database is being discarded",
            )));
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn read_at(file: &File, offset: u64, out: &mut [u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.read_exact_at(out, offset)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let mut done = 0;
        while done < out.len() {
            let read = file.seek_read(&mut out[done..], offset + done as u64)?;
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            done += read;
        }
        Ok(())
    }
}

fn write_at(file: &File, offset: u64, data: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileExt;
        file.write_all_at(data, offset)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileExt;
        let mut done = 0;
        while done < data.len() {
            done += file.seek_write(&data[done..], offset + done as u64)?;
        }
        Ok(())
    }
}

/// Read up to `out.len()` bytes at `offset`, and return how many there were
/// before the end of the file.
fn read_some_at(file: &File, offset: u64, out: &mut [u8]) -> io::Result<usize> {
    let file_len = file.metadata()?.len();
    if offset >= file_len {
        return Ok(0);
    }
    let available = ((file_len - offset) as usize).min(out.len());
    read_at(file, offset, &mut out[..available])?;
    Ok(available)
}

fn associated_data(kind: u8, index: u64, sequence: u64) -> [u8; 25] {
    let mut aad = [0; 25];
    aad[..8].copy_from_slice(b"SATLIDBU");
    aad[8] = kind;
    aad[9..17].copy_from_slice(&index.to_le_bytes());
    aad[17..].copy_from_slice(&sequence.to_le_bytes());
    aad
}

fn small_copy_offset(index: usize, copy: usize) -> u64 {
    COPIES_START + copy as u64 * COPY_REGION + (index * SMALL_COPY) as u64
}

fn seal(cipher: &Aes256Gcm, aad: &[u8], plain: &[u8]) -> Vec<u8> {
    let nonce: [u8; NONCE_LEN] = rand::random();
    let body = cipher
        .encrypt(&nonce.into(), Payload { msg: plain, aad })
        .expect("a page is far below the AES-GCM length limit");
    let mut sealed = Vec::with_capacity(NONCE_LEN + body.len());
    sealed.extend_from_slice(&nonce);
    sealed.extend_from_slice(&body);
    sealed
}

fn open_sealed(cipher: &Aes256Gcm, aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, body) = sealed.split_first_chunk::<NONCE_LEN>()?;
    cipher
        .decrypt(&(*nonce).into(), Payload { msg: body, aad })
        .ok()
}

fn write_small(cipher: &Aes256Gcm, file: &File, index: usize, unit: &SmallUnit) -> io::Result<()> {
    let aad = associated_data(SMALL_KIND, index as u64, unit.sequence);
    let mut copy = Vec::with_capacity(SMALL_COPY);
    copy.extend_from_slice(&unit.sequence.to_le_bytes());
    copy.extend_from_slice(&seal(cipher, &aad, &unit.plain));
    write_at(file, small_copy_offset(index, unit.copy), &copy)
}

/// The newer of the two copies of small unit `index` that is intact.
fn read_small(cipher: &Aes256Gcm, file: &File, index: usize) -> io::Result<SmallUnit> {
    let mut best: Option<SmallUnit> = None;
    for copy in 0..2 {
        let mut bytes = [0; SMALL_COPY];
        if read_some_at(file, small_copy_offset(index, copy), &mut bytes)? < SMALL_COPY {
            continue;
        }
        let (sequence, sealed) = bytes.split_at(SEQUENCE_LEN);
        let sequence = u64::from_le_bytes(sequence.try_into().expect("8 bytes"));
        let aad = associated_data(SMALL_KIND, index as u64, sequence);
        let Some(plain) = open_sealed(cipher, &aad, sealed) else {
            continue;
        };
        let Ok(plain) = <[u8; SMALL_UNIT]>::try_from(plain) else {
            continue;
        };
        if best.is_none_or(|best| sequence > best.sequence) {
            best = Some(SmallUnit {
                sequence,
                copy,
                synced: true,
                plain,
            });
        }
    }
    best.ok_or_else(|| invalid_data("an encrypted IndexedDB header unit can't be read"))
}

fn page_unit_offset(page: u64) -> u64 {
    PAGES_START + (page - 1) * PAGE_UNIT as u64
}

impl State {
    /// Store `plain` as small unit `index`, unless it holds that already.
    ///
    /// The copy that holds the value last synced is not written until the
    /// next sync.
    fn set_small(
        &mut self,
        cipher: &Aes256Gcm,
        index: usize,
        plain: [u8; SMALL_UNIT],
    ) -> io::Result<()> {
        let current = self.small[index];
        if current.plain == plain {
            return Ok(());
        }
        let copy = if current.synced {
            1 - current.copy
        } else {
            current.copy
        };
        let unit = SmallUnit {
            sequence: current.sequence + 1,
            copy,
            synced: false,
            plain,
        };
        write_small(cipher, &self.file, index, &unit)?;
        self.small[index] = unit;
        Ok(())
    }

    /// The plaintext of page `page`, which is not the first.
    fn read_page(&self, cipher: &Aes256Gcm, page: u64) -> io::Result<Box<[u8; PAGE]>> {
        let mut sealed = vec![0; PAGE_UNIT];
        let read = read_some_at(&self.file, page_unit_offset(page), &mut sealed)?;
        if read == 0 || sealed.iter().all(|byte| *byte == 0) {
            return Ok(Box::new([0; PAGE]));
        }
        if read < PAGE_UNIT {
            return Err(invalid_data("an encrypted IndexedDB page is cut short"));
        }
        let aad = associated_data(PAGE_KIND, page, 0);
        let plain = open_sealed(cipher, &aad, &sealed)
            .ok_or_else(|| invalid_data("an encrypted IndexedDB page can't be read"))?;
        plain
            .into_boxed_slice()
            .try_into()
            .map_err(|_| invalid_data("an encrypted IndexedDB page has the wrong size"))
    }

    fn write_page(&self, cipher: &Aes256Gcm, page: u64, plain: &[u8; PAGE]) -> io::Result<()> {
        let aad = associated_data(PAGE_KIND, page, 0);
        write_at(
            &self.file,
            page_unit_offset(page),
            &seal(cipher, &aad, plain),
        )
    }

    fn read(&self, cipher: &Aes256Gcm, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let end = offset
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        if end > self.len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let mut position = offset;
        while position < end {
            let done = (position - offset) as usize;
            if position < PAGE as u64 {
                let index = position as usize / SMALL_UNIT;
                let start = position as usize % SMALL_UNIT;
                let count = (SMALL_UNIT - start).min((end - position) as usize);
                out[done..done + count]
                    .copy_from_slice(&self.small[1 + index].plain[start..start + count]);
                position += count as u64;
            } else {
                let page = position / PAGE as u64;
                let start = (position % PAGE as u64) as usize;
                let count = (PAGE - start).min((end - position) as usize);
                let plain = self.read_page(cipher, page)?;
                out[done..done + count].copy_from_slice(&plain[start..start + count]);
                position += count as u64;
            }
        }
        Ok(())
    }

    fn write(&mut self, cipher: &Aes256Gcm, offset: u64, data: &[u8]) -> io::Result<()> {
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut position = offset;
        while position < end {
            let done = (position - offset) as usize;
            if position < PAGE as u64 {
                let index = position as usize / SMALL_UNIT;
                let start = position as usize % SMALL_UNIT;
                let count = (SMALL_UNIT - start).min((end - position) as usize);
                let mut plain = self.small[1 + index].plain;
                plain[start..start + count].copy_from_slice(&data[done..done + count]);
                self.set_small(cipher, 1 + index, plain)?;
                position += count as u64;
            } else {
                let page = position / PAGE as u64;
                let start = (position % PAGE as u64) as usize;
                let count = (PAGE - start).min((end - position) as usize);
                // A page that is written whole need not be readable.
                let old = match self.read_page(cipher, page) {
                    Ok(old) => Some(old),
                    Err(_) if count == PAGE => None,
                    Err(error) => return Err(error),
                };
                let mut plain = old.clone().unwrap_or_else(|| Box::new([0; PAGE]));
                plain[start..start + count].copy_from_slice(&data[done..done + count]);
                if old.is_none_or(|old| old != plain) {
                    self.write_page(cipher, page, &plain)?;
                }
                position += count as u64;
            }
        }
        if end > self.len {
            self.set_len_unit(cipher, end)?;
        }
        Ok(())
    }

    fn set_len_unit(&mut self, cipher: &Aes256Gcm, len: u64) -> io::Result<()> {
        let mut plain = [0; SMALL_UNIT];
        plain[..8].copy_from_slice(&len.to_le_bytes());
        self.set_small(cipher, 0, plain)?;
        self.len = len;
        Ok(())
    }

    fn set_len(&mut self, cipher: &Aes256Gcm, len: u64) -> io::Result<()> {
        if len < self.len {
            // What lies past the end must read as zeros if the file grows again.
            let old_len = self.len;
            let tail_end = if len < PAGE as u64 {
                old_len.min(PAGE as u64)
            } else {
                old_len.min((len / PAGE as u64 + 1) * PAGE as u64)
            };
            if tail_end > len {
                let zeros = vec![0; (tail_end - len) as usize];
                self.write(cipher, len, &zeros)?;
            }
            let pages = len.div_ceil(PAGE as u64);
            let physical = if pages <= 1 {
                PAGES_START
            } else {
                page_unit_offset(pages)
            };
            if self.file.metadata()?.len() > physical {
                self.file.set_len(physical)?;
            }
        }
        self.set_len_unit(cipher, len)
    }
}

impl StorageBackend for EncryptedBackend {
    fn len(&self) -> Result<u64, BackendError> {
        Ok(self.lock().len)
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        self.lock()
            .read(&self.cipher, offset, out)
            .map_err(BackendError::Io)
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.check_writable()?;
        self.lock()
            .set_len(&self.cipher, len)
            .map_err(BackendError::Io)
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        self.check_writable()?;
        let mut state = self.lock();
        state.file.sync_data().map_err(BackendError::Io)?;
        for unit in &mut state.small {
            unit.synced = true;
        }
        Ok(())
    }

    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.check_writable()?;
        self.lock()
            .write(&self.cipher, offset, data)
            .map_err(BackendError::Io)
    }

    fn close(&self) -> Result<(), BackendError> {
        let mut state = self.lock();
        if !state.closed {
            state.closed = true;
            state.file.unlock().map_err(BackendError::Io)?;
        }
        Ok(())
    }

    fn try_lock_range(&self, _start: Bound<u64>, _end: Bound<u64>) -> Result<bool, BackendError> {
        Err(BackendError::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7; 32];

    fn backend(path: &Path) -> EncryptedBackend {
        EncryptedBackend::open(path, &KEY).unwrap().0
    }

    #[test]
    fn bytes_written_read_back_across_opens() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        let data: Vec<u8> = (0..3 * PAGE + 100).map(|index| index as u8).collect();
        {
            let backend = backend(&path);
            backend.set_len(data.len() as u64 + 50).unwrap();
            backend.write(10, &data).unwrap();
            backend.close().unwrap();
        }
        let backend = backend(&path);
        assert_eq!(backend.len().unwrap(), data.len() as u64 + 50);
        let mut out = vec![0; data.len()];
        backend.read(10, &mut out).unwrap();
        assert_eq!(out, data);
        let mut head = [1; 10];
        backend.read(0, &mut head).unwrap();
        assert_eq!(head, [0; 10]);
    }

    #[test]
    fn a_grown_file_reads_as_zeros() {
        let directory = tempfile::tempdir().unwrap();
        let backend = backend(&directory.path().join("db"));
        backend.set_len(5 * PAGE as u64).unwrap();
        backend.write(PAGE as u64 + 3, &[9; 4]).unwrap();
        backend.set_len(PAGE as u64 + 5).unwrap();
        backend.set_len(5 * PAGE as u64).unwrap();
        let mut out = vec![1; 4 * PAGE];
        backend.read(PAGE as u64, &mut out).unwrap();
        assert_eq!(&out[3..5], &[9, 9]);
        assert!(out[5..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn reading_past_the_end_fails() {
        let directory = tempfile::tempdir().unwrap();
        let backend = backend(&directory.path().join("db"));
        backend.set_len(100).unwrap();
        assert!(backend.read(90, &mut [0; 20]).is_err());
    }

    #[test]
    fn nothing_written_is_readable_on_disk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        let secret = b"a secret that must not reach the disk in the clear";
        let backend = backend(&path);
        backend.set_len(3 * PAGE as u64).unwrap();
        backend.write(100, secret).unwrap();
        backend.write(2 * PAGE as u64 + 7, secret).unwrap();
        backend.close().unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(secret.len()).any(|window| window == secret));
    }

    #[test]
    fn another_key_or_a_changed_byte_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        {
            let backend = backend(&path);
            backend.set_len(3 * PAGE as u64).unwrap();
            backend.write(2 * PAGE as u64, &[5; PAGE]).unwrap();
            backend.close().unwrap();
        }
        let error = EncryptedBackend::open(&path, &[8; 32]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);

        let mut raw = std::fs::read(&path).unwrap();
        let page_two = page_unit_offset(2) as usize;
        raw[page_two + 40] ^= 1;
        std::fs::write(&path, &raw).unwrap();
        let backend = backend(&path);
        assert!(backend.read(2 * PAGE as u64, &mut [0; 8]).is_err());
    }

    #[test]
    fn swapped_pages_are_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        {
            let backend = backend(&path);
            backend.set_len(4 * PAGE as u64).unwrap();
            backend.write(2 * PAGE as u64, &[1; PAGE]).unwrap();
            backend.write(3 * PAGE as u64, &[2; PAGE]).unwrap();
            backend.close().unwrap();
        }
        let mut raw = std::fs::read(&path).unwrap();
        let two = page_unit_offset(2) as usize;
        let three = page_unit_offset(3) as usize;
        let page_two = raw[two..two + PAGE_UNIT].to_vec();
        raw.copy_within(three..three + PAGE_UNIT, two);
        raw[three..three + PAGE_UNIT].copy_from_slice(&page_two);
        std::fs::write(&path, &raw).unwrap();
        let backend = backend(&path);
        assert!(backend.read(2 * PAGE as u64, &mut [0; 8]).is_err());
        assert!(backend.read(3 * PAGE as u64, &mut [0; 8]).is_err());
    }

    #[test]
    fn a_torn_header_write_keeps_the_previous_value() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        {
            let backend = backend(&path);
            backend.set_len(PAGE as u64).unwrap();
            backend.write(64, &[1; 64]).unwrap();
            backend.sync_data().unwrap();
            backend.write(64, &[2; 64]).unwrap();
            backend.close().unwrap();
        }
        // Tear the copy that holds the newer value of the unit at 64.
        let mut raw = std::fs::read(&path).unwrap();
        let state = {
            let backend = backend(&path);
            let state = backend.lock();
            state.small[2]
        };
        let offset = small_copy_offset(2, state.copy) as usize;
        raw[offset + SMALL_COPY - 1] ^= 0xff;
        std::fs::write(&path, &raw).unwrap();
        let backend = backend(&path);
        let mut out = [0; 64];
        backend.read(64, &mut out).unwrap();
        assert_eq!(out, [1; 64]);
    }

    #[test]
    fn the_copies_of_a_header_unit_are_in_different_blocks() {
        for index in 0..SMALL_UNITS {
            let block = |copy| small_copy_offset(index, copy) / PAGE as u64;
            let end_block =
                |copy| (small_copy_offset(index, copy) + SMALL_COPY as u64 - 1) / PAGE as u64;
            for first in [block(0), end_block(0)] {
                for second in [block(1), end_block(1)] {
                    assert_ne!(first, second, "unit {index}");
                }
            }
        }
        assert!(small_copy_offset(SMALL_UNITS - 1, 1) + (SMALL_COPY as u64) <= PAGES_START);
    }

    #[test]
    fn writes_between_syncs_leave_the_synced_copy_alone() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        let backend = backend(&path);
        backend.set_len(PAGE as u64).unwrap();
        backend.write(64, &[1; 64]).unwrap();
        backend.sync_data().unwrap();
        let synced = std::fs::read(&path).unwrap();

        // Two writes before the next sync, as when the file grows twice.
        backend.write(64, &[2; 64]).unwrap();
        backend.write(64, &[3; 64]).unwrap();
        backend.close().unwrap();
        drop(backend);

        // A crash may tear everything written since the sync.
        let mut raw = std::fs::read(&path).unwrap();
        for (byte, old) in raw.iter_mut().zip(&synced) {
            if byte != old {
                *byte = !*old;
            }
        }
        std::fs::write(&path, &raw).unwrap();
        let backend = self::backend(&path);
        let mut out = [0; 64];
        backend.read(64, &mut out).unwrap();
        assert_eq!(out, [1; 64]);
    }

    #[test]
    fn an_open_file_is_locked() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db");
        let first = backend(&path);
        let error = EncryptedBackend::open(&path, &KEY).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        first.close().unwrap();
        drop(first);
        backend(&path);
    }
}
