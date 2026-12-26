//! Lists `translations/` and `themes/`, so that a new language or theme is a file there and
//! nothing else.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    // The code and the text of each language.
    let languages = files("translations");
    write_list(
        "languages.rs",
        "/// The code and the text of each file of `translations/`.\npub const FILES",
        &languages,
    );
    // The default first, as errors and the guide list them, the others by name.
    let mut themes = files("themes");
    themes.sort_by_key(|(name, _)| (name != "default", name.clone()));
    write_list(
        "themes.rs",
        "/// The name and the text of each file of `themes/`, the default first.\npub const BUILT_IN",
        &themes,
    );
}

/// The name and the path of each TOML file of the directory `dir`, by name.
fn files(dir: &str) -> Vec<(String, PathBuf)> {
    let path = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(dir);
    println!("cargo::rerun-if-changed={}", path.display());
    let mut files: Vec<_> = std::fs::read_dir(&path)
        .expect(dir)
        .map(|entry| entry.expect(dir).path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .map(|path| {
            let name = path.file_stem().and_then(|s| s.to_str()).expect("a name");
            (name.to_owned(), path)
        })
        .collect();
    files.sort();
    files
}

/// Writes into `file` of the build directory what `head` declares: each name with the text.
fn write_list(file: &str, head: &str, files: &[(String, PathBuf)]) {
    let mut list = format!("{head}: &[(&str, &str)] = &[\n");
    for (name, path) in files {
        writeln!(list, "    ({name:?}, include_str!({path:?})),").unwrap();
    }
    list.push_str("];\n");
    let out = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join(file);
    std::fs::write(out, list).expect("OUT_DIR");
}
