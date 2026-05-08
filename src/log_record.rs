use crate::AppendixError;
use crc32c::crc32c;

pub(crate) const HEADER_SIZE: usize = 4 + 1 + 2 + 4; // checksum + type + key_len + value_len
const CHECKSUM_SIZE: usize = 4;

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub(crate) enum EntryType {
    Set = 0x01,
    Delete = 0x02,
}

impl TryFrom<u8> for EntryType {
    type Error = AppendixError;

    fn try_from(v: u8) -> Result<Self, Self::Error> {
        match v {
            0x01 => Ok(EntryType::Set),
            0x02 => Ok(EntryType::Delete),
            _ => Err(AppendixError::InvalidEntryType(v)),
        }
    }
}

pub(crate) struct LogRecord {
    pub(crate) entry_type: EntryType,
    pub(crate) key: String,
    pub(crate) value: Vec<u8>,
}

impl LogRecord {
    fn validate_key(key: &str) -> Result<(), AppendixError> {
        if key.len() > u16::MAX as usize {
            return Err(AppendixError::KeyTooLarge);
        }
        Ok(())
    }

    pub(crate) fn new_set(key: String, value: Vec<u8>) -> Result<Self, AppendixError> {
        Self::validate_key(&key)?;
        if value.len() > u32::MAX as usize {
            return Err(AppendixError::ValueTooLarge);
        }
        Ok(Self {
            entry_type: EntryType::Set,
            key,
            value,
        })
    }

    pub(crate) fn new_delete(key: String) -> Result<Self, AppendixError> {
        Self::validate_key(&key)?;
        Ok(Self {
            entry_type: EntryType::Delete,
            key,
            value: vec![],
        })
    }

    pub(crate) fn as_bytes(&self) -> Vec<u8> {
        let key_bytes = self.key.as_bytes();
        let key_len = self.key.len() as u16; // safe, validated in try_new
        let value_len = self.value.len() as u32; // safe, validated in try_new
        let total_size = HEADER_SIZE + key_len as usize + value_len as usize;

        let mut buf = Vec::with_capacity(total_size);

        // checksum is computed after the buffer is filled, reserve space for it now
        buf.extend_from_slice(&[0u8; CHECKSUM_SIZE]);
        buf.push(self.entry_type as u8);
        buf.extend_from_slice(&key_len.to_le_bytes());
        buf.extend_from_slice(&value_len.to_le_bytes());
        buf.extend_from_slice(key_bytes);
        buf.extend_from_slice(&self.value);

        // compute checksum over everything except the checksum field itself
        let checksum = crc32c(&buf[CHECKSUM_SIZE..]);
        buf[0..CHECKSUM_SIZE].copy_from_slice(&checksum.to_le_bytes());

        buf
    }

    pub(crate) fn from_bytes(buf: &[u8]) -> Result<Self, AppendixError> {
        todo!()
    }
}
