#![allow(unreachable_code)]
use std::path::Path;
use std::{env, fs};
use engine::pak::encode::PakFileBuilder;
use std::fs::File;

fn main() {
    // return;
    let target_dir = env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| {
        let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
        Path::new(&manifest_dir).join("../target").to_string_lossy().to_string()
    });
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let exe_dir = Path::new(&target_dir).join(&profile);
    let pak_dir = exe_dir.join("paks");
    let pak_path = pak_dir.join("main.pak");
    std::fs::create_dir_all(&pak_dir).expect("Failed to create paks directory");

    let resources_dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../resources");

    let mut files = Vec::new();
    collect_files(&resources_dir, &resources_dir, &mut files);
    let builder = files.into_iter().fold(PakFileBuilder::new(), |builder, (rel_path, abs_path)| {
        let data = fs::read(&abs_path).expect("Failed to read resource file");
        builder.add_file(
            rel_path.replace("\\", "/"),
            data,
            Vec::new(),
            engine::pak::fmt::Compression::Zstd,
        )
    });
    
    let mut pak_file = File::create(&pak_path).expect("Failed to create PAK file");
    builder.write_to(&mut pak_file).expect("Failed to write PAK file");
    println!("cargo:rerun-if-changed=../resources");
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else {
            let rel = path.strip_prefix(base).unwrap().to_string_lossy().to_string();
            out.push((rel, path.to_string_lossy().to_string()));
        }
    }
}