//! The bar's own words in the user's language: the files of `translations/`, the choice of one,
//! plurals and placeholders. See `docs/translating.md` and `specs/031-translations/`.

use std::collections::{BTreeMap, HashMap};

use crate::locale::Names;

include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The source of every text, and what shows where a translation has none.
const ENGLISH: &str = "en";
/// Of a file of a script's own.
pub const MAX_ENTRIES: usize = 256;
const MAX_NAME: usize = 64;
const MAX_TEXT: usize = 1024;
/// All names and texts of one such file, as variables.
const MAX_ENVIRONMENT: usize = 32 << 10;
/// Of `LANGUAGE`.
const MAX_CANDIDATES: usize = 16;

macro_rules! keys {
    ($($key:ident = $name:literal,)*) => {
        /// The texts that the bar writes itself, as `translations/en.toml` names them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key { $($key,)* }

        impl Key {
            pub const ALL: &[Self] = &[$(Self::$key,)*];

            pub fn name(self) -> &'static str {
                match self { $(Self::$key => $name,)* }
            }
        }
    };
}

keys! {
    BatteryPercent = "battery_percent",
    BatteryDischargingLeft = "battery_discharging_left",
    BatteryDischarging = "battery_discharging",
    BatteryChargingUntil = "battery_charging_until",
    BatteryCharging = "battery_charging",
    BatteryFull = "battery_full",
    BatteryPlugged = "battery_plugged",
    BatteryLine = "battery_line",
    StateCharging = "battery_state_charging",
    StateDischarging = "battery_state_discharging",
    StateFull = "battery_state_full",
    StateNotCharging = "battery_state_not_charging",
    StateNotInUse = "battery_state_not_in_use",
    TimeMinutes = "time_minutes",
    TimeHours = "time_hours",
    VolumePercent = "volume_percent",
    VolumeMuted = "volume_muted",
    VolumeOutput = "volume_output",
    VolumeMicrophone = "volume_microphone",
    VolumeNoDevice = "volume_no_device",
    VolumeOpenMixer = "volume_open_mixer",
    UnnamedDevice = "unnamed_device",
    MicrophoneInUse = "microphone_in_use",
    UnknownProgram = "unknown_program",
    Brightness = "brightness",
    KeepAwakeOn = "keep_awake_on",
    KeepAwakeOff = "keep_awake_off",
    Workspace = "workspace",
    MenuSearch = "menu_search",
    MenuNoMatches = "menu_no_matches",
    MenuNoApps = "menu_no_apps",
    Accessories = "category_accessories",
    Development = "category_development",
    Education = "category_education",
    Games = "category_games",
    Graphics = "category_graphics",
    Internet = "category_internet",
    Multimedia = "category_multimedia",
    Office = "category_office",
    Science = "category_science",
    Settings = "category_settings",
    System = "category_system",
    Other = "category_other",
    Lock = "session_lock",
    LogOut = "session_log_out",
    Suspend = "session_suspend",
    Restart = "session_restart",
    ShutDown = "session_shut_down",
    FailedStart = "failed_start",
    FailedTimeout = "failed_timeout",
    FailedEnded = "failed_ended",
    FailedStatus = "failed_status",
    FailedSignal = "failed_signal",
    MistakeKept = "mistake_kept",
    MistakeMore = "mistake_more",
    MistakesLeft = "mistakes_left",
    MistakesLeftLeast = "mistakes_left_least",
    MistakeHint = "mistake_hint",
}

/// Which form of a counted text a whole number takes, as CLDR names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    One,
    Few,
    Many,
    Other,
}

impl Form {
    fn name(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }

    /// In the table that scripts are handed.
    fn letter(self) -> char {
        match self {
            Self::One => 'o',
            Self::Few => 'f',
            Self::Many => 'm',
            Self::Other => 'x',
        }
    }
}

/// The plural rules that a file may name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    /// English, German, Spanish, Italian, European Portuguese, Dutch.
    #[default]
    OneOther,
    /// Also 0 is one.
    French,
    Polish,
    /// Russian, Ukrainian, Belarusian.
    EastSlavic,
    /// Czech and Slovak.
    Czech,
    /// Japanese, Chinese and others without plural.
    None,
}

