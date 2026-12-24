//! What a key means: the compositor's XKB keymap, the modifiers and the compose table of the
//! locale, through libxkbcommon. Only a popup that takes text uses it, and only while it is open
//! is anything compiled. No Wayland.

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

use xkbcommon::xkb::{self, Keysym, compose, keysyms};

/// Real keymaps take some ten kilobytes.
const MAX_KEYMAP: u32 = 1 << 20;
/// Added to Linux's code of a key, which Wayland sends, to get XKB's.
const EVDEV_OFFSET: u32 = 8;
/// The keysyms of the dead keys, and of Compose: what starts a sequence.
const DEAD_KEYS: std::ops::RangeInclusive<u32> = 0xfe50..=0xfe93;

/// What a key press asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Key {
    Text(String),
    Backspace,
    /// Ctrl+U.
    Clear,
    Escape,
    Enter,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
}

/// The serialized state that `wl_keyboard.modifiers` sends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub depressed: u32,
    pub latched: u32,
    pub locked: u32,
    pub group: u32,
}

struct Compiled {
    context: xkb::Context,
    keymap: xkb::Keymap,
    state: xkb::State,
    /// Loaded at the first key that starts a sequence.
    compose: Option<compose::State>,
}

impl Compiled {
    fn new(text: String) -> Option<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = xkb::Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )?;
        let state = xkb::State::new(&keymap);
        Some(Self {
            context,
            keymap,
            state,
            compose: None,
        })
    }
}

#[derive(Default)]
pub struct Keymap {
    /// The compositor's file, and its length.
    source: Option<(OwnedFd, u32)>,
    modifiers: Modifiers,
    compiled: Option<Compiled>,
    /// The keymap cannot be used, which has been said.
    broken: bool,
}

/// The locale whose sequences apply.
fn locale() -> OsString {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "C".into())
}

/// The text of a keymap file, which ends with a NUL.
fn read(file: &OwnedFd, size: u32) -> Option<String> {
    if size > MAX_KEYMAP {
        return None;
    }
    let file = std::fs::File::from(file.try_clone().ok()?);
    let mut data = vec![0; size as usize];
    // From the start, wherever the compositor left the position.
    file.read_exact_at(&mut data, 0).ok()?;
    let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
    data.truncate(end);
    String::from_utf8(data).ok()
}

impl Keymap {
    /// The compositor's keymap, of format `xkb_v1`.
    pub fn set_source(&mut self, file: OwnedFd, size: u32) {
        self.source = Some((file, size));
        self.compiled = None;
        self.broken = false;
    }

