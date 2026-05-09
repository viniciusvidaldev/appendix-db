use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use byteorder::{LittleEndian, WriteBytesExt};
use crc32c::crc32c;

use crate::AppendixError;
use crate::layout::EntryType;

// [checksum 4][entry_type 1][key_len 2][value_len 4][key][value]
const HEADER_SIZE: u64 = 4 + 1 + 2 + 4;

pub(crate) struct Journal {
    writer: File,
    reader: File,
    end_offset: u64,
}

impl Journal {
    pub(crate) fn open(path: &Path) -> Result<Self, AppendixError> {
        let writer = OpenOptions::new().create(true).append(true).open(path)?;
        let reader = File::open(path)?;
        let end_offset = writer.metadata()?.len();
        Ok(Self {
            writer,
            reader,
            end_offset,
        })
    }

    fn encode(entry_type: EntryType, key: &[u8], value: &[u8]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(HEADER_SIZE as usize + key.len() + value.len());
        buf.write_u32::<LittleEndian>(0).unwrap(); // use this as placeholder for the checksum
        buf.write_u8(entry_type as u8).unwrap();
        buf.write_u16::<LittleEndian>(key.len() as u16).unwrap();
        buf.write_u32::<LittleEndian>(value.len() as u32).unwrap();
        buf.extend_from_slice(key);
        buf.extend_from_slice(value);
        let checksum = crc32c(&buf[4..]);
        buf[0..4].copy_from_slice(&checksum.to_le_bytes()); // copy checksum into the placeholder
        buf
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
            return Err(AppendixError::ValueTooLarge(key.len()));
        }
        let buf = Self::encode(entry_type, key, value);
        self.writer.write_all(&buf)?;
        let value_offset = self.end_offset + HEADER_SIZE + key.len() as u64;
        self.end_offset = value_offset + value.len() as u64;
        Ok(value_offset)
    }

    pub(crate) fn read_at(&mut self, offset: u64, len: u32) -> Result<Vec<u8>, AppendixError> {
        self.reader.seek(SeekFrom::Start(offset))?;
        let mut value = vec![0u8; len as usize];
        self.reader.read_exact(&mut value)?;
        Ok(value)
    }
}