impl Rule {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "one_other" => Self::OneOther,
            "french" => Self::French,
            "polish" => Self::Polish,
            "east_slavic" => Self::EastSlavic,
            "czech" => Self::Czech,
            "none" => Self::None,
            _ => return Option::None,
        })
    }

    /// The forms that an entry must have.
    pub fn forms(self) -> &'static [Form] {
        use Form::{Few, Many, One, Other};
        match self {
            Self::OneOther | Self::French => &[One, Other],
            Self::Polish | Self::EastSlavic => &[One, Few, Many],
            Self::Czech => &[One, Few, Other],
            Self::None => &[Other],
        }
    }

    pub fn form(self, n: u64) -> Form {
        let few = (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100));
        match self {
            Self::OneOther if n == 1 => Form::One,
            Self::French if n <= 1 => Form::One,
            Self::Polish if n == 1 => Form::One,
            Self::Polish if few => Form::Few,
            Self::EastSlavic if n % 10 == 1 && n % 100 != 11 => Form::One,
            Self::EastSlavic if few => Form::Few,
            Self::Polish | Self::EastSlavic => Form::Many,
            Self::Czech if n == 1 => Form::One,
            Self::Czech if (2..=4).contains(&n) => Form::Few,
            _ => Form::Other,
        }
    }

    /// Whether `form` stands for a single number, so that its text need not say it.
    fn exact(self, form: Form) -> bool {
        form == Form::One && matches!(self, Self::OneOther | Self::Polish | Self::Czech)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Entry {
    Text(String),
    Counted(Vec<(Form, String)>),
}

/// What one file says that can be used.
#[derive(Debug, Default)]
pub struct Language {
    pub rule: Rule,
    /// Of month and day names.
    pub locale: String,
    text: HashMap<String, Entry>,
}

/// The names between braces, sorted.
fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = text
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase()))
        .collect();
    found.sort_unstable();
    found
}

/// Why `text` cannot be shown in place of an English one with the placeholders `wanted`.
fn flaw(text: &str, wanted: &[&str], count_optional: bool) -> Option<String> {
    if text.trim().is_empty() {
        return Some("is empty".to_owned());
    }
    if text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}'))
    {
        return Some("has a control character".to_owned());
    }
    let found = placeholders(text);
    let without_count = || {
        let rest = wanted.iter().copied().filter(|name| *name != "count");
        count_optional && found.iter().copied().eq(rest)
    };
    (found != wanted && !without_count())
        .then(|| format!("has the placeholders {found:?}, not {wanted:?}"))
}

impl Language {
    /// Of the entries that can be used.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.text.keys().map(String::as_str)
    }

    /// Reads a file: what can be used of it, and what is wrong with it. `english` is `None` for
    /// the English file itself, whose entries are tables that also say where they appear.
    pub fn read(file: &str, english: Option<&Self>) -> (Self, Vec<String>) {
        let mut language = Self::default();
        let mut problems = Vec::new();
        let table: toml::Table = match file.parse() {
            Ok(table) => table,
            Err(e) => return (language, vec![format!("not TOML: {e}")]),
        };
        let header = |name: &str| table.get("language")?.get(name)?.as_str();
        match header("plural").and_then(Rule::named) {
            Some(rule) => language.rule = rule,
            None => problems.push("[language] plural: missing or unknown".to_owned()),
        }
        match header("locale").filter(|name| Names::find(name).is_some()) {
            Some(locale) => locale.clone_into(&mut language.locale),
            None => problems.push("[language] locale: missing or unknown".to_owned()),
        }
        let Some(entries) = table.get("text").and_then(toml::Value::as_table) else {
            problems.push("no [text] table".to_owned());
            return (language, problems);
        };
        for (key, value) in entries {
            match language.entry(key, value, english) {
                Ok(entry) => {
                    language.text.insert(key.clone(), entry);
                }
                Err(problem) => problems.push(format!("{key}: {problem}")),
            }
        }
        for key in english.iter().flat_map(|e| e.text.keys()) {
            if !entries.contains_key(key) {
                problems.push(format!("{key}: missing"));
            }
        }
        problems.sort();
        (language, problems)
    }

    fn entry(
        &self,
        key: &str,
        value: &toml::Value,
        english: Option<&Self>,
    ) -> Result<Entry, String> {
        let original = match english {
            Some(english) => Some(english.text.get(key).ok_or("unknown key")?),
            None => None,
        };
        let mut table = value.as_table().cloned();
        // In English a table also says where the text appears.
        if original.is_none() {
            let table = table.as_mut().ok_or("expected a table")?;
            let place = table.remove("where");
            if place.as_ref().and_then(toml::Value::as_str).is_none() {
                return Err("does not say `where` it appears".to_owned());
            }
            if let Some(text) = table.remove("text") {
                if !table.is_empty() {
                    return Err("both a text and plural forms".to_owned());
                }
                let text = text.as_str().ok_or("`text` is no string")?;
                let flaw = flaw(text, &placeholders(text), false);
                return flaw.map_or_else(|| Ok(Entry::Text(text.to_owned())), Err);
            }
        }
        let wanted: Vec<&str> = match original {
            Some(Entry::Text(text)) => placeholders(text),
            // `other` says all that a counted text takes.
            Some(Entry::Counted(forms)) => forms
                .iter()
                .find(|(form, _)| *form == Form::Other)
                .map(|(_, text)| placeholders(text))
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let counted = match original {
            Some(Entry::Counted(_)) => true,
            Some(Entry::Text(_)) => false,
            None => true,
        };
        if !counted {
            let text = value.as_str().ok_or("expected a string")?;
            let flaw = flaw(text, &wanted, false);
            return flaw.map_or_else(|| Ok(Entry::Text(text.to_owned())), Err);
        }
        let table = table.ok_or("expected a table of plural forms")?;
        self.forms(table, original.is_some().then_some(&wanted[..]))
    }

    /// A counted entry. `wanted` are the placeholders of the original; `None` without one.
    fn forms(&self, mut table: toml::Table, wanted: Option<&[&str]>) -> Result<Entry, String> {
        let mut forms = Vec::new();
        for &form in self.rule.forms() {
            let name = form.name();
            let value = table
                .remove(name)
                .ok_or(format!("form `{name}` is missing"))?;
            let text = value
                .as_str()
                .ok_or(format!("form `{name}` is no string"))?;
            let own;
            let wanted = if let Some(wanted) = wanted {
                wanted
            } else {
                own = placeholders(text);
                &own
            };
            if let Some(flaw) = flaw(text, wanted, self.rule.exact(form)) {
                return Err(format!("form `{name}` {flaw}"));
            }
            forms.push((form, text.to_owned()));
        }
        match table.keys().next() {
            Some(extra) => Err(format!(
                "form `{}` is not one of this language",
                shown(extra)
            )),
            None => Ok(Entry::Counted(forms)),
        }
    }
}

