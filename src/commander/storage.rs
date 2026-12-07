use std::fs;
use std::io;
use std::path::Path;

use super::state::SAVE_SIZE;

pub trait Storage {
    fn as_bytes(&self) -> &[u8; SAVE_SIZE];
}

pub struct MemoryStorage {
    data: [u8; SAVE_SIZE],
}

impl MemoryStorage {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let bytes = fs::read(path)?;

        let data: [u8; SAVE_SIZE] = bytes.try_into().map_err(|bytes: Vec<u8>| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Invalid save size: expected {SAVE_SIZE}, got {}",
                    bytes.len()
                ),
            )
        })?;

        Ok(Self { data })
    }
}

impl Storage for MemoryStorage {
    fn as_bytes(&self) -> &[u8; SAVE_SIZE] {
        &self.data
    }
}
