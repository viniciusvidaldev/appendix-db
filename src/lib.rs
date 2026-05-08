mod log_record;

use std::{
    cell::RefCell,
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
};

use thiserror::Error;

use crate::log_record::{HEADER_SIZE, LogRecord};

#[derive(Debug, Error)]
pub enum AppendixError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("key exceeds maximum size of 64KB")]
    KeyTooLarge,
    #[error("value exceeds maximum size of 4GB")]
    ValueTooLarge,
    #[error("invalid entry type byte: {0:#04x}")]
    InvalidEntryType(u8),
}

struct IndexEntry {
    offset: u64,
    key_len: usize,
    value_len: usize,
}

pub struct Appendix {
    file: RefCell<File>,
    index: HashMap<String, IndexEntry>,
}

const DATA_PATH: &str = "./data.log";

impl Appendix {
    pub fn new() -> Result<Self, AppendixError> {
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(DATA_PATH)?;

        Ok(Self {
            file: RefCell::new(file),
            index: HashMap::new(),
        })
    }

    fn write_entry(&mut self, encoded: &[u8]) -> Result<u64, AppendixError> {
        let file = self.file.get_mut();
        let offset = file.seek(SeekFrom::End(0))?;
        file.write_all(encoded)?;
        file.sync_all()?;
        Ok(offset)
    }

    pub fn set(&mut self, key: &str, value: Vec<u8>) -> Result<(), AppendixError> {
        let record = LogRecord::new_set(key.to_string(), value)?;
        let encoded = record.as_bytes();
        let offset = self.write_entry(&encoded)?;
        let key_len = record.key.len();
        self.index.insert(
            record.key,
            IndexEntry {
                offset,
                key_len,
                value_len: record.value.len(),
            },
        );
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let index_entry = self.index.get(key)?;
        let offset_sum = index_entry.offset + HEADER_SIZE as u64 + index_entry.key_len as u64;

        let mut file = self.file.borrow_mut();
        file.seek(SeekFrom::Start(offset_sum)).ok()?;

        // can't use with_capacity here because length remains zero
        // read_exact uses length to know how many bytes to read
        let mut buf = vec![0u8; index_entry.value_len];
        file.read_exact(&mut buf).ok()?;
        Some(buf)
    }

    // deleting a non-existent key is a no-op, not an error
    pub fn delete(&mut self, key: &str) -> Result<(), AppendixError> {
        if self.index.contains_key(key) {
            let record = LogRecord::new_delete(key.to_string())?;
            let encoded = record.as_bytes();
            self.write_entry(&encoded)?;
            self.index.remove(key);
        }

        Ok(())
    }
}
