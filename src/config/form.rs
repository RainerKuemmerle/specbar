//! What is wrong with the form of a file: a syntax error, an unknown key, a value of the wrong
//! type or out of bounds. serde stops at the first; to find them all, the file is read again in
//! small parts of its spanned tree, and what is wrong is taken out of a part until it reads.

use std::borrow::Cow;
use std::ops::Range;

use serde::de::DeserializeOwned;
use toml::Spanned;
use toml::de::{DeArray, DeTable, DeValue, Deserializer};

use super::suggest;

/// More mistakes of form than this are not looked for.
pub(crate) const MAX_FOUND: usize = 500;
/// In one table, of those that serde tells one at a time.
const MAX_IN_PART: usize = 64;
/// Tables whose entries are read on their own.
const BY_ENTRY: [&str; 3] = ["button", "script", "background"];

/// One step to a value of the tree: a key, or a place in an array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Key(String),
    At(usize),
}

/// A mistake of form.
#[derive(Debug)]
pub(crate) struct Fault {
    /// Of what is wrong.
    pub(crate) path: Vec<Step>,
    /// Where in the text it is.
    pub(crate) span: Range<usize>,
    /// What serde says of it.
    pub(crate) message: String,
}

/// The keys of a path, as messages write them: without the places in arrays.
pub(crate) fn dotted(path: &[Step]) -> String {
    let keys: Vec<&str> = path
        .iter()
        .filter_map(|step| match step {
            Step::Key(key) => Some(key.as_str()),
            Step::At(_) => None,
        })
        .collect();
    keys.join(".")
}

/// What could be read of a file, and what is wrong with it.
pub(crate) struct Read<T> {
    /// `None` after a syntax error.
    pub(crate) value: Option<T>,
    pub(crate) faults: Vec<Fault>,
    /// There are more than were looked for.
    pub(crate) more: bool,
}

/// The tree of a text that has no syntax error.
pub(crate) fn tree(text: &str) -> Option<Spanned<DeTable<'_>>> {
    DeTable::parse(text).ok()
}

/// Reads `text`. A file without mistakes is read by `toml::from_str` and nothing else.
pub(crate) fn read<T: DeserializeOwned>(text: &str) -> Read<T> {
    let first = match toml::from_str(text) {
        Ok(value) => {
            return Read {
                value: Some(value),
                faults: Vec::new(),
                more: false,
            };
        }
        Err(e) => e,
    };
    let root = match DeTable::parse(text) {
        Ok(root) => root,
        // The rest cannot be read, so only this is told.
        Err(e) => {
            let fault = Fault {
                path: Vec::new(),
                span: e.span().unwrap_or_default(),
                message: e.message().to_owned(),
            };
            return Read {
                value: None,
                faults: vec![fault],
                more: false,
            };
        }
    };
    let span = root.span();
    let mut faults = Vec::new();
    let mut more = false;
    let mut good = DeTable::new();
    for (key, value) in root.into_inner() {
        let name = key.get_ref().to_string();
        let span = value.span();
        match value.into_inner() {
            DeValue::Table(table) if BY_ENTRY.contains(&name.as_str()) => {
                let mut kept = DeTable::new();
                for (entry, value) in table {
                    let mut only = DeTable::new();
                    only.insert(entry.clone(), value);
                    let part = whole(&key, span.clone(), DeValue::Table(only));
                    let part = prune::<T>(part, &mut faults, &mut more);
                    if let Some(DeValue::Table(table)) = take(part, &name) {
                        kept.extend(table);
                    }
                }
                good.insert(key, Spanned::new(span, DeValue::Table(kept)));
            }
            DeValue::Array(array) if name == "monitor" => {
                let mut kept = DeArray::default();
                for (at, element) in array.into_iter().enumerate() {
                    let mut only = DeArray::default();
                    only.push(element);
                    let part = whole(&key, span.clone(), DeValue::Array(only));
                    let found = faults.len();
                    let part = prune::<T>(part, &mut faults, &mut more);
                    // Its place in the whole file, not in the part.
                    for fault in &mut faults[found..] {
                        if let Some(Step::At(place)) = fault.path.get_mut(1) {
                            *place = at;
                        }
                    }
                    if let Some(DeValue::Array(array)) = take(part, &name) {
                        for element in array {
                            kept.push(element);
                        }
                    }
                }
                good.insert(key, Spanned::new(span, DeValue::Array(kept)));
            }
            value => {
                let part = whole(&key, span.clone(), value);
                let part = prune::<T>(part, &mut faults, &mut more);
                if let Some(value) = take(part, &name) {
                    good.insert(key, Spanned::new(span, value));
                }
            }
        }
    }
    let value = match deserialize::<T>(Spanned::new(span, good)) {
        Ok(value) => Some(value),
        Err(e) => {
            // Every part reads, so this is not expected.
            if faults.is_empty() {
                faults.push(Fault {
                    path: Vec::new(),
                    span: e.span().unwrap_or_default(),
                    message: e.message().to_owned(),
                });
            }
            None
        }
    };
    if faults.is_empty() {
        // Nothing was found to be wrong, but the file as a whole did not read.
        faults.push(Fault {
            path: Vec::new(),
            span: first.span().unwrap_or_default(),
            message: first.message().to_owned(),
        });
    }
    Read {
        value,
        faults,
        more,
    }
}

