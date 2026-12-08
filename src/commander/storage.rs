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
    #[allow(dead_code)]
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::from_bytes(&fs::read(path)?)
    }

    /// Хранилище над готовым блоком командира, например `Entry::data` из
    /// каталога сохранений. Это тот же путь, что и у файла: ровно 102 байта.
    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        let data: [u8; SAVE_SIZE] = bytes.try_into().map_err(|_| {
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
