use std::{
    fs::File,
    io::{ErrorKind, Read, Seek, SeekFrom},
    path::Path,
};

use byteorder::{LittleEndian, ReadBytesExt};
use crc32c::{crc32c, crc32c_append};

use crate::{AppendixError, layout::EntryType};

#[derive(Debug)]
pub(crate) struct RecordMeta {
    pub(crate) entry_type: EntryType,
    pub(crate) key: Vec<u8>,
    pub(crate) value_len: usize,
    pub(crate) value_offset: u64,
}

pub(crate) struct JournalReader {
    file: File,
}

impl JournalReader {
    pub(crate) fn open(path: &Path) -> Result<Self, AppendixError> {
        let file = File::open(path)?;
        Ok(Self { file })
    }

    pub(crate) fn read_at(&mut self, offset: u64, len: usize) -> Result<Vec<u8>, AppendixError> {
        self.file.seek(SeekFrom::Start(offset))?;
        let mut value = vec![0u8; len];
        self.file.read_exact(&mut value)?;
        Ok(value)
    }

    pub(crate) fn iter(&mut self) -> RecordIter<'_> {
        self.file
            .rewind()
            .expect("failed to rewind journal reader");
        RecordIter { reader: self }
    }

    fn read_record(&mut self) -> Result<RecordMeta, AppendixError> {
        let reader = &mut self.file;
        let checksum = reader.read_u32::<LittleEndian>()?;
        let entry_type_byte = reader.read_u8()?;
        let key_len = reader.read_u16::<LittleEndian>()?;
        let value_len = reader.read_u32::<LittleEndian>()?;

        let mut key = vec![0u8; key_len as usize];
        reader.read_exact(&mut key)?;
        let value_offset = reader.stream_position()?;
        let mut value = vec![0u8; value_len as usize];
        reader.read_exact(&mut value)?;

        let mut h = crc32c(&[entry_type_byte]);
        h = crc32c_append(h, &key_len.to_le_bytes());
        h = crc32c_append(h, &value_len.to_le_bytes());
        h = crc32c_append(h, &key);
        h = crc32c_append(h, &value);
        if h != checksum {
            return Err(AppendixError::ChecksumMismatch);
        }

        let entry_type = EntryType::try_from(entry_type_byte)?;
        Ok(RecordMeta {
            entry_type,
            key,
            value_len: value.len(),
            value_offset,
        })
    }
}

pub(crate) struct RecordIter<'a> {
    reader: &'a mut JournalReader,
}

impl<'a> Iterator for RecordIter<'a> {
    type Item = Result<RecordMeta, AppendixError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.reader.read_record() {
            Ok(record) => Some(Ok(record)),
            Err(AppendixError::Io(e)) if e.kind() == ErrorKind::UnexpectedEof => None,
            Err(e) => Some(Err(e)),
        }
    }
}
