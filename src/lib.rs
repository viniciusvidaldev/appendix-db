mod journal;
mod layout;
mod replay;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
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

const COMPACT_MIN_BYTES: u64 = 1024 * 1024; // 1 MiB
const COMPACT_LIVE_RATIO: f64 = 0.5;

pub(crate) struct IndexEntry {
    pub(crate) offset: u64,
    pub(crate) value_len: usize,
}

struct IndexState {
    map: HashMap<Vec<u8>, IndexEntry>,
    live_bytes: u64, // sum of value_len for every entry in map; drives the compact threshold
}

pub struct Appendix {
    path: PathBuf,
    writer: Mutex<JournalWriter>,
    reader: RwLock<JournalReader>,
    index: RwLock<IndexState>,
}

impl Appendix {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppendixError> {
        let path = path.as_ref().to_path_buf();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut writer = JournalWriter::open(&path)?;
        let mut reader = JournalReader::open(&path)?;

        let replay = Replay::run(&mut reader)?;
        writer.truncate(replay.last_good_end)?;

        let live_bytes = replay.index.values().map(|e| e.value_len as u64).sum();

        Ok(Self {
            path,
            writer: Mutex::new(writer),
            reader: RwLock::new(reader),
            index: RwLock::new(IndexState {
                map: replay.index,
                live_bytes,
            }),
        })
    }

    fn should_compact(file_size: u64, live_bytes: u64) -> bool {
        if file_size < COMPACT_MIN_BYTES {
            return false;
        }
        let ratio = live_bytes as f64 / file_size as f64;
        COMPACT_LIVE_RATIO > ratio
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let index = self.index.read().unwrap();
        let entry = index.map.get(key.as_bytes())?;
        self.reader
            .read()
            .unwrap()
            .read_at(entry.offset, entry.value_len)
            .ok()
    }

    pub fn set(&self, key: &str, value: &[u8]) -> Result<(), AppendixError> {
        let key_bytes = key.as_bytes();
        let added = value.len() as u64;

        let mut writer = self.writer.lock().unwrap();
        let value_offset = writer.append(EntryType::Set, key_bytes, value)?;
        let mut index = self.index.write().unwrap();
        let prev = index.map.insert(
            key_bytes.to_vec(),
            IndexEntry {
                offset: value_offset,
                value_len: value.len(),
            },
        );
        let removed = prev.map_or(0, |p| p.value_len as u64);
        // replace the old entry value_len
        index.live_bytes = index
            .live_bytes
            .checked_sub(removed)
            .expect("live_bytes underflow")
            + added;
        let live = index.live_bytes;
        let file_size = writer.len();

        drop(index);
        drop(writer);

        if Self::should_compact(file_size, live) {
            self.compact()?;
        }

        Ok(())
    }

    pub fn delete(&self, key: &str) -> Result<(), AppendixError> {
        let key_bytes = key.as_bytes();

        let mut writer = self.writer.lock().unwrap();
        let mut index = self.index.write().unwrap();
        let Some(prev) = index.map.remove(key_bytes) else {
            return Ok(());
        };
        writer.append(EntryType::Tombstone, key_bytes, &[])?;
        index.live_bytes = index
            .live_bytes
            .checked_sub(prev.value_len as u64)
            .expect("live_bytes underflow");
        let live = index.live_bytes;
        let file_size = writer.len();

        drop(index);
        drop(writer);

        if Self::should_compact(file_size, live) {
            self.compact()?;
        }

        Ok(())
    }

    pub fn compact(&self) -> Result<(), AppendixError> {
        // hold both locks for the whole compaction so nobody can read or write
        // a half-rebuilt store. lock order writer → index matches set/delete.
        let mut old_writer = self.writer.lock().unwrap();
        let mut old_index = self.index.write().unwrap();

        let mut tmp_path = self.path.clone();
        tmp_path.as_mut_os_string().push(".compact");

        match fs::remove_file(&tmp_path) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }

        let mut new_writer = JournalWriter::open(&tmp_path)?;
        let mut new_map = HashMap::with_capacity(old_index.map.len());

        {
            let reader = self.reader.read().unwrap();
            // sort live entries by source offset so reads walk the file
            // sequentially instead of hopping in HashMap order.
            let mut live: Vec<(&Vec<u8>, &IndexEntry)> = old_index.map.iter().collect();
            live.sort_unstable_by_key(|(_, e)| e.offset);
            for (key, entry) in live {
                let value = reader.read_at(entry.offset, entry.value_len)?;
                // index only stores EntryType::Set, so
                // deleted entries get cut already when compacting
                let value_offset = new_writer.append_no_sync(EntryType::Set, key, &value)?;
                new_map.insert(
                    key.to_owned(),
                    IndexEntry {
                        offset: value_offset,
                        value_len: entry.value_len,
                    },
                );
            }
            // one fsync for the whole rewrite instead of one per key.
            new_writer.sync()?;
        }

        fs::rename(&tmp_path, &self.path)?;
        // fsync the parent so the rename itself is durable;
        // the entry lives in the directory inode, not the file inode.
        if let Some(parent) = self.path.parent() {
            File::open(parent)?.sync_all()?;
        }
        *old_writer = new_writer;
        old_index.map = new_map;
        let new_reader = JournalReader::open(&self.path)?;
        *self.reader.write().unwrap() = new_reader;

        Ok(())
    }
}
