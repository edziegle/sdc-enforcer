//! Reads the per-repo `.sdc-enforcer.toml`.

use std::fs;
use std::io;

use serde::Deserialize;

use sdc_enforcer::Limits;

const CONFIG_FILE: &str = ".sdc-enforcer.toml";

/// The repo's settings, with defaults for anything it leaves out.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
pub struct Config {
    max_words: usize,
    max_lines: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_words: 50,
            max_lines: 3,
        }
    }
}

impl Config {
    /// Loads the config file from the current directory, or the defaults if there is none.
    pub fn load() -> Result<Config, String> {
        match fs::read_to_string(CONFIG_FILE) {
            Ok(text) => toml::from_str(&text).map_err(|error| format!("{CONFIG_FILE}: {error}")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
            Err(error) => Err(format!("{CONFIG_FILE}: {error}")),
        }
    }

    /// The docstring caps this config sets.
    pub fn limits(&self) -> Limits {
        Limits {
            max_words: self.max_words,
            max_lines: self.max_lines,
        }
    }
}
