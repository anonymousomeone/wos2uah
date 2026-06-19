pub mod decode;
pub mod encode;
pub mod fmt;

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};
    use memoffset::offset_of;

    use super::decode::PakView;
    use super::encode::{InternalFile, PakFileBuilder};
    use super::fmt::{Compression, FileEntry, PakHeader};
    fn sample_files() -> Vec<InternalFile> {
        vec![
            InternalFile {
                name: "hello.txt".to_string(),
                data: b"Hello, world!".to_vec(),
                metadata: vec![1, 2, 3],
                compression: Compression::None,
            },
            InternalFile {
                name: "data.bin".to_string(),
                data: vec![42u8; 1024],
                metadata: vec![4, 5, 6],
                compression: Compression::Zstd,
            },
        ]
    }

    #[test]
    fn test_encode_and_decode_roundtrip() {
        let files = sample_files();
        let builder = PakFileBuilder {
            files: files.clone(),
        };

        let mut buffer = Cursor::new(Vec::new());
        builder.write_to(&mut buffer).unwrap();

        let bytes = buffer.into_inner();
        let pak = PakView::from_bytes(&bytes).unwrap();

        assert_eq!(pak.entries.len(), 2);

        for (i, entry) in pak.entries.iter().enumerate() {
            let name = pak.get_file_name(entry).unwrap();
            let expected = &files[i];

            assert_eq!(name, expected.name);

            let metadata = pak.get_metadata(i);
            assert_eq!(metadata, expected.metadata.as_slice());

            let compressed = pak.get_compressed_data(entry).unwrap();
            let decompressed = PakView::decompress_data(entry, compressed).unwrap();
            assert_eq!(decompressed, expected.data);
        }
    }

    #[test]
    fn test_invalid_magic() {
        let mut buffer = Cursor::new(Vec::new());
        buffer.write_all(b"FAKE").unwrap();
        buffer.write_all(&[0u8; 64]).unwrap();
        let bytes = buffer.into_inner();

        let result = PakView::from_bytes(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_file_too_small() {
        let bytes = vec![0u8; 3];
        let result = PakView::from_bytes(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_truncated_header() {
        let files = sample_files();
        let builder = PakFileBuilder { files };
        let mut buffer = Cursor::new(Vec::new());
        builder.write_to(&mut buffer).unwrap();
        let mut bytes = buffer.into_inner();

        bytes.truncate(8);
        let result = PakView::from_bytes(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_truncated_entry() {
        let files = sample_files();
        let builder = PakFileBuilder { files };
        let mut buffer = Cursor::new(Vec::new());
        builder.write_to(&mut buffer).unwrap();
        let mut bytes = buffer.into_inner();
        let len = bytes.len();
        bytes.truncate(len - 10);
        let result = PakView::from_bytes(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_corrupt_compression_flag() {
        let files = sample_files();
        let builder = PakFileBuilder { files };
        let mut buffer = Cursor::new(Vec::new());
        builder.write_to(&mut buffer).unwrap();
        let mut bytes = buffer.into_inner();
        let header_size = std::mem::size_of::<PakHeader>();
        let entry_size = std::mem::size_of::<FileEntry>();
        let second_entry_offset = header_size + entry_size;
        let compression_offset = offset_of!(FileEntry, compression);
        let compression_field_offset = second_entry_offset + compression_offset;
        if compression_field_offset < bytes.len() {
            bytes[compression_field_offset] = 255;
        }

        let pak = PakView::from_bytes(&bytes).unwrap();
        let entry = &pak.entries[1];
        println!("entry.compression = {}", entry.compression);
        println!("Compression::try_from = {:?}", super::fmt::Compression::try_from(entry.compression));
        let compressed = pak.get_compressed_data(entry).unwrap();
        let decompressed = PakView::decompress_data(entry, compressed);
        println!("decompressed = {:?}", decompressed);
        assert!(decompressed.is_err());
    }

    #[test]
    fn test_out_of_bounds_offsets() {
        let files = sample_files();
        let builder = PakFileBuilder { files };
        let mut buffer = Cursor::new(Vec::new());
        builder.write_to(&mut buffer).unwrap();
        let mut bytes = buffer.into_inner();

        let header_size = std::mem::size_of::<PakHeader>();
        let entry_size = std::mem::size_of::<FileEntry>();
        let second_entry_offset = header_size + entry_size;

        // Overwrite data_offset to be out-of-bounds
        let data_offset_field = second_entry_offset + 10;
        if data_offset_field + 8 <= bytes.len() {
            let out_of_bounds = (bytes.len() as u64 + 1234).to_le_bytes();
            bytes[data_offset_field..data_offset_field + 8].copy_from_slice(&out_of_bounds);
        }

        let result = PakView::from_bytes(&bytes);
        assert!(result.is_err());
    }
}
