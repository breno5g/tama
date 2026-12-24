//! What the user can change about the hub. The file is read each time, so
//! editing it by hand works too.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli::data_dir;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    /// No notice of a finished turn while the user is at this computer.
    pub quiet_when_here: bool,
    /// Notices of agents that another agent started.
    pub nested_agents: bool,
    /// How often to look for news in the remotes of the repositories in use; 0 is never.
    pub fetch_minutes: u32,
}

impl Default for Options {
    fn default() -> Self {
        Options { quiet_when_here: true, nested_agents: false, fetch_minutes: 0 }
    }
}

fn path() -> io::Result<PathBuf> {
    Ok(data_dir()?.join("hub-options.json"))
}

impl Options {
    pub fn load() -> Self {
        path().and_then(|path| read(&path)).unwrap_or_else(|e| {
            eprintln!("options: {e}; using the usual ones");
            Options::default()
        })
    }

    /// `value` as written in JSON, or "on" and "off".
    pub fn set(name: &str, value: &str) -> io::Result<Self> {
        let path = path()?;
        let options = read(&path)?.with(name, value)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let partial = path.with_extension("json.tmp");
        fs::write(&partial, serde_json::to_vec_pretty(&options)?)?;
        fs::rename(&partial, &path)?;
        Ok(options)
    }

    fn with(&self, name: &str, value: &str) -> io::Result<Self> {
        let mut options = serde_json::to_value(self)?;
        let option = options.get_mut(name).ok_or_else(|| io::Error::other(format!("no option {name}")))?;
        *option = match value {
            "on" => true.into(),
            "off" => false.into(),
            value => serde_json::from_str(value).unwrap_or_else(|_| Value::from(value)),
        };
        serde_json::from_value(options).map_err(|_| io::Error::other(format!("{value} does not fit {name}")))
    }
}

fn read(path: &Path) -> io::Result<Options> {
    match fs::read(path) {
        Ok(saved) => serde_json::from_slice(&saved).map_err(|e| io::Error::other(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Options::default()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_one_option() {
        let options = Options::default().with("fetch_minutes", "15").unwrap().with("nested_agents", "on").unwrap();
        assert_eq!(options, Options { fetch_minutes: 15, nested_agents: true, ..Options::default() });
        for (name, value) in [("other", "on"), ("fetch_minutes", "on"), ("fetch_minutes", "-1"), ("quiet_when_here", "3")] {
            assert!(options.with(name, value).is_err(), "{name} {value}");
        }
        assert_eq!(serde_json::from_str::<Options>("{}").unwrap(), Options::default());
    }
}
