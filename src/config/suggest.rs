//! "Did you mean": the known name that is nearest to a mistyped one.

/// Longer names are not compared.
const MAX_NAME: usize = 64;

/// How many mistakes of typing a name of this length may have to be taken for another.
fn allowed(length: usize) -> usize {
    match length {
        0..=2 => 0,
        3..=4 => 1,
        5..=8 => 2,
        _ => 3,
    }
}

/// Lower case, with `-` for `_`: what differs only in that is meant.
fn plain(name: &str) -> String {
    name.to_lowercase().replace('_', "-")
}

/// The one of `known` that `name` was probably meant to be; `None` if none is near.
pub(crate) fn nearest<'a>(name: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    if name.chars().count() > MAX_NAME {
        return None;
    }
    let name = plain(name);
    let length = name.chars().count();
    let mut best: Option<(usize, &str)> = None;
    for candidate in known {
        if candidate.chars().count() > MAX_NAME {
            continue;
        }
        let other = plain(candidate);
        if other == name {
            return Some(candidate);
        }
        let far = distance(&name, &other);
        // Not every letter of a short name may be another.
        if far <= allowed(length.max(other.chars().count()))
            && far < length
            && best.is_none_or(|(so_far, _)| far < so_far)
        {
            best = Some((far, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

/// The edits from `a` to `b`: a letter more, less or other, or two neighbours swapped.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before = vec![0; b.len() + 1];
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut next = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            next[j] = (row[j] + 1).min(next[j - 1] + 1).min(row[j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                next[j] = next[j].min(before[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut row, next);
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        for (a, b, far) in [
            ("", "", 0),
            ("abc", "", 3),
            ("width", "widht", 1),
            ("clock", "clok", 1),
            ("kitten", "sitting", 3),
        ] {
            assert_eq!(distance(a, b), far, "{a} {b}");
            assert_eq!(distance(b, a), far, "{b} {a}");
        }
    }

    #[test]
    fn what_is_near_is_suggested() {
        let known = [
            "clock",
            "taskbar",
            "tray",
            "microphone-in-use",
            "size",
            "width",
        ];
        for (typed, meant) in [
            ("clok", Some("clock")),
            ("Clock", Some("clock")),
            ("TRAY", Some("tray")),
            ("taskbra", Some("taskbar")),
            ("microphone_in_use", Some("microphone-in-use")),
            ("widht", Some("width")),
            ("sise", Some("size")),
            ("colour", None),
            ("menu", None),
            ("x", None),
            ("", None),
        ] {
            assert_eq!(nearest(typed, known), meant, "{typed:?}");
        }
        // Of two as near, the first.
        assert_eq!(nearest("bax", ["bar", "box"]), Some("bar"));
        assert_eq!(nearest(&"a".repeat(65), ["a"]), None);
    }
}
