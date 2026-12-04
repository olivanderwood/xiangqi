//! Nén sách lúc build (2026-12-03, Hieu chốt phương án nén lúc build):
//! gzip 4 file JSON trong `data/` ra `OUT_DIR` (tên giữ nguyên + `.gz`).
//! `lib.rs` nhúng file `.gz` bằng `include_bytes!` rồi giải nén lúc chạy.
//! JSON vẫn là source of truth duy nhất — file `.gz` KHÔNG commit,
//! build lại được trên mọi máy (local + CI) từ JSON.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use flate2::write::GzEncoder;
use flate2::Compression;

const BOOKS: [&str; 4] = [
    "openings-red.json",
    "openings-black.json",
    "middlegame.json",
    "endgame.json",
];

fn main() -> io::Result<()> {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR phải có khi build");
    for name in BOOKS {
        let src = Path::new("data").join(name);
        println!("cargo:rerun-if-changed={}", src.display());
        let mut input = Vec::new();
        File::open(&src)?.read_to_end(&mut input)?;
        let dest = Path::new(&out_dir).join(format!("{name}.gz"));
        let file = File::create(&dest)?;
        let mut encoder = GzEncoder::new(file, Compression::best());
        encoder.write_all(&input)?;
        encoder.finish()?;
    }
    Ok(())
}