/// A name from a file, as it may appear in a message.
fn shown(name: &str) -> String {
    name.chars()
        .take(MAX_NAME)
        .flat_map(char::escape_debug)
        .collect()
}

/// The texts of a script's own translation file. There is no original to compare them with.
#[derive(Debug, Default)]
pub struct ScriptFile {
    /// `None` where `[language]` does not say.
    rule: Option<Rule>,
    locale: Option<String>,
    text: BTreeMap<String, Entry>,
}

impl ScriptFile {
    /// Reads a file: what can be used of it, and what is wrong with it. `Err` for one of which
    /// nothing can be used.
    pub fn read(file: &str) -> Result<(Self, Vec<String>), String> {
        let table: toml::Table = file.parse().map_err(|e: toml::de::Error| {
            let line = e.span().map_or(1, |span| {
                1 + file[..span.start.min(file.len())].matches('\n').count()
            });
            let what: String = e.message().chars().filter(|c| !c.is_control()).collect();
            format!("not TOML: line {line}: {what}")
        })?;
        let Some(entries) = table.get("text").and_then(toml::Value::as_table) else {
            return Err("no [text] table".to_owned());
        };
        let header = |name: &str| table.get("language")?.get(name)?.as_str();
        let mut problems = Vec::new();
        let rule = header("plural").and_then(Rule::named);
        if rule.is_none() {
            problems.push("[language] plural: missing or unknown".to_owned());
        }
        let locale = header("locale").filter(|name| Names::find(name).is_some());
        if locale.is_none() {
            problems.push("[language] locale: missing or unknown".to_owned());
        }
        let reader = Language {
            rule: rule.unwrap_or_default(),
            ..Language::default()
        };
        let mut read = Self {
            rule,
            locale: locale.map(str::to_owned),
            text: BTreeMap::new(),
        };
        let mut room = MAX_ENVIRONMENT;
        for (name, value) in entries {
            if read.text.len() == MAX_ENTRIES {
                problems.push(format!("more than {MAX_ENTRIES} texts"));
                break;
            }
            match reader.script_entry(name, value) {
                Ok(entry) => match room.checked_sub(size(name, &entry)) {
                    Some(left) => {
                        room = left;
                        read.text.insert(name.clone(), entry);
                    }
                    None => {
                        problems.push(format!("more than {MAX_ENVIRONMENT} bytes of texts"));
                        break;
                    }
                },
                Err(problem) => problems.push(format!("{}: {problem}", shown(name))),
            }
        }
        Ok((read, problems))
    }
}

/// What the variables of an entry take of the environment.
fn size(name: &str, entry: &Entry) -> usize {
    let variable = "SPECBAR_TR_".len() + name.len() + "=".len() + 1;
    match entry {
        Entry::Text(text) => variable + text.len(),
        Entry::Counted(forms) => forms
            .iter()
            .map(|(form, text)| variable + 1 + form.name().len() + text.len())
            .sum(),
    }
}

impl Language {
    fn script_entry(&self, name: &str, value: &toml::Value) -> Result<Entry, String> {
        let letters = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        if name.is_empty() || name.len() > MAX_NAME || !name.bytes().all(letters) {
            return Err(format!(
                "a name is up to {MAX_NAME} letters, digits and \"_\""
            ));
        }
        let texts: Vec<&toml::Value> = match value.as_table() {
            Some(table) => table.values().collect(),
            None => vec![value],
        };
        let long = |v: &&toml::Value| v.as_str().is_some_and(|text| text.len() > MAX_TEXT);
        if texts.iter().any(long) {
            return Err(format!("longer than {MAX_TEXT} bytes"));
        }
        if let Some(table) = value.as_table() {
            return self.forms(table.clone(), None);
        }
        let text = value.as_str().ok_or("expected a string or plural forms")?;
        let flaw = flaw(text, &placeholders(text), false);
        flaw.map_or_else(|| Ok(Entry::Text(text.to_owned())), Err)
    }
}

