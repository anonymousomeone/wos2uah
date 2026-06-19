use std::convert::TryFrom;
pub const MAGIC: &[u8; 4] = b"WPAK"; // wos pak
pub const CURRENT_VERSION: u16 = 2;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Compression {
    None = 0,
    Zstd = 1,
}

impl TryFrom<u8> for Compression {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Compression::None),
            1 => Ok(Compression::Zstd),
            _ => Err(()),
        }
    }
}

impl From<Compression> for u8 {
    fn from(c: Compression) -> u8 {
        c as u8
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PakHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub file_count: u32,
    pub metadata_offset: u64,
    pub data_offset: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FileEntry {
    pub name_offset: u32,
    pub name_len: u16,
    pub metadata_len: u32,
    pub data_offset: u64,
    pub compressed_size: u64,
    pub original_size: u64,
    pub compression: u8,
    pub crc32: u32,
}

impl PakHeader {
    pub fn validate(&self) -> Result<(), String> {
        if &self.magic != MAGIC {
            return Err(format!(
                "Invalid magic bytes: expected {:?}, got {:?}",
                MAGIC,
                &self.magic
            ));
        }
        if self.version != CURRENT_VERSION {
            let version = self.version;
            return Err(format!(
                "Unsupported version: expected {}, got {}",
                CURRENT_VERSION,
                version
            ));
        }
        Ok(())
    }
}
