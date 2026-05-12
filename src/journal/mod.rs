mod reader;
mod writer;

use std::cell::RefCell;
use std::io::Seek;
use std::path::Path;

use crate::AppendixError;
use crate::journal::reader::{JournalReader, RecordMeta};
use crate::journal::writer::JournalWriter;
use crate::layout::EntryType;

pub(crate) struct Journal {
    writer: JournalWriter,
    reader: RefCell<JournalReader>,
}

impl Journal {
    pub(crate) fn open(path: &Path) -> Result<Self, AppendixError> {
        Ok(Self {
            writer: JournalWriter::open(path)?,
            reader: RefCell::new(JournalReader::open(path)?),
        })
    }

    pub(crate) fn append(
        &mut self,
        entry_type: EntryType,
        key: &[u8],
        value: &[u8],
    ) -> Result<u64, AppendixError> {
        self.writer.append(entry_type, key, value)
    }

    pub(crate) fn read_at(&self, offset: u64, len: usize) -> Result<Vec<u8>, AppendixError> {
        self.reader.borrow_mut().read_at(offset, len)
    }

    fn read_record(&self) -> Option<Result<RecordMeta, AppendixError>> {
        let mut reader = self.reader.borrow_mut();
        match reader.read_record() {
            Ok(record) => Some(Ok(record)),
            Err(AppendixError::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => None,
            Err(e) => Some(Err(e)),
        }
    }

    pub(crate) fn iter(&self) -> JournalIter<'_> {
        let mut reader = self.reader.borrow_mut();
        reader
            .file
            .rewind()
            .expect("failed to rewind journal reader");
        JournalIter { journal: self }
    }
}

pub(crate) struct JournalIter<'a> {
    journal: &'a Journal,
}

impl<'a> Iterator for JournalIter<'a> {
    type Item = Result<RecordMeta, AppendixError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.journal.read_record()
    }
}
