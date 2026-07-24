use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
};

use crc32c::crc32c;

use crate::{AppendixError, layout::EntryType};

// [checksum 4][entry_type 1][key_len 2][value_len 4][key][value]
pub const HEADER_SIZE: u64 = 4 + 1 + 2 + 4;

fn encode(buf: &mut Vec<u8>, entry_type: EntryType, key: &[u8], value: &[u8]) {
    buf.clear();
    buf.reserve(HEADER_SIZE as usize + key.len() + value.len());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.push(entry_type as u8);
    buf.extend_from_slice(&(key.len() as u16).to_le_bytes());
    buf.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buf.extend_from_slice(key);
    buf.extend_from_slice(value);
    let checksum = crc32c(&buf[4..]);
    buf[0..4].copy_from_slice(&checksum.to_le_bytes());
}

pub(crate) struct JournalWriter {
    inner: File,
    end_offset: u64, // save the end_offset to spare some syscalls to get offset
    scratch: Vec<u8>,
}

impl JournalWriter {
    pub(crate) fn open(path: &Path) -> Result<Self, AppendixError> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let end_offset = file.metadata()?.len();
        Ok(Self {
            inner: file,
            end_offset,
            scratch: Vec::new(),
        })
    }

    pub(crate) fn truncate(&mut self, len: u64) -> Result<(), AppendixError> {
        self.inner.set_len(len)?;
        self.end_offset = len;
        Ok(())
    }

    pub(crate) fn append(
        &mut self,
        entry_type: EntryType,
        key: &[u8],
        value: &[u8],
    ) -> Result<u64, AppendixError> {
        let saved_end = self.end_offset;
        let value_offset = self.append_no_sync(entry_type, key, value)?;
        if let Err(e) = self.inner.sync_data() {
            // sync failed after write succeeded; roll the tail back to the
            // pre-append end so the record we can't prove durable isn't visible.
            self.end_offset = saved_end;
            if self.inner.set_len(saved_end).is_err() {
                if let Ok(m) = self.inner.metadata() {
                    self.end_offset = m.len();
                }
            }
            return Err(e.into());
        }
        Ok(value_offset)
    }

    // write-only append. caller must call sync() before treating these records
    // as durable. batch paths (compaction) use this to amortize one fsync
    // across many writes.
    pub(crate) fn append_no_sync(
        &mut self,
        entry_type: EntryType,
        key: &[u8],
        value: &[u8],
    ) -> Result<u64, AppendixError> {
        if key.len() > u16::MAX as usize {
            return Err(AppendixError::KeyTooLarge(key.len()));
        }
        if value.len() > u32::MAX as usize {
            return Err(AppendixError::ValueTooLarge(value.len()));
        }
        encode(&mut self.scratch, entry_type, key, value);

        if let Err(e) = self.inner.write_all(&self.scratch) {
            // on error, truncate the torn tail back to end_offset; if even that
            // fails, refresh end_offset from the kernel so future appends don't
            // compute against a stale value.
            if self.inner.set_len(self.end_offset).is_err() {
                if let Ok(m) = self.inner.metadata() {
                    self.end_offset = m.len();
                }
            }
            return Err(e.into());
        }
        let value_offset = self.end_offset + HEADER_SIZE + key.len() as u64;
        self.end_offset = value_offset + value.len() as u64;
        Ok(value_offset)
    }

    pub(crate) fn sync(&self) -> Result<(), AppendixError> {
        self.inner.sync_data()?;
        Ok(())
    }

    // in-memory journal size; avoids an fs::metadata syscall per call.
    pub(crate) fn len(&self) -> u64 {
        self.end_offset
    }
}