/// The file of a language; `None` for one without.
fn file(code: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, text)| *text)
}

/// The language of a locale such as `pt_BR.UTF-8`.
fn language_of(locale: &str) -> &str {
    locale.split(['_', '.', '@']).next().unwrap_or_default()
}

/// Whether `locale` asks for no language at all.
fn untranslated(locale: &str) -> bool {
    matches!(language_of(locale), "" | "C" | "POSIX")
}

/// What `language` of the configuration may be: nothing, `C`, or a code such as `de`, `pt_BR`.
pub fn valid(value: &str) -> bool {
    let (language, rest) = value.split_at(value.find(['_', '.', '@']).unwrap_or(value.len()));
    let code =
        (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase());
    let territory = match rest.strip_prefix('_') {
        Some(rest) => {
            let end = rest.find(['.', '@']).unwrap_or(rest.len());
            end == 2 && rest.bytes().take(2).all(|b| b.is_ascii_uppercase())
        }
        None => true,
    };
    value.is_empty() || matches!(language, "C" | "POSIX") || code && territory
}

/// The words of the bar's language, and the locales that go with it.
#[derive(Debug)]
pub struct Words {
    code: &'static str,
    english: Language,
    /// `None` in English.
    own: Option<Language>,
    /// Of the keys of `.desktop` files.
    desktop: String,
    /// The languages that are asked for, the most wanted first.
    candidates: Vec<String>,
    names: Names,
    /// Whether a clock without `locale` keeps its English names.
    english_clock: bool,
}

impl Words {
    /// The language of `configured`, or else of the session as `variable` tells it.
    pub fn choose(configured: &str, variable: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| variable(name).filter(|value| !value.is_empty());
        let messages = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| set(name))
            .unwrap_or_default();
        let known = |locale: &str| {
            let code = language_of(locale);
            FILES.iter().find(|(c, _)| *c == code).map(|(c, _)| *c)
        };
        let from_config = !configured.is_empty();
        // As gettext: `LANGUAGE` comes first, but not in the `C` locale.
        let list = if from_config || untranslated(&messages) {
            String::new()
        } else {
            set("LANGUAGE").unwrap_or_default()
        };
        let wanted: Vec<&str> = if from_config {
            vec![configured]
        } else if untranslated(&messages) {
            Vec::new()
        } else {
            let list = list.split(':').take(MAX_CANDIDATES);
            list.chain([messages.as_str()]).collect()
        };
        let mut candidates: Vec<String> = Vec::new();
        for code in wanted.iter().map(|locale| language_of(locale)) {
            // Also no `C` and nothing that could be more than the name of a file.
            let letters = code.bytes().all(|b| b.is_ascii_lowercase());
            if (2..=3).contains(&code.len()) && letters && !candidates.iter().any(|c| c == code) {
                candidates.push(code.to_owned());
            }
        }
        let code = candidates.iter().find_map(|c| known(c));
        let desktop = if from_config {
            // The session's territory, if it is one of the same language.
            let session = language_of(&messages) == configured;
            let desktop = if session { &messages } else { configured };
            desktop.to_owned()
        } else {
            match list.split(':').find(|l| known(l).is_some()) {
                Some(entry) if known(entry) != known(&messages) => entry.to_owned(),
                _ => messages.clone(),
            }
        };
        let code = code.unwrap_or(ENGLISH);
        let english = Language::read(file(ENGLISH).unwrap_or_default(), None).0;
        let own = (code != ENGLISH)
            .then(|| Language::read(file(code).unwrap_or_default(), Some(&english)).0);
        let of_session = || Names::from_env(&variable);
        let names = if from_config {
            let time = ["LC_ALL", "LC_TIME", "LANG"]
                .iter()
                .find_map(|name| set(name))
                .unwrap_or_default();
            let locale = if language_of(&time) == code {
                &time
            } else if language_of(configured) == code && configured.contains('_') {
                configured
            } else {
                &own.as_ref().unwrap_or(&english).locale
            };
            Names::find(locale).unwrap_or_else(Names::english)
        } else {
            of_session()
        };
        Self {
            code,
            english,
            own,
            desktop,
            candidates,
            names,
            english_clock: !from_config && code == ENGLISH,
        }
    }

    /// The words as they are without a translation, for a session in `C`.
    pub fn english() -> Self {
        Self::choose("", |_| None)
    }

    /// The codes that are asked for, the most wanted first.
    pub fn candidates(&self) -> &[String] {
        &self.candidates
    }

    pub fn code(&self) -> &str {
        self.code
    }

    /// The locale that `.desktop` files are read for.
    pub fn desktop_locale(&self) -> &str {
        &self.desktop
    }

    /// Month and day names of a clock that has no `locale`; `None` for English.
    pub fn clock_names(&self) -> Option<&Names> {
        (!self.english_clock).then_some(&self.names)
    }

    /// Those of a calendar that has none.
    pub fn calendar_names(&self) -> &Names {
        &self.names
    }

    fn entry(&self, name: &str) -> Option<(&Entry, Rule)> {
        let own = self.own.as_ref();
        own.and_then(|l| Some((l.text.get(name)?, l.rule)))
            .or_else(|| Some((self.english.text.get(name)?, self.english.rule)))
    }

    /// The text of `key`.
    pub fn text(&self, key: Key) -> &str {
        match self.entry(key.name()) {
            Some((Entry::Text(text), _)) => text,
            _ => key.name(),
        }
    }

    /// The text of `key` with each `{name}` replaced.
    pub fn fill(&self, key: Key, values: &[(&str, &str)]) -> String {
        fill(self.text(key), values)
    }

    /// The text of `key` for `count` of something, in the form that its language has for that
    /// number.
    pub fn counted(&self, key: Key, count: u64) -> String {
        let text = match self.entry(key.name()) {
            Some((Entry::Counted(forms), rule)) => {
                let form = rule.form(count);
                forms.iter().find(|(f, _)| *f == form).map(|(_, text)| text)
            }
            Some((Entry::Text(text), _)) => Some(text),
            None => None,
        };
        let text = text.map_or(key.name(), String::as_str);
        fill(text, &[("count", &count.to_string())])
    }

    /// What every script is told: the language, and in a translation how it counts and names
    /// days. See `specs/033-script-translations/contracts/script-environment.md`.
    pub fn script_environment(&self) -> Vec<(String, String)> {
        match &self.own {
            None => vec![language_variable(self.code)],
            Some(own) => environment(self.code, own.rule, &own.locale, &BTreeMap::new()),
        }
    }

    /// The same for a script with translations, which `find` reads by their code, and their
    /// words. Its language is the most wanted one that specbar or the script has.
    pub fn for_script(
        &self,
        mut find: impl FnMut(&str) -> Option<ScriptFile>,
    ) -> Vec<(String, String)> {
        for code in self.candidates.iter().take_while(|c| *c != ENGLISH) {
            let found = find(code);
            let own = self.own.as_ref().filter(|_| code == self.code);
            let Some(found) = found else {
                if own.is_some() {
                    return self.script_environment();
                }
                continue;
            };
            let rule = found.rule.or(own.map(|l| l.rule)).unwrap_or_default();
            let locale = found.locale.as_deref().or(own.map(|l| l.locale.as_str()));
            return environment(code, rule, locale.unwrap_or_default(), &found.text);
        }
        vec![language_variable(ENGLISH)]
    }
}