fn deserialize<T: DeserializeOwned>(root: Spanned<DeTable<'_>>) -> Result<T, toml::de::Error> {
    T::deserialize(Deserializer::from(root))
}

/// A file with `value` under `key` and nothing else.
fn whole<'i>(
    key: &Spanned<Cow<'i, str>>,
    span: Range<usize>,
    value: DeValue<'i>,
) -> Spanned<DeTable<'i>> {
    let mut table = DeTable::new();
    table.insert(key.clone(), Spanned::new(span.clone(), value));
    Spanned::new(span, table)
}

fn take<'i>(part: Option<Spanned<DeTable<'i>>>, name: &str) -> Option<DeValue<'i>> {
    part?.into_inner().remove(name).map(Spanned::into_inner)
}

/// Takes out of `part` what is wrong until it reads; `None` if nothing of it can be kept.
fn prune<'i, T: DeserializeOwned>(
    mut part: Spanned<DeTable<'i>>,
    faults: &mut Vec<Fault>,
    more: &mut bool,
) -> Option<Spanned<DeTable<'i>>> {
    // What has been taken out: a table that then lacks it is not told of that.
    let mut gone: Vec<Vec<Step>> = Vec::new();
    for _ in 0..MAX_IN_PART {
        if faults.len() >= MAX_FOUND {
            *more = true;
            return None;
        }
        let Err(e) = deserialize::<T>(part.clone()) else {
            return Some(part);
        };
        let message = e.message().to_owned();
        let at = e.span().unwrap_or_else(|| part.span());
        let (mut path, span) = locate(part.get_ref(), &at).unwrap_or_else(|| {
            let first = part.get_ref().keys().next();
            let path = first.map(|k| vec![Step::Key(k.get_ref().to_string())]);
            (path.unwrap_or_default(), at.clone())
        });
        if let Some(missing) = message.strip_prefix("missing field `") {
            // A line of a clock without its format, say: the whole line goes.
            let field = missing.trim_end_matches('`');
            let mut inner = path.clone();
            inner.push(Step::Key(field.to_owned()));
            // Nor of a key that is there, but written wrongly: that has been said.
            let misspelt = gone.iter().filter_map(|gone| gone.split_last());
            let misspelt = misspelt.filter(|(_, table)| *table == path).any(|(key, _)| {
                matches!(key, Step::Key(key) if suggest::nearest(key, [field]).is_some())
            });
            if !gone.contains(&inner) && !misspelt {
                faults.push(Fault {
                    path: path.clone(),
                    span,
                    message,
                });
            }
        } else if message.starts_with("unknown field `") {
            // All of this table at once, however many there are.
            let known = backticked(&message).split_off(1);
            path.pop();
            let table = table_at(part.get_mut(), &path)?;
            let unknown: Vec<(String, Range<usize>)> = table
                .keys()
                .filter(|k| !known.iter().any(|name| *name == k.get_ref().as_ref()))
                .map(|k| (k.get_ref().to_string(), k.span()))
                .collect();
            if unknown.is_empty() {
                return None;
            }
            let expected = message.split_once("`, ").map_or("", |(_, rest)| rest);
            for (name, span) in unknown {
                table.remove(name.as_str());
                if faults.len() >= MAX_FOUND {
                    *more = true;
                    continue;
                }
                let mut path = path.clone();
                path.push(Step::Key(name.clone()));
                gone.push(path.clone());
                faults.push(Fault {
                    path,
                    span,
                    message: format!("unknown field `{name}`, {expected}"),
                });
            }
            continue;
        } else {
            faults.push(Fault {
                path: path.clone(),
                span,
                message,
            });
        }
        // An item of a list of plain values takes the list with it, or else its length would be
        // wrong in turn.
        while matches!(path.last(), Some(Step::At(_))) && !is_table(part.get_mut(), &path) {
            path.pop();
        }
        gone.push(path.clone());
        remove(part.get_mut(), &path);
    }
    *more = true;
    None
}

