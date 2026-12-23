//! The layout of a `com.canonical.dbusmenu` menu, read into a bounded tree. Everything is
//! untrusted: a property of the wrong type counts as absent, and what is beyond the limits is left
//! out.

use std::fmt;
use std::rc::Rc;

use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, Visitor};
use zbus::wire::as_variant;
use zbus::wire::{Signature, Type, Variant};

/// Submenus below this are not shown.
pub const MAX_DEPTH: u32 = 8;
/// Of one menu, submenus included.
const MAX_ENTRIES: usize = 512;
const MAX_LABEL: usize = 200;
const MAX_ICON_NAME: usize = 4096;
const MAX_ICON_DATA: usize = 64 << 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Toggle {
    #[default]
    None,
    Check(bool),
    Radio(bool),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The application's number for it.
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub toggle: Toggle,
    pub icon_name: String,
    /// A PNG image.
    pub icon_data: Option<Rc<Vec<u8>>>,
    /// Has a submenu, even if nothing is in it yet.
    pub submenu: bool,
    pub children: Vec<Entry>,
}

/// The properties of one entry, as sent.
#[derive(Default)]
struct Properties {
    label: String,
    enabled: Option<bool>,
    visible: Option<bool>,
    kind: String,
    toggle_type: String,
    toggle_state: i32,
    icon_name: String,
    icon_data: Vec<u8>,
    children_display: String,
}

impl Type for Properties {
    const SIGNATURE: &'static Signature = <std::collections::HashMap<&str, Variant<'_>>>::SIGNATURE;
}

impl<'de> Deserialize<'de> for Properties {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Properties;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("the properties of a menu entry")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Properties, M::Error> {
                let mut all = Properties::default();
                while let Some(key) = map.next_key::<&str>()? {
                    if !matches!(
                        key,
                        "label"
                            | "enabled"
                            | "visible"
                            | "type"
                            | "toggle-type"
                            | "toggle-state"
                            | "icon-name"
                            | "icon-data"
                            | "children-display"
                    ) {
                        map.next_value::<IgnoredAny>()?;
                        continue;
                    }
                    let value = map.next_value::<Variant<'de>>()?;
                    let text = |value: Variant<'_>, max: usize| {
                        String::try_from(value)
                            .ok()
                            .filter(|t| t.len() <= max)
                            .unwrap_or_default()
                    };
                    match key {
                        "label" => {
                            let label = String::try_from(value).unwrap_or_default();
                            all.label = label.chars().take(2 * MAX_LABEL).collect();
                        }
                        "enabled" => all.enabled = bool::try_from(value).ok(),
                        "visible" => all.visible = bool::try_from(value).ok(),
                        "type" => all.kind = text(value, 32),
                        "toggle-type" => all.toggle_type = text(value, 32),
                        "toggle-state" => all.toggle_state = i32::try_from(value).unwrap_or(-1),
                        "icon-name" => all.icon_name = text(value, MAX_ICON_NAME),
                        "icon-data" => {
                            if let Variant::Array(array) = &value
                                && array.len() <= MAX_ICON_DATA
                            {
                                all.icon_data = Vec::try_from(value).unwrap_or_default();
                            }
                        }
                        _ => all.children_display = text(value, 32),
                    }
                }
                Ok(all)
            }
        }
        deserializer.deserialize_map(Read)
    }
}

/// An entry and its children, as `GetLayout` answers: `(ia{sv}av)`.
#[derive(serde::Deserialize, Type)]
pub(super) struct Layout(i32, Properties, Vec<Child>);

struct Child(Layout);

impl Type for Child {
    const SIGNATURE: &'static Signature = &Signature::Variant;
}

impl<'de> Deserialize<'de> for Child {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        as_variant::Deserialize::<Layout>::deserialize(deserializer).map(|v| Self(v.0))
    }
}

/// A label without its mnemonic underscores, as one line.
fn label(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '_' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    crate::tooltip::one_line(&out, MAX_LABEL)
}

impl Layout {
    /// The tree below this node, with what is invisible or too much left out.
    pub fn entry(self) -> Entry {
        let mut room = MAX_ENTRIES;
        self.build(0, &mut room)
    }

