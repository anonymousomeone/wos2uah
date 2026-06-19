use super::fmt::{PakHeader, FileEntry, Compression};
use std::str;
use std::slice;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Debug)]
pub struct PakView<'a> {
    pub header: &'a PakHeader,
    pub entries: &'a [FileEntry],
    pub names: &'a [u8],
    pub metadata_blob: &'a [u8],
    pub data_blob: &'a [u8],
}

impl<'a> PakView<'a> {
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, String> {
        let header_size = std::mem::size_of::<PakHeader>();
        if bytes.len() < header_size {
            return Err(format!(
                "File too small for header: expected at least {} bytes, got {} bytes",
                header_size,
                bytes.len()
            ));
        }

        let header = unsafe { &*(bytes.as_ptr() as *const PakHeader) };
        let header_size = std::mem::size_of::<PakHeader>();
        header.validate().map_err(|e| e.to_string())?;

        let entries_start = header_size;
        let entry_size = std::mem::size_of::<FileEntry>();
        let entries_len = header.file_count as usize * entry_size;
        let entries_end = entries_start.checked_add(entries_len).ok_or("Overflow in entries_end")?;

        if bytes.len() < entries_end {
            return Err(format!(
            "File too small for entries: expected at least {} bytes, got {} bytes",
            entries_end,
            bytes.len()
            ));
        }

        let entries = unsafe { slice::from_raw_parts(
            bytes.as_ptr().add(entries_start) as *const FileEntry,
            header.file_count as usize,
        ) };

        let names_start = entries_end;
        let names_end = header.metadata_offset as usize;
        if names_end < names_start || names_end > bytes.len() {
            return Err(format!(
                "Invalid name blob bounds: expected at least {} bytes, got {} bytes",
                names_start,
                names_end
            ));
        }

        let names = &bytes[names_start..names_end];

        let metadata_start = names_end;
        let metadata_end = header.data_offset as usize;
        if metadata_end < metadata_start || metadata_end > bytes.len() {
            return Err(format!(
                "Invalid metadata blob bounds: expected at least {} bytes, got {} bytes",
                metadata_start,
                metadata_end
            ));
        }

        let metadata_blob = &bytes[metadata_start..metadata_end];
        let data_blob = &bytes[metadata_end..];

        let mut cumulative_metadata_len = 0usize;
        for (i, entry) in entries.iter().enumerate() {
            let name_offset = entry.name_offset as usize;
            let name_len = entry.name_len as usize;

            if name_offset.checked_add(name_len).map_or(true, |end| end > names.len()) {
                return Err(format!(
                    "Entry name points out of bounds: expected at least {} bytes, got {} bytes",
                    name_offset + name_len,
                    names.len()
                ));
            }

            let name = match std::str::from_utf8(&names[name_offset..name_offset + name_len]) {
                Ok(s) => s,
                Err(_) => "<invalid utf8>",
            };

            let metadata_len = entry.metadata_len as usize;
            if cumulative_metadata_len.checked_add(metadata_len).map_or(true, |end| end > metadata_blob.len()) {
                return Err(format!(
                    "Entry metadata points out of bounds: expected at least {} bytes, got {} bytes",
                    cumulative_metadata_len + metadata_len,
                    metadata_blob.len()
                ));
            }
            cumulative_metadata_len += metadata_len;

            let entry_crc32 = entry.crc32;
            let entry_data_offset = entry.data_offset as usize;
            let entry_compressed_size = entry.compressed_size as usize;
            if entry_data_offset.checked_add(entry_compressed_size).map_or(true, |end| end > data_blob.len()) {
                return Err(format!(
                    "Entry data points out of bounds: expected at least {} bytes, got {} bytes",
                    entry_data_offset + entry_compressed_size,
                    data_blob.len()
                ));
            }
            let chunk = &data_blob[entry_data_offset..entry_data_offset + entry_compressed_size];
            let mut hasher = crc32fast::Hasher::new();
            hasher.update(chunk);
            let actual_crc32 = hasher.finalize();
            if actual_crc32 != entry_crc32 {
                return Err(format!(
                    "CRC32 mismatch for entry {} ({}): expected {:08X}, got {:08X}",
                    i,
                    name,
                    entry_crc32,
                    actual_crc32
                ));
            }
        }

        Ok(Self {
            header,
            entries,
            names,
            metadata_blob,
            data_blob,
        })
    }
    pub fn get_file_name(&self, entry: &FileEntry) -> Result<&'a str, str::Utf8Error> {
        let start = entry.name_offset as usize;
        let end = start + entry.name_len as usize;
        str::from_utf8(&self.names[start..end])
    }
    pub fn get_metadata(&self, entry_index: usize) -> &'a [u8] {
        let offset = self.entries[..entry_index]
            .iter()
            .map(|e| e.metadata_len as usize)
            .sum::<usize>();
        let len = self.entries[entry_index].metadata_len as usize;
        &self.metadata_blob[offset..offset + len]
    }
    pub fn get_compressed_data(&self, entry: &FileEntry) -> Result<&'a [u8], &'static str> {
        let start = entry.data_offset as usize;
        let end = start + entry.compressed_size as usize;
        if end > self.data_blob.len() || start > end {
            return Err("Entry data points out of bounds");
        }
        Ok(&self.data_blob[start..end])
    }

    pub fn decompress_data(entry: &FileEntry, data: &[u8]) -> std::io::Result<Vec<u8>> {
        match Compression::try_from(entry.compression) {
            Ok(Compression::None) => Ok(data.to_vec()),
            Ok(Compression::Zstd) => {
                let mut decoder = zstd::stream::Decoder::new(data)?;
                let mut out = Vec::with_capacity(entry.original_size as usize);
                std::io::copy(&mut decoder, &mut out)?;
                Ok(out)
            }
            Err(_) => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid compression type")),
        }
    }
    
    pub fn load_from_file(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }

    pub fn get_crc32(&self, entry: &FileEntry) -> u32 {
        entry.crc32
    }
}
