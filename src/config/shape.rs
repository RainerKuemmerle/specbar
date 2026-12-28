//! What a configuration file may have, asked of the types that read it: a deserializer that
//! follows one path and notes what is asked for there. So the keys, the kinds of their values
//! and the choices are those of the code, for the JSON schema and for "it is a key of ...".

use serde::Deserialize;
use serde::de::value::Error;
use serde::de::{DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};

use super::tables::File;

/// The kind of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Bool,
    Integer,
    /// Also colours, fonts, glyphs and time formats.
    Text,
    /// One of these words.
    Choice(Vec<&'static str>),
    /// With the length that it must have, if it must have one.
    List(Box<Shape>, Option<usize>),
    /// A table with these keys and no others.
    Table(Vec<(&'static str, Shape)>),
    /// A table whose keys are names of one's own.
    Map(Box<Shape>),
}

/// The shape of the whole file.
pub fn shape() -> Shape {
    at(&mut Vec::new())
}

/// One step to what is asked about.
#[derive(Clone, Copy)]
enum Step {
    Field(&'static str),
    Element,
    Entry,
}

/// The kind of what is at `path`, without what it holds.
enum Kind {
    Bool,
    Integer,
    Text,
    Choice(Vec<&'static str>),
    List(Option<usize>),
    Table(&'static [&'static str]),
    Map,
}

fn at(path: &mut Vec<Step>) -> Shape {
    let mut found = None;
    let probe = Probe {
        path,
        found: &mut found,
    };
    // It fails once it has noted what is asked for.
    let _ = File::deserialize(probe);
    let mut below = |step| {
        path.push(step);
        let shape = at(path);
        path.pop();
        shape
    };
    match found.unwrap_or(Kind::Text) {
        Kind::Bool => Shape::Bool,
        Kind::Integer => Shape::Integer,
        Kind::Text => Shape::Text,
        Kind::Choice(choices) => Shape::Choice(choices),
        Kind::List(length) => Shape::List(Box::new(below(Step::Element)), length),
        Kind::Map => Shape::Map(Box::new(below(Step::Entry))),
        Kind::Table(fields) => Shape::Table(
            fields
                .iter()
                .map(|&field| (field, below(Step::Field(field))))
                .collect(),
        ),
    }
}

/// How `toml` hands a value with its place to `Spanned`.
const SPANNED: [&str; 3] = [
    "$__serde_spanned_private_start",
    "$__serde_spanned_private_end",
    "$__serde_spanned_private_value",
];

struct Probe<'a> {
    path: &'a [Step],
    found: &'a mut Option<Kind>,
}

fn noted<T>() -> Result<T, Error> {
    Err(Error::custom("noted"))
}

impl Probe<'_> {
    fn note<T>(self, kind: Kind) -> Result<T, Error> {
        *self.found = Some(kind);
        noted()
    }
}

/// A table with one entry, or a list with one element, which the path goes on into.
struct One<'a> {
    key: &'static str,
    path: &'a [Step],
    found: &'a mut Option<Kind>,
    given: bool,
}

impl<'de> MapAccess<'de> for One<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        if std::mem::replace(&mut self.given, true) {
            return Ok(None);
        }
        seed.deserialize(serde::de::value::BorrowedStrDeserializer::new(self.key))
            .map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        seed.deserialize(Probe {
            path: self.path,
            found: self.found,
        })
    }
}

impl<'de> SeqAccess<'de> for One<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        let probe = Probe {
            path: self.path,
            found: self.found,
        };
        seed.deserialize(probe).map(Some)
    }
}

/// The three entries of a value with its place.
struct Placed<'a> {
    next: usize,
    path: &'a [Step],
    found: &'a mut Option<Kind>,
}

impl<'de> MapAccess<'de> for Placed<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        match SPANNED.get(self.next) {
            Some(key) => seed
                .deserialize(serde::de::value::BorrowedStrDeserializer::new(key))
                .map(Some),
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        self.next += 1;
        if self.next < SPANNED.len() {
            return seed.deserialize(serde::de::value::U64Deserializer::new(0));
        }
        seed.deserialize(Probe {
            path: self.path,
            found: self.found,
        })
    }
}

