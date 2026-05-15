use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
};

use byteorder::{LittleEndian, WriteBytesExt};
use crc32c::crc32c;

use crate::{AppendixError, layout::EntryType};

// [checksum 4][entry_type 1][key_len 2][value_len 4][key][value]
pub const HEADER_SIZE: u64 = 4 + 1 + 2 + 4;

fn encode(entry_type: EntryType, key: &[u8], value: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(HEADER_SIZE as usize + key.len() + value.len());
    buf.write_u32::<LittleEndian>(0).unwrap();
    buf.write_u8(entry_type as u8).unwrap();
    buf.write_u16::<LittleEndian>(key.len() as u16).unwrap();
    buf.write_u32::<LittleEndian>(value.len() as u32).unwrap();
    buf.extend_from_slice(key);
    buf.extend_from_slice(value);
    let checksum = crc32c(&buf[4..]);
    buf[0..4].copy_from_slice(&checksum.to_le_bytes());
    buf
}

pub(crate) struct JournalWriter {
    inner: File,
    end_offset: u64, // save the end_offset to spare some syscalls to get offset
}

impl JournalWriter {
    pub(crate) fn open(path: &Path) -> Result<Self, AppendixError> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let end_offset = file.metadata()?.len();
        Ok(Self {
            inner: file,
            end_offset,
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
        if key.len() > u16::MAX as usize {
            return Err(AppendixError::KeyTooLarge(key.len()));
        }
        if value.len() > u32::MAX as usize {
            return Err(AppendixError::ValueTooLarge(value.len()));
        }
        let buf = encode(entry_type, key, value);
        self.inner.write_all(&buf)?;
        self.inner.sync_data()?;
        let value_offset = self.end_offset + HEADER_SIZE + key.len() as u64;
        self.end_offset = value_offset + value.len() as u64;
        Ok(value_offset)
    }

    // in-memory journal size; avoids an fs::metadata syscall per call.
    pub(crate) fn len(&self) -> u64 {
        self.end_offset
    }
}
