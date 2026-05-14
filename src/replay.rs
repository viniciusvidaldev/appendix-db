use std::collections::HashMap;
use std::io::ErrorKind;

use crate::journal::reader::JournalReader;
use crate::layout::EntryType;
use crate::{AppendixError, IndexEntry};

pub(crate) struct Replay {
    pub(crate) index: HashMap<Vec<u8>, IndexEntry>,
    pub(crate) last_good_end: u64,
}

impl Replay {
    pub(crate) fn run(reader: &mut JournalReader) -> Result<Self, AppendixError> {
        let mut index = HashMap::new();
        let mut last_good_end = 0u64;

        for record in reader.iter()? {
            let record = match record {
                Ok(r) => r,
                Err(AppendixError::Io(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
                Err(AppendixError::InvalidEntryType(_)) => break,
                Err(AppendixError::ChecksumMismatch) => break,
                Err(e) => return Err(e),
            };

            last_good_end = record.value_offset + record.value_len as u64;

            match record.entry_type {
                EntryType::Set => {
                    index.insert(
                        record.key,
                        IndexEntry {
                            offset: record.value_offset,
                            value_len: record.value_len,
                        },
                    );
                }
                EntryType::Tombstone => {
                    index.remove(&record.key);
                }
            }
        }

        Ok(Self {
            index,
            last_good_end,
        })
    }
}
