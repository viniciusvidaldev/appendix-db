mod journal;
mod layout;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::Path;

use thiserror::Error;

use crate::journal::reader::JournalReader;
use crate::journal::writer::JournalWriter;
use crate::layout::EntryType;

#[derive(Debug, Error)]
pub enum AppendixError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("key too large: {0} bytes, max is 65535")]
    KeyTooLarge(usize),
    #[error("value too large: {0} bytes, max is 4294967295")]
    ValueTooLarge(usize),
    #[error("invalid entry type byte: {0:#04x}")]
    InvalidEntryType(u8),
    #[error("checksum mismatch")]
    ChecksumMismatch,
}

struct IndexEntry {
    offset: u64,
    value_len: usize,
}

pub struct Appendix {
    writer: JournalWriter,
    reader: RefCell<JournalReader>,
    index: HashMap<Vec<u8>, IndexEntry>,
}

impl Appendix {
    pub fn open() -> Result<Self, AppendixError> {
        let path = Path::new("data.db");
        let mut db = Self {
            writer: JournalWriter::open(path)?,
            reader: RefCell::new(JournalReader::open(path)?),
            index: HashMap::new(),
        };
        db.rebuild_index()?;
        Ok(db)
    }

    fn rebuild_index(&mut self) -> Result<(), AppendixError> {
        let mut reader = self.reader.borrow_mut();
        for record in reader.iter() {
            let record = record?;
            match record.entry_type {
                EntryType::Set => {
                    self.index.insert(
                        record.key,
                        IndexEntry {
                            offset: record.value_offset,
                            value_len: record.value_len,
                        },
                    );
                }
                EntryType::Tombstone => {
                    self.index.remove(&record.key);
                }
            }
        }

        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let entry = self.index.get(key.as_bytes())?;
        self.reader
            .borrow_mut()
            .read_at(entry.offset, entry.value_len)
            .ok()
    }

    pub fn set(&mut self, key: &str, value: &[u8]) -> Result<(), AppendixError> {
        let value_offset = self.writer.append(EntryType::Set, key.as_bytes(), value)?;
        self.index.insert(
            key.as_bytes().to_vec(),
            IndexEntry {
                offset: value_offset,
                value_len: value.len(),
            },
        );
        Ok(())
    }

    pub fn delete(&mut self, key: &str) -> Result<(), AppendixError> {
        if !self.index.contains_key(key.as_bytes()) {
            return Ok(());
        }
        self.writer
            .append(EntryType::Tombstone, key.as_bytes(), &[])?;
        self.index.remove(key.as_bytes());
        Ok(())
    }
}