impl<'de> Deserializer<'de> for Probe<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        noted()
    }

    fn deserialize_bool<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        self.note(Kind::Bool)
    }

    fn deserialize_i64<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        self.note(Kind::Integer)
    }

    fn deserialize_str<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        self.note(Kind::Text)
    }

    fn deserialize_string<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        self.note(Kind::Text)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_some(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Error> {
        self.note(Kind::Choice(variants.to_vec()))
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let Some((_, path)) = self.path.split_first() else {
            return self.note(Kind::List(None));
        };
        visitor.visit_seq(One {
            key: "",
            path,
            found: self.found,
            given: false,
        })
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        length: usize,
        visitor: V,
    ) -> Result<V::Value, Error> {
        if self.path.is_empty() {
            return self.note(Kind::List(Some(length)));
        }
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let Some((_, path)) = self.path.split_first() else {
            return self.note(Kind::Map);
        };
        visitor.visit_map(One {
            key: "x",
            path,
            found: self.found,
            given: false,
        })
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        if fields == SPANNED {
            return visitor.visit_map(Placed {
                next: 0,
                path: self.path,
                found: self.found,
            });
        }
        let Some((Step::Field(key), path)) = self.path.split_first() else {
            return self.note(Kind::Table(fields));
        };
        visitor.visit_map(One {
            key,
            path,
            found: self.found,
            given: false,
        })
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 i128 u8 u16 u32 u64 u128 f32 f64 char bytes byte_buf unit unit_struct
        newtype_struct tuple_struct identifier ignored_any
    }
}

/// The tables of the file that have the key `key`, as their headers name them.
pub(crate) fn tables_with(key: &str) -> Vec<String> {
    let Shape::Table(tables) = shape() else {
        return Vec::new();
    };
    let has =
        |shape: &Shape| matches!(shape, Shape::Table(keys) if keys.iter().any(|k| k.0 == key));
    tables
        .iter()
        .filter_map(|(name, shape)| match shape {
            Shape::Table(_) => has(shape).then(|| format!("[{name}]")),
            Shape::Map(of) => has(of).then(|| format!("[{name}.NAME]")),
            Shape::List(of, _) => has(of).then(|| format!("[[{name}]]")),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(mut shape: &'a Shape, path: &str) -> &'a Shape {
        for key in path.split('.') {
            shape = match shape {
                Shape::Table(keys) => &keys.iter().find(|k| k.0 == key).expect(path).1,
                Shape::Map(of) | Shape::List(of, _) if key == "*" => of,
                other => panic!("{path}: {other:?}"),
            };
        }
        shape
    }

    #[test]
    fn the_shape_is_that_of_the_types() {
        let shape = shape();
        assert_eq!(*get(&shape, "panel.size"), Shape::Integer);
        assert_eq!(*get(&shape, "clock.color"), Shape::Text);
        assert_eq!(*get(&shape, "tray.icon_asb"), {
            Shape::List(Box::new(Shape::Integer), Some(3))
        });
        assert_eq!(*get(&shape, "background.*.hover.fill"), Shape::Text);
        assert_eq!(*get(&shape, "monitor.*.items.*"), Shape::Text);
        assert_eq!(*get(&shape, "clock.lines.*.format"), Shape::Text);
        assert_eq!(*get(&shape, "script.*.states.*"), Shape::Text);
        assert_eq!(*get(&shape, "keyboard_layout.names.*"), Shape::Text);
        assert_eq!(*get(&shape, "palette.*"), Shape::Text);
        assert_eq!(*get(&shape, "osd.show.*"), {
            Shape::Choice(vec![
                "volume",
                "microphone",
                "brightness",
                "power",
                "keyboard-layout",
            ])
        });
        assert_eq!(
            tables_with("items"),
            ["[panel]", "[group.NAME]", "[[monitor]]"]
        );
        assert_eq!(tables_with("submenu_delay"), ["[menu]"]);
        assert!(tables_with("nothing").is_empty());
    }
}
