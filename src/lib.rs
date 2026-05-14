mod journal;
mod layout;
mod replay;

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::{Mutex, RwLock};

use thiserror::Error;

use crate::journal::reader::JournalReader;
use crate::journal::writer::JournalWriter;
use crate::layout::EntryType;
use crate::replay::Replay;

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

pub(crate) struct IndexEntry {
    pub(crate) offset: u64,
    pub(crate) value_len: usize,
}

pub struct Appendix {
    writer: Mutex<JournalWriter>,
    reader: JournalReader,
    index: RwLock<HashMap<Vec<u8>, IndexEntry>>,
}

impl Appendix {
    pub fn open() -> Result<Self, AppendixError> {
        // TODO: take the data directory as a parameter instead of hardcoding it.
        std::fs::create_dir_all("data")?;
        let path = Path::new("data/data.db");

        let mut writer = JournalWriter::open(path)?;
        let mut reader = JournalReader::open(path)?;

        let replay = Replay::run(&mut reader)?;
        writer.truncate(replay.last_good_end)?;

        Ok(Self {
            writer: Mutex::new(writer),
            reader,
            index: RwLock::new(replay.index),
        })
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let index = self.index.read().unwrap();
        let entry = index.get(key.as_bytes())?;
        self.reader.read_at(entry.offset, entry.value_len).ok()
    }

    pub fn set(&self, key: &str, value: &[u8]) -> Result<(), AppendixError> {
        let mut writer = self.writer.lock().unwrap();
        let value_offset = writer.append(EntryType::Set, key.as_bytes(), value)?;
        self.index.write().unwrap().insert(
            key.as_bytes().to_vec(),
            IndexEntry {
                offset: value_offset,
                value_len: value.len(),
            },
        );
        Ok(())
    }

    pub fn delete(&self, key: &str) -> Result<(), AppendixError> {
        let mut writer = self.writer.lock().unwrap();
        if !self.index.read().unwrap().contains_key(key.as_bytes()) {
            return Ok(());
        }
        writer.append(EntryType::Tombstone, key.as_bytes(), &[])?;
        self.index.write().unwrap().remove(key.as_bytes());
        Ok(())
    }
}
