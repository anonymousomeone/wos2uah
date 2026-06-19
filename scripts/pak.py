import os
import binascii

MAGIC = b"WPAK"
CURRENT_VERSION = 2
PAK_HEADER_FORMAT = "<4sHIQQ"
PAK_HEADER_SIZE   = struct.calcsize(PAK_HEADER_FORMAT)
FILE_ENTRY_FORMAT = "<IHIQQQBI"
FILE_ENTRY_SIZE   = struct.calcsize(FILE_ENTRY_FORMAT)

class Compression:
    NONE = 0
    ZSTD = 1

NO_COMPRESS_EXTENSIONS = {
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "ico", "heic",
    "mp3", "aac", "ogg", "oga", "opus", "flac", "m4a", "wma",
    "mp4", "mkv", "mov", "avi", "webm", "wmv", "flv",
    "zip", "rar", "7z", "tar", "gz", "tgz", "xz", "lz", "lzma", "zst", "bz2", "jar", "apk", "dmg", "iso", "vhd", "img",
    "pdf", "docx", "xlsx", "pptx", "epub", "odt", "ods", "odp", "cbz", "cbr",
    "ttf", "otf", "woff", "woff2",
}

def should_compress(filename):
    ext = filename.rsplit(".", 1)[-1].lower()
    return ext not in NO_COMPRESS_EXTENSIONS

def read_struct(fmt, data, offset):
    size = struct.calcsize(fmt)
    return struct.unpack_from(fmt, data, offset), offset + size

def parse_pak(data):
    if len(data) < PAK_HEADER_SIZE:
        raise ValueError("Too small to be a valid .pak")
    (magic, version, file_count, metadata_offset, data_offset), offset = \
        read_struct(PAK_HEADER_FORMAT, data, 0)
    if magic != MAGIC:
        raise ValueError("Invalid magic")
    if version != CURRENT_VERSION:
        raise ValueError("Unsupported version")
    entries = []
    for i in range(file_count):
        if offset + FILE_ENTRY_SIZE > len(data):
            raise ValueError(f"Truncated FileEntry # {i}")
        fields = struct.unpack_from(FILE_ENTRY_FORMAT, data, offset)
        entries.append({
            'name_offset':     entry_tuple[0],
            'name_len':        entry_tuple[1],
            'metadata_len':    entry_tuple[2],
            'data_offset':     entry_tuple[3],
            'compressed_size': entry_tuple[4],
            'original_size':   entry_tuple[5],
            'compression':     entry_tuple[6],
            'crc32':           entry_tuple[7],
        })
        offset += FILE_ENTRY_SIZE
    names = data[offset:metadata_offset]
    metadata_blob = data[metadata_offset:data_offset]
    data_blob = data[data_offset:]
    return entries, names, metadata_blob, data_blob

# ... [imports and definitions remain unchanged] ...

def extract_with_debug(pak_path, output_dir):
    raw = Path(pak_path).read_bytes()

    entries, names, meta, data = parse_pak(raw)

    output_dir = Path(output_dir)
    os.makedirs(output_dir, exist_ok=True)

    meta_off = 0
    for idx, e in enumerate(entries):
        # sanity checks
        if e['name_offset'] + e['name_len'] > len(names):
            raise ValueError(f"Invalid name offset/length for entry {idx}")
        if meta_off + e['metadata_len'] > len(meta):
            raise ValueError(f"Invalid metadata length for entry {idx}")
        if e['data_offset'] + e['compressed_size'] > len(data):
            raise ValueError(f"Invalid data range for entry {idx}")
        if e['compressed_size'] > 1 << 30 or e['original_size'] > 1 << 30:
            raise ValueError(f"Unusually large file size for entry {idx}")
        if e['compression'] not in (Compression.NONE, Compression.ZSTD):
            raise ValueError(f"Unknown compression type: {e['compression']} for entry {idx}")

        try:
            name = names[e['name_offset']: e['name_offset'] + e['name_len']].decode("utf-8")
        except Exception as ex:
            raise ValueError(f"Name decode error for entry {idx}: {ex}")

        chunk = data[e['data_offset']: e['data_offset'] + e['compressed_size']]
        actual_crc32 = binascii.crc32(chunk) & 0xFFFFFFFF
        if actual_crc32 != e['crc32']:
            raise ValueError(f"CRC32 mismatch for {name}: expected {e['crc32']:08X}, got {actual_crc32:08X}")

        try:
            decompressed = decompress(e, chunk)
        except Exception as ex:
            raise ValueError(f"Decompression error for {name}: {ex}")

        output_path = output_dir / name
        output_path.parent.mkdir(parents=True, exist_ok=True)
        with open(output_path, "wb") as f:
            f.write(decompressed)
        print(f"{name}")
        meta_off += e['metadata_len']