fn language_variable(code: &str) -> (String, String) {
    ("SPECBAR_LANG".to_owned(), code.to_owned())
}

fn environment(
    code: &str,
    rule: Rule,
    locale: &str,
    words: &BTreeMap<String, Entry>,
) -> Vec<(String, String)> {
    let mut environment = vec![language_variable(code)];
    let mut add = |name: &str, value: String| {
        environment.push((format!("SPECBAR_{name}"), value));
    };
    add("PLURAL", (0..200).map(|n| rule.form(n).letter()).collect());
    if let Some(names) = Names::find(locale) {
        add("DAYS", names.day_abbr.join(" "));
    }
    for (name, entry) in words {
        match entry {
            Entry::Text(text) => add(&format!("TR_{name}"), text.clone()),
            Entry::Counted(forms) => {
                for (form, text) in forms {
                    add(&format!("TR_{name}_{}", form.name()), text.clone());
                }
            }
        }
    }
    environment
}

/// `text` with each `{name}` of `values` replaced, in one pass: what is put in stays as it is.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let value = rest.find('}').and_then(|end| {
            let found = values.iter().find(|(name, _)| *name == &rest[1..end]);
            found.map(|(_, value)| (*value, end + 1))
        });
        let (put, taken) = value.unwrap_or(("{", 1));
        out.push_str(put);
        rest = &rest[taken..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(pairs: &'static [(&str, &str)]) -> Words {
        configured("", pairs)
    }

    fn configured(language: &str, pairs: &'static [(&str, &str)]) -> Words {
        Words::choose(language, |name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn the_language_of_the_session() {
        for (pairs, code, desktop) in [
            (&[][..], "en", ""),
            (&[("LANG", "de_DE.UTF-8")], "de", "de_DE.UTF-8"),
            (&[("LANG", "de_AT")], "de", "de_AT"),
            (&[("LANG", "pt_BR.UTF-8")], "pt", "pt_BR.UTF-8"),
            (
                &[("LANG", "de_DE"), ("LC_MESSAGES", "fr_FR")],
                "fr",
                "fr_FR",
            ),
            (
                &[("LC_MESSAGES", "fr_FR"), ("LC_ALL", "pl_PL")],
                "pl",
                "pl_PL",
            ),
            (&[("LC_ALL", ""), ("LANG", "nl_NL")], "nl", "nl_NL"),
            (&[("LANG", "de_DE"), ("LC_ALL", "C")], "en", "C"),
            (&[("LANG", "C.UTF-8"), ("LANGUAGE", "de")], "en", "C.UTF-8"),
            (&[("LANG", "POSIX")], "en", "POSIX"),
            (&[("LANGUAGE", "de")], "en", ""),
            // Without a translation the applications keep their names in it.
            (&[("LANG", "cs_CZ.UTF-8")], "en", "cs_CZ.UTF-8"),
            (
                &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "it:de")],
                "it",
                "it",
            ),
            (
                &[("LANG", "de_DE"), ("LANGUAGE", "en_GB:de")],
                "en",
                "en_GB",
            ),
            (
                &[("LANG", "de_DE"), ("LANGUAGE", "cs:fr_CA")],
                "fr",
                "fr_CA",
            ),
            (&[("LANG", "de_DE"), ("LANGUAGE", "cs")], "de", "de_DE"),
            (
                &[("LANG", "de_AT"), ("LANGUAGE", "de_DE:de")],
                "de",
                "de_AT",
            ),
        ] {
            let words = session(pairs);
            assert_eq!(
                (words.code(), words.desktop_locale()),
                (code, desktop),
                "{pairs:?}"
            );
        }
    }

    #[test]
    fn the_configured_language_wins() {
        for (language, pairs, code, desktop) in [
            ("fr", &[("LANG", "de_DE")][..], "fr", "fr"),
            ("de", &[("LANG", "de_AT.UTF-8")], "de", "de_AT.UTF-8"),
            ("pt_BR", &[("LANG", "pt_PT")], "pt", "pt_BR"),
            ("en", &[("LANG", "de_DE")], "en", "en"),
            ("C", &[("LANG", "de_DE")], "en", "C"),
            ("cs", &[("LANG", "de_DE")], "en", "cs"),
            ("de", &[("LC_ALL", "C")], "de", "de"),
        ] {
            let words = configured(language, pairs);
            assert_eq!(
                (words.code(), words.desktop_locale()),
                (code, desktop),
                "{language} {pairs:?}"
            );
        }
    }

    #[test]
    fn names_of_months_and_days() {
        let names = |locale: &str| Names::find(locale).unwrap();
        // In English as before: the clock English, the calendar by the time's locale.
        let words = session(&[("LANG", "en_US"), ("LC_TIME", "de_DE")]);
        assert_eq!(words.clock_names(), None);
        assert_eq!(words.calendar_names(), &names("de_DE"));
        // In another language the time's locale says both.
        let words = session(&[("LANG", "de_DE"), ("LC_TIME", "en_GB")]);
        assert_eq!(words.clock_names(), Some(&names("en_GB")));
        // A configured language brings its own, with the session's territory if it fits.
        let words = configured("fr", &[("LANG", "de_DE")]);
        assert_eq!(words.clock_names(), Some(&names("fr_FR")));
        let words = configured("de", &[("LANG", "en_US"), ("LC_TIME", "de_AT")]);
        assert_eq!(words.clock_names(), Some(&names("de_AT")));
        let words = configured("pt_BR", &[("LANG", "de_DE")]);
        assert_eq!(words.clock_names(), Some(&names("pt_BR")));
        let words = configured("en", &[("LANG", "de_DE")]);
        assert_eq!(words.calendar_names(), &names("en_US"));
    }

    #[test]
    fn placeholders_are_named_and_filled_once() {
        assert_eq!(placeholders("{b} {a} {} {A} {"), ["a", "b"]);
        assert_eq!(
            fill("{b}, then {a}", &[("a", "1"), ("b", "{a}")]),
            "{a}, then 1"
        );
        assert_eq!(fill("{x} {a {a}", &[("a", "1")]), "{x} {a 1");
    }

    #[test]
    fn words_of_a_language_and_english_behind_them() {
        let german = session(&[("LANG", "de_DE")]);
        assert_eq!(german.text(Key::ShutDown), "Herunterfahren");
        assert_eq!(
            german.fill(Key::BatteryPercent, &[("percent", "5")]),
            "Akku 5\u{a0}%"
        );
        assert_eq!(Words::english().text(Key::ShutDown), "Shut down");
    }

    #[test]
    fn a_broken_entry_is_reported_and_left_out() {
        let english = Language::read(
            "[language]\nplural = 'one_other'\nlocale = 'en_US'\n[text]\n\
             a = { where = 'x', text = '{n} of {m}' }\n\
             b = { where = 'x', text = 'B' }\n\
             c = { where = 'x', one = '{count} c', other = '{count} cs' }",
            None,
        );
        assert_eq!(english.1, [] as [String; 0]);
        let english = english.0;
        let read = |body: &str| {
            let file = format!("[language]\nplural = 'polish'\nlocale = 'pl_PL'\n[text]\n{body}");
            Language::read(&file, Some(&english))
        };
        let good = "a = '{m}, {n}'\nb = 'Be'\n\
                    c = { one = 'c', few = '{count} c', many = '{count} c' }";
        assert_eq!(read(good).1, [] as [String; 0]);
        for (bad, said) in [
            ("a = '{n}'", "a: has the placeholders"),
            ("a = '{n} {m} {o}'", "a: has the placeholders"),
            ("a = 5", "a: expected a string"),
            ("b = ' '", "b: is empty"),
            ("b = \"x\\ny\"", "b: has a control character"),
            ("b = { one = 'x' }", "b: expected a string"),
            ("d = 'x'", "d: unknown key"),
            (
                "c = { one = 'c', few = '{count}' }",
                "c: form `many` is missing",
            ),
            (
                "c = { one = 'c', few = 'c', many = '{count}' }",
                "c: form `few` has the placeholders",
            ),
            (
                "c = { one = 'c', few = '{count}', many = '{count}', other = 'x' }",
                "c: form `other` is not one of this language",
            ),
            ("c = 'c'", "c: expected a table"),
        ] {
            let (language, problems) = read(bad);
            assert!(
                problems.iter().any(|p| p.starts_with(said)),
                "{bad}: {problems:?}"
            );
            assert!(language.text.is_empty(), "{bad}");
        }
        assert!(read("b = 'x'").1.contains(&"a: missing".to_owned()));
        assert!(!Language::read("[text", Some(&english)).1.is_empty());
    }

    #[test]
    fn plural_forms_of_whole_numbers() {
        use Form::{Few, Many, One, Other};
        let forms = |rule: Rule, ns: &[u64]| ns.iter().map(|n| rule.form(*n)).collect::<Vec<_>>();
        assert_eq!(forms(Rule::OneOther, &[0, 1, 2]), [Other, One, Other]);
        assert_eq!(forms(Rule::French, &[0, 1, 2]), [One, One, Other]);
        assert_eq!(
            forms(Rule::Polish, &[0, 1, 2, 4, 5, 12, 14, 21, 22, 112, 122]),
            [Many, One, Few, Few, Many, Many, Many, Many, Few, Many, Few]
        );
        assert_eq!(forms(Rule::EastSlavic, &[1, 11, 21]), [One, Many, One]);
        assert_eq!(forms(Rule::Czech, &[1, 3, 5]), [One, Few, Other]);
        assert_eq!(forms(Rule::None, &[1]), [Other]);
        // The table for scripts holds from 200 on by the last two digits.
        for rule in [Rule::OneOther, Rule::French, Rule::Polish, Rule::EastSlavic] {
            for n in 200..2000 {
                assert_eq!(rule.form(n), rule.form(100 + n % 100), "{rule:?} {n}");
            }
        }
    }

    #[test]
    fn what_the_configuration_may_say() {
        for good in [
            "",
            "de",
            "pt_BR",
            "pt_BR.UTF-8",
            "ca@valencia",
            "C",
            "C.UTF-8",
            "POSIX",
            "ast",
        ] {
            assert!(valid(good), "{good}");
        }
        for bad in [
            "German", "de-DE", "DE", "de_de", "de_DEU", "d", "auto", " de",
        ] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn scripts_are_told_words_only_of_a_translation() {
        let of = |words: &Words| words.script_environment();
        assert_eq!(
            of(&Words::english()),
            [("SPECBAR_LANG".to_owned(), "en".to_owned())]
        );
        let polish = of(&configured("pl", &[]));
        let get = |name: &str| {
            polish
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(get("SPECBAR_LANG"), Some("pl"));
        let table = get("SPECBAR_PLURAL").unwrap();
        assert_eq!((table.len(), &table[..6]), (200, "mofffm"));
        assert_eq!(get("SPECBAR_DAYS").unwrap().split(' ').count(), 7);
        assert!(polish.iter().all(|(n, _)| n.starts_with("SPECBAR_")));
    }

    const CZECH: &str = "[language]\nplural = 'czech'\nlocale = 'cs_CZ'\n[text]\n\
        last = 'Naposledy'\ndays = { one = 'den', few = '{count} dny', other = '{count} dní' }";

    fn script(files: &[(&str, &str)], words: &Words) -> Vec<(String, String)> {
        words.for_script(|code| {
            let file = files.iter().find(|(c, _)| *c == code)?;
            Some(ScriptFile::read(file.1).unwrap().0)
        })
    }

    fn value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
        let name = format!("SPECBAR_{name}");
        environment
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_script_may_have_a_language_that_the_bar_lacks() {
        let words = session(&[("LANG", "cs_CZ.UTF-8")]);
        assert_eq!(words.code(), "en");
        let told = script(&[("cs", CZECH)], &words);
        assert_eq!(value(&told, "LANG"), Some("cs"));
        assert_eq!(value(&told, "TR_last"), Some("Naposledy"));
        assert_eq!(value(&told, "TR_days_few"), Some("{count} dny"));
        assert_eq!(&value(&told, "PLURAL").unwrap()[..6], "xofffx");
        assert_eq!(value(&told, "DAYS").unwrap().split(' ').count(), 7);
        assert_eq!(told.len(), 7);
        // Without its file the script is told what every script is.
        assert_eq!(script(&[], &words), words.script_environment());
    }

    #[test]
    fn the_scripts_language_is_the_most_wanted_that_either_has() {
        let german = "[language]\nplural = 'one_other'\nlocale = 'de_DE'\n[text]\nlast = 'Zuletzt'";
        let both: &[(&str, &str)] = &[("cs", CZECH), ("de", german)];
        let lang = |words: &Words, files: &[(&str, &str)]| {
            value(&script(files, words), "LANG").unwrap().to_owned()
        };
        // `LANGUAGE` in its order, then the session's, as for the bar.
        let words = session(&[("LANG", "de_DE"), ("LANGUAGE", "cs:fr")]);
        assert_eq!(words.code(), "fr");
        assert_eq!(lang(&words, both), "cs");
        assert_eq!(lang(&words, &[("de", german)]), "fr");
        let words = session(&[("LANG", "de_DE"), ("LANGUAGE", "en_GB:cs")]);
        assert_eq!(lang(&words, both), "en");
        assert_eq!(lang(&configured("cs", &[("LANG", "de_DE")]), both), "cs");
        assert_eq!(lang(&configured("en", &[("LANG", "de_DE")]), both), "en");
        assert_eq!(lang(&configured("C", &[("LANG", "de_DE")]), both), "en");
        assert_eq!(
            lang(&session(&[("LC_ALL", "C"), ("LANGUAGE", "de")]), both),
            "en"
        );
        assert_eq!(lang(&session(&[("LANG", "sv_SE")]), both), "en");
        // Nothing that is not a language reaches the reader of files.
        let words = session(&[("LANG", "de_DE"), ("LANGUAGE", "../x:/etc:A:abcd:de:de_AT")]);
        assert_eq!(words.candidates(), ["de"]);
    }

    #[test]
    fn a_script_of_the_bars_language_is_told_its_own_words() {
        let words = session(&[("LANG", "de_DE")]);
        let plain = words.script_environment();
        assert_eq!(plain.len(), 3);
        // Without a file, or with one for another language, nothing differs.
        assert_eq!(script(&[], &words), plain);
        assert_eq!(script(&[("cs", CZECH)], &words), plain);
        let own = "[language]\nplural = 'one_other'\nlocale = 'de_CH'\n[text]\nmine = 'Meins'";
        let told = script(&[("de", own)], &words);
        assert_eq!(value(&told, "TR_mine"), Some("Meins"));
        assert_eq!(value(&told, "LANG"), Some("de"));
        assert_eq!(told.len(), plain.len() + 1);
    }

    #[test]
    fn a_scripts_file_is_checked_and_bounded() {
        assert!(
            ScriptFile::read("[text")
                .unwrap_err()
                .starts_with("not TOML: line 1")
        );
        assert!(ScriptFile::read("a = 1").unwrap_err().contains("[text]"));
        let read = |body: &str| {
            let head = "[language]\nplural = 'one_other'\nlocale = 'de_DE'\n[text]\n";
            ScriptFile::read(&format!("{head}{body}")).unwrap()
        };
        let long = "x".repeat(MAX_TEXT + 1);
        for (body, why) in [
            ("'a b' = 'x'", "a name is"),
            ("'a=b' = 'x'", "a name is"),
            ("'' = 'x'", "a name is"),
            ("\"a\\u0000\" = 'x'", "a name is"),
            ("a = \"x\\u0000\"", "control character"),
            ("a = \"x\\ny\"", "control character"),
            ("a = ''", "is empty"),
            ("a = 3", "expected a string"),
            ("a = ['x']", "expected a string"),
            ("a = { one = 'x' }", "form `other` is missing"),
            ("a = { one = 'x', other = 'y', few = 'z' }", "form `few`"),
            ("a = { one = 'x', other = 3 }", "is no string"),
        ] {
            let (file, problems) = read(body);
            assert!(file.text.is_empty(), "{body}");
            assert!(problems[0].contains(why), "{body}: {problems:?}");
            assert!(!problems[0].contains(char::is_control), "{body}");
        }
        let (file, problems) = read(&format!("a = '{long}'\nb = 'y'"));
        assert_eq!(file.text.len(), 1);
        assert!(problems[0].contains("longer than"), "{problems:?}");
        // No more texts than the bound, and no more bytes.
        let many: String = (0..MAX_ENTRIES + 9)
            .map(|n| format!("k{n} = 'x'\n"))
            .collect();
        let (file, problems) = read(&many);
        assert_eq!(file.text.len(), MAX_ENTRIES);
        assert_eq!(problems, ["more than 256 texts"]);
        let big: String = (0..100)
            .map(|n| format!("k{n} = '{}'\n", "x".repeat(MAX_TEXT)))
            .collect();
        let (file, problems) = read(&big);
        let bytes: usize = file.text.iter().map(|(n, e)| size(n, e)).sum();
        assert!(bytes <= MAX_ENVIRONMENT && file.text.len() > 20, "{bytes}");
        assert_eq!(problems, ["more than 32768 bytes of texts"]);
        // Without a header its texts are still used.
        let (file, problems) = ScriptFile::read("[text]\na = 'x'").unwrap();
        assert_eq!((file.text.len(), problems.len()), (1, 2));
    }
}
