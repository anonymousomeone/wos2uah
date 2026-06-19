use super::fmt::{Compression, FileEntry, PakHeader, MAGIC, CURRENT_VERSION};
use std::io::{Write, Seek, SeekFrom};
use std::collections::HashMap;
use crc32fast::Hasher;

pub const NO_COMPRESS_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "ico", "heic",
    "mp3", "aac", "ogg", "oga", "opus", "flac", "m4a", "wma",
    "mp4", "mkv", "mov", "avi", "webm", "wmv", "flv",
    "zip", "rar", "7z", "tar", "gz", "tgz", "xz", "lz", "lzma", "zst", "bz2", "jar", "apk", "dmg", "iso", "vhd", "img",
    "pdf", "docx", "xlsx", "pptx", "epub", "odt", "ods", "odp", "cbz", "cbr",
    "ttf", "otf", "woff", "woff2",
];
pub struct PakFileBuilder {
    pub files: Vec<InternalFile>,
}

#[derive(Debug, Clone)]
pub struct InternalFile {
    pub name: String,
    pub data: Vec<u8>,
    pub metadata: Vec<u8>,
    pub compression: Compression,
}

impl PakFileBuilder {
    pub fn new() -> Self {
        Self { files: Vec::new() }
    }

    pub fn add_file(mut self, name: String, data: Vec<u8>, metadata: Vec<u8>, mut compression: Compression) -> Self {
        if let Some(ext) = name.rsplit('.').next() {
            let ext = ext.to_ascii_lowercase();
            if NO_COMPRESS_EXTENSIONS.contains(&ext.as_str()) {
                compression = Compression::None;
            }
        }        
        self.files.push(InternalFile { name, data, metadata, compression });
        self
    }
    

    pub fn write_to<W: Write + Seek>(self, mut out: W) -> std::io::Result<()> {
        let file_count = self.files.len() as u32;
    
        let header_pos = out.stream_position()?;
        out.write_all(&[0u8; std::mem::size_of::<PakHeader>()])?;
    
        let mut name_blob = Vec::new();
        let mut metadata_blob = Vec::new();
        let mut metadata_map: HashMap<Vec<u8>, usize> = HashMap::new();
    
        let mut data_section = Vec::new();
        let mut data_map: HashMap<(Compression, Vec<u8>), (u64, u64, u64, u32)> = HashMap::new();
    
        let mut entries = Vec::new();
    
        for file in self.files {
            // always add name, no deduplication
            let name_offset = name_blob.len() as u32;
            let name_len = file.name.len() as u16;
            name_blob.extend_from_slice(file.name.as_bytes());
    
            let metadata_len = file.metadata.len() as u32;
            let _metadata_offset = match metadata_map.get(&file.metadata) {
                Some(&offset) => offset,
                None => {
                    let offset = metadata_blob.len();
                    metadata_blob.extend_from_slice(&file.metadata);
                    metadata_map.insert(file.metadata.clone(), offset);
                    offset
                }
            };
    
            let data_key = (file.compression, file.data.clone());
            let (data_offset, compressed_size, original_size, crc32) = match data_map.get(&data_key) {
                Some(&(offset, csize, osize, crc)) => (offset, csize, osize, crc),
                None => {
                    let offset = data_section.len() as u64;
                    let (compressed_data, compressed_size) = match file.compression {
                        Compression::None => (file.data.clone(), file.data.len() as u64),
                        Compression::Zstd => {
                            let mut compressed = Vec::new();
                            let mut encoder = zstd::stream::Encoder::new(&mut compressed, 7)?;
                            encoder.write_all(&file.data)?;
                            encoder.finish()?;
                            let compressed_size = compressed.len() as u64;
                            (compressed, compressed_size)
                        }
                    };
                    let mut hasher = Hasher::new();
                    hasher.update(&compressed_data);
                    let crc32 = hasher.finalize();
                    data_section.extend_from_slice(&compressed_data);
                    data_map.insert(data_key, (offset, compressed_size, file.data.len() as u64, crc32));
                    (offset, compressed_size, file.data.len() as u64, crc32)
                }
            };
    
            entries.push(FileEntry {
                name_offset,
                name_len,
                metadata_len,
                data_offset,
                compressed_size,
                original_size,
                compression: file.compression as u8,
                crc32,
            });
        }
    
        let metadata_offset = header_pos + std::mem::size_of::<PakHeader>() as u64
            + (entries.len() * std::mem::size_of::<FileEntry>()) as u64
            + name_blob.len() as u64;
    
        let data_offset = metadata_offset + metadata_blob.len() as u64;
    
        let header = PakHeader {
            magic: *MAGIC,
            version: CURRENT_VERSION,
            file_count,
            metadata_offset,
            data_offset,
        };
    
        out.seek(SeekFrom::Start(header_pos))?;
        out.write_all(any_as_u8_slice(&header))?;
        out.seek(SeekFrom::End(0))?;
    
        for entry in &entries {
            out.write_all(any_as_u8_slice(entry))?;
        }
    
        out.write_all(&name_blob)?;
        out.write_all(&metadata_blob)?;
        out.write_all(&data_section)?;
    
        Ok(())
    }
    
}

#[inline]
fn any_as_u8_slice<T: Sized>(p: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((p as *const T) as *const u8, std::mem::size_of::<T>()) }
}
