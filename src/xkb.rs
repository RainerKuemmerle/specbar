//! Short names of keyboard layouts. The compositor tells their full names, such as "German"; the
//! XKB registry says which layout that is, `de`. No Wayland or drawing.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The registry is some 300 KiB.
const MAX_FILE: u64 = 4 << 20;
/// `eu` is among the extras.
const FILES: [&str; 2] = ["evdev.xml", "evdev.extras.xml"];

/// From a layout's or variant's description to the layout's name.
#[derive(Debug, Default)]
pub struct Registry(HashMap<String, String>);

/// The directories of rules that libxkbcommon reads, the user's first.
pub fn directories() -> Vec<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    let user = var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| Path::new(&home).join(".config")));
    let root =
        var("XKB_CONFIG_ROOT").map_or_else(|| PathBuf::from("/usr/share/X11/xkb"), PathBuf::from);
    user.map(|dir| dir.join("xkb"))
        .into_iter()
        .chain([root])
        .map(|dir| dir.join("rules"))
        .collect()
}

impl Registry {
    /// What the files in `directories` say; the first to describe something counts. Files that
    /// are missing, too large or not XML say nothing.
    pub fn load(directories: &[PathBuf]) -> Self {
        let texts: Vec<String> = directories
            .iter()
            .flat_map(|dir| FILES.map(|file| dir.join(file)))
            .filter_map(|path| crate::file::read(&path, MAX_FILE).ok())
            .filter_map(|data| String::from_utf8(data).ok())
            .collect();
        let options = || roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let documents: Vec<_> = texts
            .iter()
            .filter_map(|text| roxmltree::Document::parse_with_options(text, options()).ok())
            .collect();
        let mut names = HashMap::new();
        // Layouts before variants, which may repeat a layout's description.
        for tag in ["layout", "variant"] {
            for document in &documents {
                for node in document.descendants().filter(|n| n.has_tag_name(tag)) {
                    let layout = if tag == "layout" {
                        Some(node)
                    } else {
                        node.ancestors().find(|n| n.has_tag_name("layout"))
                    };
                    if let (Some(description), Some(name)) = (
                        item(node, "description"),
                        layout.and_then(|layout| item(layout, "name")),
                    ) {
                        names
                            .entry(description.to_owned())
                            .or_insert_with(|| name.to_owned());
                    }
                }
            }
        }
        Self(names)
    }

    /// What the bar shows for the layout `full`: `custom` by the full name or the XKB name, else
    /// the XKB name in capitals, else the first two letters of the full name.
    pub fn short(&self, full: &str, custom: &BTreeMap<String, String>) -> String {
        let name = self.0.get(full).map(String::as_str);
        if let Some(own) = custom
            .get(full)
            .or_else(|| name.and_then(|n| custom.get(n)))
        {
            return own.clone();
        }
        let short: String = match name {
            Some(name) => name.chars().take(8).collect(),
            None => full
                .chars()
                .filter(|c| c.is_alphanumeric())
                .take(2)
                .collect(),
        };
        if short.is_empty() {
            "?".to_owned()
        } else {
            short.to_uppercase()
        }
    }
}

/// The text of `<configItem><TAG>` of a layout or variant.
fn item<'a>(node: roxmltree::Node<'a, '_>, tag: &str) -> Option<&'a str> {
    node.children()
        .find(|n| n.has_tag_name("configItem"))?
        .children()
        .find(|n| n.has_tag_name(tag))?
        .text()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = r#"<?xml version="1.0"?>
<!DOCTYPE xkbConfigRegistry SYSTEM "xkb.dtd">
<xkbConfigRegistry><layoutList>
  <layout>
    <configItem><name>de</name><description>German</description></configItem>
    <variantList>
      <variant><configItem><name>nodeadkeys</name>
        <description>German (no dead keys)</description></configItem></variant>
    </variantList>
  </layout>
  <layout><configItem><name>us</name><description>English (US)</description></configItem></layout>
</layoutList></xkbConfigRegistry>"#;

    const EXTRAS: &str = r#"<xkbConfigRegistry><layoutList>
  <layout><configItem><name>eu</name><description>EurKEY (US)</description></configItem></layout>
  <layout><configItem><name>xx</name><description>German</description></configItem></layout>
</layoutList></xkbConfigRegistry>"#;

    fn rules(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("specbar-xkb-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        dir
    }

    #[test]
    fn layouts_variants_and_extras() {
        let dir = rules("all", &[("evdev.xml", RULES), ("evdev.extras.xml", EXTRAS)]);
        let registry = Registry::load(std::slice::from_ref(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        let none = BTreeMap::new();
        for (full, short) in [
            ("German", "DE"),
            ("German (no dead keys)", "DE"),
            ("English (US)", "US"),
            ("EurKEY (US)", "EU"),
            ("Klingon", "KL"),
            ("(!)", "?"),
            ("", "?"),
        ] {
            assert_eq!(registry.short(full, &none), short, "{full}");
        }
        let custom = BTreeMap::from([
            ("de".to_owned(), "Ger".to_owned()),
            ("German (no dead keys)".to_owned(), "nd".to_owned()),
        ]);
        assert_eq!(registry.short("German", &custom), "Ger");
        assert_eq!(registry.short("German (no dead keys)", &custom), "nd");
        assert_eq!(registry.short("English (US)", &custom), "US");
    }

    #[test]
    fn the_first_directory_counts_and_bad_files_say_nothing() {
        let user = rules(
            "user",
            &[(
                "evdev.xml",
                "<r><layout><configItem><name>zz</name><description>German</description>\
                 </configItem></layout></r>",
            )],
        );
        let system = rules(
            "system",
            &[("evdev.xml", RULES), ("evdev.extras.xml", "not XML <")],
        );
        let missing = system.join("missing");
        let registry = Registry::load(&[user.clone(), missing, system.clone()]);
        std::fs::remove_dir_all(&user).unwrap();
        std::fs::remove_dir_all(&system).unwrap();
        assert_eq!(registry.short("German", &BTreeMap::new()), "ZZ");
        assert_eq!(registry.short("English (US)", &BTreeMap::new()), "US");
    }

    #[test]
    fn the_systems_registry_has_the_common_layouts() {
        let dir = PathBuf::from("/usr/share/X11/xkb/rules");
        // Not every machine that builds this has the data.
        if !dir.join("evdev.extras.xml").exists() {
            return;
        }
        let registry = Registry::load(&[dir]);
        assert_eq!(registry.short("German", &BTreeMap::new()), "DE");
        assert_eq!(registry.short("EurKEY (US)", &BTreeMap::new()), "EU");
    }
}
