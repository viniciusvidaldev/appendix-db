mod journal;
mod layout;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::Path;

use thiserror::Error;

use crate::journal::Journal;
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
}

struct IndexEntry {
    offset: u64,
    value_len: u32,
}

pub struct Appendix {
    journal: RefCell<Journal>,
    index: HashMap<String, IndexEntry>,
}

impl Appendix {
    pub fn open() -> Result<Self, AppendixError> {
        let journal = Journal::open(Path::new("data.db"))?;
        let index = HashMap::new();
        let db = Self {
            journal: RefCell::new(journal),
            index,
        };
        // db.rebuild_index()?;
        Ok(db)
    }

    fn rebuild_index(&mut self) -> Result<(), AppendixError> {
        todo!();
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let entry = self.index.get(key)?;
        let mut journal = self.journal.borrow_mut();
        journal.read_at(entry.offset, entry.value_len).ok()
    }

    pub fn set(&mut self, key: &str, value: &[u8]) -> Result<(), AppendixError> {
        let journal = self.journal.get_mut();
        let value_offset = journal.append(EntryType::Set, key.as_bytes(), value)?;
        self.index.insert(
            key.to_string(),
            IndexEntry {
                offset: value_offset,
                value_len: value.len() as u32,
            },
        );
        Ok(())
    }

    pub fn delete(&mut self, key: &str) -> Result<(), AppendixError> {
        if !self.index.contains_key(key) {
            return Ok(());
        }
        let journal = self.journal.get_mut();
        journal.append(EntryType::Tombstone, key.as_bytes(), &[])?;
        self.index.remove(key);
        Ok(())
    }
}
