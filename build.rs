//! Lists `translations/`, so that a new language is a file there and nothing else.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("translations");
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("translations/")
        .map(|entry| entry.expect("translations/").path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    let mut list = String::from("/// The code and the text of each file of `translations/`.\n");
    list.push_str("pub const FILES: &[(&str, &str)] = &[\n");
    for path in files {
        let code = path.file_stem().and_then(|s| s.to_str()).expect("a name");
        writeln!(list, "    ({code:?}, include_str!({path:?})),").unwrap();
    }
    list.push_str("];\n");
    let out = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("languages.rs");
    std::fs::write(out, list).expect("OUT_DIR");
}