    /// There is no keymap, or none of a known format.
    pub fn forget(&mut self) {
        self.source = None;
        self.compiled = None;
    }

    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
        if let Some(compiled) = &mut self.compiled {
            update(&mut compiled.state, modifiers);
        }
    }

    /// Frees what is compiled; the next key compiles it again.
    pub fn release(&mut self) {
        self.compiled = None;
    }

    fn compiled(&mut self) -> Option<&mut Compiled> {
        if self.compiled.is_none() && !self.broken {
            let (file, size) = self.source.as_ref()?;
            self.compiled = read(file, *size).and_then(Compiled::new);
            match &mut self.compiled {
                Some(compiled) => update(&mut compiled.state, self.modifiers),
                None => {
                    self.broken = true;
                    eprintln!("specbar: cannot read the keymap: typing does not work");
                }
            }
        }
        self.compiled.as_mut()
    }

    /// Whether a held key is to repeat.
    pub fn repeats(&mut self, code: u32) -> bool {
        self.compiled().is_some_and(|c| {
            c.keymap
                .key_repeats(code.saturating_add(EVDEV_OFFSET).into())
        })
    }

    /// What pressing the key with Linux's code `code` asks for.
    pub fn press(&mut self, code: u32) -> Option<Key> {
        let compiled = self.compiled()?;
        let key = xkb::Keycode::new(code.saturating_add(EVDEV_OFFSET));
        let sym = compiled.state.key_get_one_sym(key);
        let active = |name| {
            compiled
                .state
                .mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE)
        };
        let (ctrl, held) = (
            active(xkb::MOD_NAME_CTRL),
            active(xkb::MOD_NAME_ALT) || active(xkb::MOD_NAME_LOGO),
        );
        if let Some(named) = named(sym) {
            if let Some(compose) = &mut compiled.compose {
                compose.reset();
            }
            return Some(named);
        }
        if held {
            return None;
        }
        if ctrl {
            // By what the key says without Ctrl, so that it works in any layout with a u.
            let plain = compiled.state.key_get_one_sym(key).raw();
            return (plain == keysyms::KEY_u || plain == keysyms::KEY_U).then_some(Key::Clear);
        }
        if compiled.compose.is_none()
            && (DEAD_KEYS.contains(&sym.raw()) || sym.raw() == keysyms::KEY_Multi_key)
        {
            compiled.compose = compose::Table::new_from_locale(
                &compiled.context,
                &locale(),
                compose::COMPILE_NO_FLAGS,
            )
            .ok()
            .map(|table| compose::State::new(&table, compose::STATE_NO_FLAGS));
        }
        if let Some(compose) = &mut compiled.compose
            && compose.feed(sym) == compose::FeedResult::Accepted
        {
            match compose.status() {
                compose::Status::Composing => return None,
                compose::Status::Composed => return text(compose.utf8().unwrap_or_default()),
                compose::Status::Cancelled => {
                    compose.reset();
                    return None;
                }
                compose::Status::Nothing => {}
            }
        }
        text(compiled.state.key_get_utf8(key))
    }
}

fn update(state: &mut xkb::State, m: Modifiers) {
    state.update_mask(m.depressed, m.latched, m.locked, 0, 0, m.group);
}

/// Printable text, or nothing.
fn text(text: String) -> Option<Key> {
    (!text.is_empty() && !text.chars().any(char::is_control)).then_some(Key::Text(text))
}