    fn build(self, depth: u32, room: &mut usize) -> Entry {
        let Layout(id, properties, children) = self;
        let submenu = properties.children_display == "submenu" || !children.is_empty();
        let mut kept: Vec<Entry> = Vec::new();
        if depth < MAX_DEPTH {
            for Child(child) in children {
                if child.1.visible == Some(false) {
                    continue;
                }
                if *room == 0 {
                    break;
                }
                *room -= 1;
                let child = child.build(depth + 1, room);
                // No separator first, or after another.
                if child.separator && kept.last().is_none_or(|last| last.separator) {
                    continue;
                }
                kept.push(child);
            }
        }
        if kept.last().is_some_and(|last| last.separator) {
            kept.pop();
        }
        let on = properties.toggle_state == 1;
        let png = properties.icon_data.starts_with(b"\x89PNG");
        Entry {
            id,
            label: label(&properties.label),
            enabled: properties.enabled.unwrap_or(true),
            separator: properties.kind == "separator",
            toggle: match properties.toggle_type.as_str() {
                "checkmark" => Toggle::Check(on),
                "radio" => Toggle::Radio(on),
                _ => Toggle::None,
            },
            icon_name: properties.icon_name,
            icon_data: png.then(|| Rc::new(properties.icon_data)),
            submenu,
            children: kept,
        }
    }
}

impl Entry {
    /// The entry of that number, at or below this one.
    pub fn find(&self, id: i32) -> Option<&Entry> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(id))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::wire::{LE, serialized::Context, to_bytes};

    use super::*;

    type Node<'a> = (i32, HashMap<&'a str, Variant<'a>>, Vec<Variant<'a>>);

    fn node<'a>(
        id: i32,
        properties: &[(&'a str, Variant<'a>)],
        children: Vec<Node<'a>>,
    ) -> Node<'a> {
        let properties = properties
            .iter()
            .map(|(k, v)| (*k, v.try_clone().unwrap()))
            .collect();
        let children = children
            .into_iter()
            .map(|c| Variant::from(zbus::wire::Structure::from(c)))
            .collect();
        (id, properties, children)
    }

    fn read(tree: Node<'_>) -> Entry {
        let data = to_bytes(Context::new(LE, 0), &tree).unwrap();
        data.deserialize::<Layout>().unwrap().0.entry()
    }

    #[test]
    fn properties_become_an_entry() {
        let png: &[u8] = b"\x89PNG rest";
        let tree = node(
            0,
            &[],
            vec![
                node(1, &[("type", "separator".into())], vec![]),
                node(
                    2,
                    &[
                        ("label", "_Open __now".into()),
                        ("enabled", false.into()),
                        ("toggle-type", "radio".into()),
                        ("toggle-state", 1.into()),
                        ("icon-data", png.to_vec().into()),
                        ("icon-name", "x".into()),
                        ("shortcut", "ignored".into()),
                    ],
                    vec![],
                ),
                node(3, &[("type", "separator".into())], vec![]),
                node(4, &[("type", "separator".into())], vec![]),
                node(5, &[("visible", false.into())], vec![]),
                node(
                    6,
                    &[("children-display", "submenu".into()), ("label", 7.into())],
                    vec![],
                ),
                node(7, &[("type", "separator".into())], vec![]),
            ],
        );
        let root = read(tree);
        let ids: Vec<i32> = root.children.iter().map(|e| e.id).collect();
        assert_eq!(ids, [2, 3, 6]);
        let open = &root.children[0];
        assert_eq!(open.label, "Open _now");
        assert!(!open.enabled);
        assert_eq!(open.toggle, Toggle::Radio(true));
        assert_eq!(open.icon_data.as_deref().unwrap(), png);
        let sub = root.find(6).unwrap();
        assert!(sub.submenu && sub.enabled);
        assert_eq!(sub.label, "");
    }

    #[test]
    fn huge_menus_are_cut() {
        let many = node(0, &[], (1..2000).map(|i| node(i, &[], vec![])).collect());
        assert_eq!(read(many).children.len(), MAX_ENTRIES);
        let long = "x".repeat(100_000);
        let icon = vec![0x89; MAX_ICON_DATA + 1];
        let tree = node(
            0,
            &[],
            vec![node(
                1,
                &[("label", long.as_str().into()), ("icon-data", icon.into())],
                vec![],
            )],
        );
        let entry = &read(tree).children[0];
        assert_eq!(entry.label.chars().count(), MAX_LABEL);
        assert!(entry.icon_data.is_none());
        let mut deep = node(12, &[], vec![]);
        for id in (0..12).rev() {
            deep = node(id, &[], vec![deep]);
        }
        let mut at = &read(deep);
        let mut depth = 0;
        while let Some(next) = at.children.first() {
            (at, depth) = (next, depth + 1);
        }
        assert_eq!(depth, MAX_DEPTH);
    }
}
