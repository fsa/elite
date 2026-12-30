use std::fs;
use std::io;
use std::path::Path;

use super::state::SAVE_SIZE;

pub trait Storage {
    fn as_bytes(&self) -> &[u8; SAVE_SIZE];
    #[allow(dead_code)]
    fn as_bytes_mut(&mut self) -> &mut [u8; SAVE_SIZE];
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

    fn as_bytes_mut(&mut self) -> &mut [u8; SAVE_SIZE] {
        &mut self.data
    }
}

/// Хранилище поверх блока командира в памяти эмулятора.
///
/// Читает и пишет прямо в переданный срез, поэтому изменения сразу видны
/// в памяти эмулятора. Срез должен указывать на живой блок командира
/// (102 байта по адресу `PilotName`).
#[allow(dead_code)]
pub struct EmulatorStorage<'a> {
    data: &'a mut [u8; SAVE_SIZE],
}

#[allow(dead_code)]
impl<'a> EmulatorStorage<'a> {
    pub fn new(data: &'a mut [u8; SAVE_SIZE]) -> Self {
        Self { data }
    }

    /// Создать хранилище из среза памяти.
    ///
    /// Возвращает ошибку, если длина среза не равна размеру блока командира.
    pub fn from_slice(data: &'a mut [u8]) -> io::Result<Self> {
        let len = data.len();
        let data: &'a mut [u8; SAVE_SIZE] = data.try_into().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid commander block size: expected {SAVE_SIZE}, got {len}"),
            )
        })?;

        Ok(Self { data })
    }

    /// Создать хранилище поверх блока командира в памяти эмулятора.
    ///
    /// `base` — адрес начала блока (`PilotName`) в памяти. Возвращает ошибку,
    /// если блок не помещается в память или адрес некорректен.
    pub fn from_mem(mem: &'a mut [u8], base: usize) -> io::Result<Self> {
        let mem_len = mem.len();
        let end = base.checked_add(SAVE_SIZE).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "commander block address overflow",
            )
        })?;
        let slice = mem.get_mut(base..end).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "commander block 0x{base:04X}..0x{end:04X} is outside emulator memory (len {mem_len})"
                ),
            )
        })?;
        Self::from_slice(slice)
    }
}

impl Storage for EmulatorStorage<'_> {
    fn as_bytes(&self) -> &[u8; SAVE_SIZE] {
        self.data
    }

    fn as_bytes_mut(&mut self) -> &mut [u8; SAVE_SIZE] {
        self.data
    }
}