def compress_to_pak(output_path, input_dir, compression=Compression.ZSTD):
    entries = []
    name_blob = b''
    metadata_blob = b''
    data_blob = b''
    input_dir = Path(input_dir)
    all_files = [f for f in input_dir.rglob('*') if f.is_file()]

    for file_path in all_files:
        rel_path = file_path.relative_to(input_dir).as_posix()
        name_bytes = rel_path.encode('utf-8')
        name_offset = len(name_blob)
        name_len = len(name_bytes)
        name_blob += name_bytes
        metadata = b''  # Placeholder for metadata, can be extended
        metadata_offset = len(metadata_blob)
        metadata_len = len(metadata)
        metadata_blob += metadata
        with open(file_path, 'rb') as f:
            data = f.read()
        if compression == Compression.ZSTD:
            cctx = zstd.ZstdCompressor(level=7)
            compressed = cctx.compress(data)
        else:
            compressed = data
        data_offset = len(data_blob)
        compressed_size = len(compressed)
        original_size = len(data)
        crc32 = binascii.crc32(compressed) & 0xFFFFFFFF
        data_blob += compressed
        entries.append({
            'name_offset': name_offset,
            'name_len': name_len,
            'metadata_len': metadata_len,
            'data_offset': data_offset,
            'compressed_size': compressed_size,
            'original_size': original_size,
            'compression': compression,
            'crc32': crc32,
        })

    file_count = len(entries)
    header_size = struct.calcsize(PAK_HEADER_FORMAT)
    entry_size = struct.calcsize(FILE_ENTRY_FORMAT)
    metadata_offset = header_size + file_count * entry_size + len(name_blob)
    data_offset = metadata_offset + len(metadata_blob)

    header = struct.pack(
        PAK_HEADER_FORMAT,
        MAGIC,
        CURRENT_VERSION,
        file_count,
        metadata_offset,
        data_offset
    )

    with open(output_path, 'wb') as f:
        f.write(header)
        for e in entries:
            f.write(struct.pack(
                FILE_ENTRY_FORMAT,
                e['name_offset'],
                e['name_len'],
                e['metadata_len'],
                e['data_offset'],
                e['compressed_size'],
                e['original_size'],
                e['compression'],
                e['crc32'],
            ))
        f.write(name_blob)
        f.write(metadata_blob)
        f.write(data_blob)

if __name__ == "__main__":
    import sys
    if len(sys.argv) < 4 and sys.argv[1] == "compress":
        script_name = Path(__file__).name
        print(f"Usage: python {script_name} <extract|compress> <pakfile> <directory>")
        sys.exit(1)
    if len(sys.argv) < 4 and sys.argv[1] == "extract":
        script_name = Path(__file__).name
        print(f"Usage: python {script_name} extract <pakfile> <directory>")
        sys.exit(1)
    mode = sys.argv[1]
    pakfile = sys.argv[2]
    if mode == "extract":
        extract_with_debug(pakfile, sys.argv[3])
    elif mode == "compress":
        compress_to_pak(pakfile, sys.argv[3])
    else:
        print(f"Unknown mode: {mode}")
        sys.exit(1)
