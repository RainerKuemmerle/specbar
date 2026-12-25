//! What the scripts with translations are told: read at the start, with each configuration, and
//! when a file changes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::task::{Context, Poll};

use zruntime::{Runtime, Shared};

use super::App;
use crate::config::Config;
use crate::i18n::Words;
use crate::script::translations::Folder;
use crate::watch::Files;

type Environment = Rc<Vec<(String, String)>>;

#[derive(Default)]
pub(super) struct ScriptWords {
    /// By the name of the script; none for one without translations.
    environments: BTreeMap<String, Environment>,
    /// `None` as long as there is nothing to watch.
    files: Option<Files>,
    /// What has been reported and is still so.
    said: BTreeSet<String>,
}

impl ScriptWords {
    /// Relative directories of the configuration start at `base`.
    ///
    /// Must be called inside `zruntime::block_on`.
    pub(super) fn load(
        runtime: &Runtime<Shared>,
        config: &Config,
        words: &Words,
        base: &Path,
    ) -> Self {
        let mut new = Self::default();
        new.read(runtime, config, words, base);
        new
    }

    fn read(&mut self, runtime: &Runtime<Shared>, config: &Config, words: &Words, base: &Path) {
        let home = std::env::var_os("HOME");
        let folders: Vec<_> = config
            .scripts
            .iter()
            .map(|(name, script)| {
                let translations = script.translations.as_deref();
                let exec = &script.spec.exec;
                (name, Folder::of(translations, exec, home.as_deref(), base))
            })
            .collect();
        // Watched before they are read, so that no change falls between.
        let paths: Vec<_> = folders
            .iter()
            .flat_map(|(_, folder)| folder.watched(words))
            .collect();
        match &mut self.files {
            Some(files) => files.set(paths),
            None if !paths.is_empty() => {
                self.files = Some(Files::named(runtime, paths, "the scripts' translations"));
            }
            None => {}
        }
        let mut wrong = BTreeSet::new();
        self.environments.clear();
        for (name, folder) in folders {
            let Some((environment, problems)) = folder.read(words) else {
                continue;
            };
            self.environments.insert(name.clone(), Rc::new(environment));
            // Once, however many scripts share the folder.
            for problem in problems {
                if !self.said.contains(&problem) && !wrong.contains(&problem) {
                    eprintln!("specbar: translations: {problem}");
                }
                wrong.insert(problem);
            }
        }
        self.said = wrong;
    }

    pub(super) fn environment(&self, name: &str) -> Option<&Environment> {
        self.environments.get(name)
    }

    /// Ready when a file may say something else.
    pub(super) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        match &mut self.files {
            Some(files) => files.poll(cx),
            None => Poll::Pending,
        }
    }
}

impl App {
    pub(super) fn load_script_words(&mut self) {
        let base = self.source.directory();
        self.script_words
            .read(&self.runtime, &self.config, &self.words, &base);
    }
}