/// The names between backticks, every second piece.
pub(crate) fn backticked(message: &str) -> Vec<String> {
    message
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The key or value that `at` is the span of, or else the smallest that contains it.
fn locate(table: &DeTable<'_>, at: &Range<usize>) -> Option<(Vec<Step>, Range<usize>)> {
    let mut best: Option<(bool, usize, Vec<Step>, Range<usize>)> = None;
    visit(table, &mut Vec::new(), &mut |path, span| {
        let exact = *span == *at;
        if !exact && !(span.start <= at.start && at.end <= span.end) {
            return;
        }
        let size = span.len();
        let better = best.as_ref().is_none_or(|(was, other, deep, _)| {
            (exact, *other, path.len()) > (*was, size, deep.len())
        });
        if better {
            best = Some((exact, size, path.to_vec(), span.clone()));
        }
    });
    best.map(|(exact, _, path, span)| (path, if exact { span } else { at.clone() }))
}

/// Calls `found` with each key and value below `table` and its span.
fn visit(
    table: &DeTable<'_>,
    path: &mut Vec<Step>,
    found: &mut impl FnMut(&[Step], &Range<usize>),
) {
    for (key, value) in table {
        path.push(Step::Key(key.get_ref().to_string()));
        found(path, &key.span());
        visit_value(value, path, found);
        path.pop();
    }
}

fn visit_value(
    value: &Spanned<DeValue<'_>>,
    path: &mut Vec<Step>,
    found: &mut impl FnMut(&[Step], &Range<usize>),
) {
    found(path, &value.span());
    match value.get_ref() {
        DeValue::Table(table) => visit(table, path, found),
        DeValue::Array(array) => {
            for (at, element) in array.iter().enumerate() {
                path.push(Step::At(at));
                visit_value(element, path, found);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The key and the value at `path`, both as spans.
pub(crate) fn spans(table: &DeTable<'_>, path: &[Step]) -> Option<(Range<usize>, Range<usize>)> {
    let Some((Step::Key(name), rest)) = path.split_first() else {
        return None;
    };
    let (key, value) = table.get_key_value(name.as_str())?;
    let mut value = value;
    let mut rest = rest;
    loop {
        match (rest.split_first(), value.get_ref()) {
            (None, _) => return Some((key.span(), value.span())),
            (Some((Step::Key(_), _)), DeValue::Table(table)) => return spans(table, rest),
            (Some((Step::At(at), after)), DeValue::Array(array)) => {
                value = array.get(*at)?;
                rest = after;
            }
            _ => return None,
        }
    }
}

/// The value at `path`, to be changed. A place in an array is the first one of what is left.
fn value_at<'a, 'i>(table: &'a mut DeTable<'i>, path: &[Step]) -> Option<&'a mut DeValue<'i>> {
    let (Step::Key(name), rest) = path.split_first()? else {
        return None;
    };
    let mut value = table.get_mut(name.as_str())?.get_mut();
    let mut rest = rest;
    while let Some((step, after)) = rest.split_first() {
        match (step, value) {
            (Step::Key(_), DeValue::Table(table)) => return value_at(table, rest),
            (Step::At(at), DeValue::Array(array)) => value = array.get_mut(*at)?.get_mut(),
            _ => return None,
        }
        rest = after;
    }
    Some(value)
}

fn table_at<'a, 'i>(table: &'a mut DeTable<'i>, path: &[Step]) -> Option<&'a mut DeTable<'i>> {
    if path.is_empty() {
        return Some(table);
    }
    match value_at(table, path)? {
        DeValue::Table(table) => Some(table),
        _ => None,
    }
}

fn is_table(table: &mut DeTable<'_>, path: &[Step]) -> bool {
    matches!(value_at(table, path), Some(DeValue::Table(_)))
}

/// Takes out what is at `path`; an array that this empties goes too.
fn remove(table: &mut DeTable<'_>, path: &[Step]) {
    let Some((last, parent)) = path.split_last() else {
        return;
    };
    match last {
        Step::Key(name) => {
            if let Some(table) = table_at(table, parent) {
                table.remove(name.as_str());
            }
        }
        Step::At(at) => {
            let Some(DeValue::Array(array)) = value_at(table, parent) else {
                return;
            };
            let kept = array.clone().into_iter().enumerate();
            let left: DeArray<'_> = kept
                .filter(|(n, _)| n != at)
                .map(|(_, element)| element)
                .collect();
            let empty = left.is_empty();
            *array = left;
            if empty {
                remove(table, parent);
            }
        }
    }
}