/// The keys that are not text, whatever the modifiers.
fn named(sym: Keysym) -> Option<Key> {
    Some(match sym.raw() {
        keysyms::KEY_Escape => Key::Escape,
        keysyms::KEY_Return | keysyms::KEY_KP_Enter => Key::Enter,
        keysyms::KEY_BackSpace => Key::Backspace,
        keysyms::KEY_Up | keysyms::KEY_KP_Up => Key::Up,
        keysyms::KEY_Down | keysyms::KEY_KP_Down => Key::Down,
        keysyms::KEY_Left | keysyms::KEY_KP_Left => Key::Left,
        keysyms::KEY_Right | keysyms::KEY_KP_Right => Key::Right,
        keysyms::KEY_Page_Up | keysyms::KEY_KP_Page_Up => Key::PageUp,
        keysyms::KEY_Page_Down | keysyms::KEY_KP_Page_Down => Key::PageDown,
        keysyms::KEY_Home | keysyms::KEY_KP_Home => Key::Home,
        keysyms::KEY_End | keysyms::KEY_KP_End => Key::End,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A keymap that needs no files of the system.
    const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes { minimum = 8; maximum = 255;
  <ESC> = 9; <AE01> = 10; <AD07> = 30; <AC01> = 38; <LFSH> = 50; <SPCE> = 65; <UP> = 111;
  <LCTL> = 37; <TLDE> = 49; };
xkb_types {
  type "ONE_LEVEL" { modifiers = none; level_name[1] = "Any"; };
  type "TWO_LEVEL" { modifiers = Shift; map[Shift] = 2; level_name[1] = "Base"; level_name[2] = "Shift"; };
};
xkb_compatibility {
  interpret Shift_L { action = SetMods(modifiers = Shift); };
  interpret Control_L { action = SetMods(modifiers = Control); };
};
xkb_symbols {
  name[group1] = "one"; name[group2] = "two";
  key <ESC> { [ Escape ] };
  key <AE01> { type = "TWO_LEVEL", [ 1, exclam ] };
  key <AD07> { type = "TWO_LEVEL", symbols[1] = [ u, U ], symbols[2] = [ udiaeresis, Udiaeresis ] };
  key <AC01> { type = "TWO_LEVEL", [ a, A ] };
  key <LFSH> { [ Shift_L ] };
  key <LCTL> { [ Control_L ] };
  key <SPCE> { [ space ] };
  key <UP> { [ Up ] };
  key <TLDE> { [ dead_acute ] };
  modifier_map Shift { <LFSH> };
  modifier_map Control { <LCTL> };
};
};"#;

    fn keymap(text: &str) -> Keymap {
        let fd = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        let mut file = std::fs::File::from(fd);
        file.write_all(text.as_bytes()).unwrap();
        file.write_all(&[0]).unwrap();
        let mut keymap = Keymap::default();
        keymap.set_source(file.into(), text.len() as u32 + 1);
        keymap
    }

    const ESC: u32 = 1;
    const ONE: u32 = 2;
    const U: u32 = 22;
    const A: u32 = 30;
    const UP: u32 = 103;
    const ACUTE: u32 = 41;

    fn typed(text: &str) -> Option<Key> {
        Some(Key::Text(text.to_owned()))
    }

    #[test]
    fn layout_modifiers_and_named_keys() {
        let mut keys = keymap(KEYMAP);
        assert_eq!(keys.press(A), typed("a"));
        assert!(keys.repeats(A));
        assert_eq!(keys.press(ESC), Some(Key::Escape));
        assert_eq!(keys.press(UP), Some(Key::Up));
        assert_eq!(keys.press(42 - 8), None, "a modifier");
        keys.set_modifiers(Modifiers {
            depressed: 1,
            ..Modifiers::default()
        });
        assert_eq!(keys.press(ONE), typed("!"));
        // The second layout, which also holds after compiling again.
        keys.set_modifiers(Modifiers {
            group: 1,
            ..Modifiers::default()
        });
        assert_eq!(keys.press(U), typed("ü"));
        keys.release();
        assert_eq!(keys.press(U), typed("ü"));
        // Control.
        keys.set_modifiers(Modifiers {
            depressed: 4,
            ..Modifiers::default()
        });
        assert_eq!(keys.press(U), Some(Key::Clear));
        assert_eq!(keys.press(A), None);
        assert_eq!(keys.press(1000), None);
    }

    #[test]
    fn a_dead_key_waits_for_the_next() {
        let mut keys = keymap(KEYMAP);
        keys.press(A);
        // The table of the system's locale, if it has one; a test must not need it.
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let table = compose::Table::new_from_buffer(
            &context,
            "<dead_acute> <a> : \"á\"\n",
            "C",
            compose::FORMAT_TEXT_V1,
            compose::COMPILE_NO_FLAGS,
        )
        .unwrap();
        let compiled = keys.compiled.as_mut().unwrap();
        compiled.compose = Some(compose::State::new(&table, compose::STATE_NO_FLAGS));
        assert_eq!(keys.press(ACUTE), None);
        assert_eq!(keys.press(A), typed("á"));
        assert_eq!(keys.press(A), typed("a"));
        // A sequence that leads nowhere is dropped.
        assert_eq!(keys.press(ACUTE), None);
        assert_eq!(keys.press(ONE), None);
        assert_eq!(keys.press(ONE), typed("1"));
    }

    #[test]
    fn a_useless_keymap_types_nothing() {
        for text in [
            "",
            "nonsense",
            "xkb_keymap {",
            &"x".repeat(MAX_KEYMAP as usize),
        ] {
            let mut keys = keymap(text);
            assert_eq!(keys.press(A), None);
            assert!(!keys.repeats(A));
        }
        assert_eq!(Keymap::default().press(A), None);
        // A length beyond the file.
        let mut short = keymap("x");
        let (file, _) = short.source.take().unwrap();
        short.set_source(file, 1000);
        assert_eq!(short.press(A), None);
    }
}
