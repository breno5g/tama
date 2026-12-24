//! What can be put in a message without typing it: skills, commands and earlier prompts.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const SHOWN_PROMPTS: usize = 60;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Skill {
    /// What goes after the "/".
    name: String,
    description: String,
}

/// Those of the user, of the project at `dir` and of the plugins in use.
pub fn skills(claude: &Path, dir: &Path) -> Vec<Skill> {
    let mut found = read_skills(claude, "");
    // Claude Code also reads the ones of the folders above, up to the repository.
    let root = dir.ancestors().find(|folder| folder.join(".git").exists()).unwrap_or(dir);
    for folder in dir.ancestors().take_while(|folder| folder.starts_with(root)) {
        found.extend(read_skills(&folder.join(".claude"), ""));
    }
    for (plugin, folder) in plugins(claude) {
        found.extend(read_skills(&folder, &format!("{plugin}:")));
    }
    found.sort();
    found.dedup_by(|a, b| a.name == b.name);
    found
}

fn plugins(claude: &Path) -> Vec<(String, PathBuf)> {
    let read = |path: PathBuf| fs::read(path).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()).unwrap_or_default();
    let enabled = read(claude.join("settings.json"));
    let installed = read(claude.join("plugins/installed_plugins.json"));
    let plugins = installed["plugins"].as_object().into_iter().flatten().filter(|(id, _)| enabled["enabledPlugins"][id.as_str()] == true);
    plugins.filter_map(|(id, places)| Some((id.split('@').next()?.into(), places[0]["installPath"].as_str()?.into()))).collect()
}

fn read_skills(folder: &Path, prefix: &str) -> Vec<Skill> {
    let entries = |name: &str| fs::read_dir(folder.join(name)).into_iter().flatten().flatten().map(|entry| entry.path());
    let skills = entries("skills").map(|path| path.join("SKILL.md"));
    let commands = entries("commands").filter(|path| path.extension().is_some_and(|kind| kind == "md"));
    let read = |path: PathBuf| {
        let text = fs::read_to_string(&path).ok()?;
        let named = if path.ends_with("SKILL.md") { path.parent()?.file_name() } else { path.file_stem() };
        let is_hidden = field(&text, "user-invocable").is_some_and(|value| value == "false");
        (!is_hidden).then(|| Skill { name: format!("{prefix}{}", named.unwrap_or_default().to_string_lossy()), description: field(&text, "description").unwrap_or_default() })
    };
    skills.chain(commands).filter_map(read).collect()
}

/// A field of the header between "---", also when its text starts on the next line.
fn field(text: &str, name: &str) -> Option<String> {
    let header = text.strip_prefix("---")?.split_once("\n---")?.0;
    let mut lines = header.lines().skip_while(|line| !line.starts_with(&format!("{name}:")));
    let value = lines.next()?.split_once(':')?.1.trim();
    let is_block = matches!(value.trim_end_matches(['-', '+']), "" | ">" | "|");
    let value = if is_block { lines.take_while(|line| line.starts_with(' ')).map(str::trim).collect::<Vec<_>>().join(" ") } else { value.into() };
    Some(value.trim_matches(['"', '\'']).into())
}

#[derive(Deserialize)]
struct Typed {
    display: String,
    project: Option<PathBuf>,
}

/// The latest prompts typed in the project at `dir` that contain `text`, each one once.
pub fn prompts(claude: &Path, dir: &Path, text: &str) -> io::Result<Vec<String>> {
    let text = text.to_lowercase();
    let mut seen = HashSet::new();
    let history = String::from_utf8_lossy(&fs::read(claude.join("history.jsonl"))?).into_owned();
    let typed = history.lines().rev().filter_map(|line| serde_json::from_str::<Typed>(line).ok());
    let here = typed.filter(|typed| typed.project.as_deref() == Some(dir)).map(|typed| typed.display.trim().to_string());
    Ok(here.filter(|prompt| !prompt.is_empty() && prompt.to_lowercase().contains(&text) && seen.insert(prompt.clone())).take(SHOWN_PROMPTS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_skills_and_prompts() {
        let dir = std::env::temp_dir().join(format!("tama-shortcuts-{}", std::process::id()));
        let (claude, project) = (dir.join("home"), dir.join("work/app"));
        let write = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(claude.join("skills/review/SKILL.md"), "---\nname: x\ndescription: >-\n  Reads\n  code\n---\nbody");
        write(claude.join("skills/secret/SKILL.md"), "---\ndescription: x\nuser-invocable: false\n---\n");
        write(claude.join("settings.json"), r#"{"enabledPlugins":{"p@m":true,"off@m":false}}"#);
        let place = |name: &str| dir.join(name).display().to_string();
        write(claude.join("plugins/installed_plugins.json"), &format!(r#"{{"plugins":{{"p@m":[{{"installPath":"{}"}}],"off@m":[{{"installPath":"{}"}}]}}}}"#, place("plugin"), place("plugin")));
        write(dir.join("plugin/commands/go.md"), "no header");
        write(dir.join("work/.claude/commands/ship.md"), "---\ndescription: \"Ship: it\"\n---\n");
        fs::create_dir_all(dir.join("work/.git")).unwrap();
        fs::create_dir_all(&project).unwrap();
        let found = skills(&claude, &project);
        let found: Vec<(&str, &str)> = found.iter().map(|skill| (skill.name.as_str(), skill.description.as_str())).collect();
        assert_eq!(found, [("p:go", ""), ("review", "Reads code"), ("ship", "Ship: it")]);

        let line = |text: &str, project: &Path| format!("{}\n", serde_json::json!({ "display": text, "project": project }));
        write(claude.join("history.jsonl"), &[line("Run tests", &project), line("other", &dir), line("again", &project), line("run tests", &project), line("Run tests", &project)].concat());
        assert_eq!(prompts(&claude, &project, "RUN").unwrap(), ["Run tests", "run tests"]);
        assert_eq!(prompts(&claude, &project, "").unwrap().len(), 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
