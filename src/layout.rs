use crate::AppendixError;

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub(crate) enum EntryType {
    Set = 0x01,
    Tombstone = 0x02,
}

impl TryFrom<u8> for EntryType {
    type Error = AppendixError;

    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            0x01 => Ok(EntryType::Set),
            0x02 => Ok(EntryType::Tombstone),
            _ => Err(AppendixError::InvalidEntryType(v)),
        }
    }
}
