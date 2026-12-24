//! Adds the hub's hooks to Claude Code's settings.json, and removes them, keeping the rest.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::state::SESSION_TTL_SECS;
use crate::statusline;

const EVENTS: [&str; 12] = [
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "SubagentStop",
    "MessageDisplay",
    "Stop",
    "StopFailure",
    "Interrupt",
    "SessionEnd",
];
const EVENT_TIMEOUT_SECS: u64 = 5;

// Not Claude Code's native `http` hook: that one prints an error on every tool
// call while the hub is off.
fn hook_command(port: u16) -> String {
    // $PPID is Claude Code: the hub checks it before typing into the pane.
    let terminal = r#"-H "X-Tmux: $TMUX" -H "X-Tmux-Pane: $TMUX_PANE" -H "X-Claude-Pid: $PPID""#;
    let url = hook_url(port);
    format!("curl -sf --connect-timeout 2 -H 'Content-Type: application/json' {terminal} --data-binary @- {url} || true")
}

fn hook_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/hook")
}

fn is_ours(hook: &Value, port: u16) -> bool {
    let url = hook_url(port);
    hook["command"].as_str().is_some_and(|command| command.split_whitespace().any(|word| word == url))
}

fn hook_groups<'a>(hooks: &'a mut Map<String, Value>, event: &str) -> Result<&'a mut Vec<Value>, &'static str> {
    hooks.entry(event).or_insert_with(|| json!([])).as_array_mut().ok_or("a hook event is not an array")
}

/// Adds the missing hooks and updates those of an older version.
fn add_hooks(settings: &mut Value, port: u16) -> Result<(), &'static str> {
    let command = hook_command(port);
    let hooks = settings
        .as_object_mut()
        .ok_or("settings is not a JSON object")?
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("\"hooks\" is not an object")?;
    for event in EVENTS {
        let groups = hook_groups(hooks, event)?;
        let installed = groups
            .iter_mut()
            .filter_map(|group| group.get_mut("hooks")?.as_array_mut())
            .flatten()
            .find(|hook| is_ours(hook, port));
        if let Some(hook) = installed {
            hook["command"] = json!(command);
            continue;
        }
        let timeout = if event == "PermissionRequest" { SESSION_TTL_SECS } else { EVENT_TIMEOUT_SECS };
        let mut hook = json!({ "type": "command", "command": command, "timeout": timeout });
        if event == "MessageDisplay" {
            // Otherwise Claude Code waits for it before showing each line.
            hook["async"] = json!(true);
        }
        groups.push(json!({ "hooks": [hook] }));
    }
    Ok(())
}

/// Removes only the hub's hooks, and the groups and events they leave empty.
fn remove_hooks(settings: &mut Value, port: u16) -> Result<(), &'static str> {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else { return Ok(()) };
    for event in EVENTS {
        if !hooks.contains_key(event) {
            continue;
        }
        let groups = hook_groups(hooks, event)?;
        let groups_before = groups.len();
        groups.retain_mut(|group| {
            let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
            let hooks_before = hooks.len();
            hooks.retain(|hook| !is_ours(hook, port));
            !hooks.is_empty() || hooks_before == 0
        });
        if groups.is_empty() && groups_before > 0 {
            hooks.shift_remove(event);
        }
    }
    Ok(())
}

pub fn claude_dir() -> io::Result<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?.join(".claude")),
    }
}

/// The user's settings, or those of a project that stay out of its repository.
fn settings_path(project: Option<&Path>) -> io::Result<PathBuf> {
    let path = match project {
        Some(project) => project.canonicalize()?.join(".claude/settings.local.json"),
        None => claude_dir()?.join("settings.json"),
    };
    // Follow a dotfiles symlink instead of replacing it.
    if path.exists() { path.canonicalize() } else { Ok(path) }
}

pub fn install(port: u16, project: Option<&Path>) -> io::Result<()> {
    edit_settings(project, |settings| add_hooks(settings, port))?;
    println!("restart open Claude Code sessions so they use the hooks");
    Ok(())
}

/// Whether installing would change nothing.
pub fn is_current(port: u16) -> io::Result<bool> {
    let path = settings_path(None)?;
    if !path.exists() {
        return Ok(false);
    }
    let current: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    let mut settings = current.clone();
    add_hooks(&mut settings, port).map_err(io::Error::other)?;
    Ok(settings == current)
}

pub fn uninstall(port: u16, project: Option<&Path>) -> io::Result<()> {
    edit_settings(project, |settings| {
        statusline::unwrap(settings)?;
        remove_hooks(settings, port)
    })
}

pub fn follow_limits(port: u16, is_on: bool) -> io::Result<()> {
    let program = std::env::current_exe()?;
    edit_settings(None, |settings| match is_on {
        true => statusline::wrap(settings, program.to_str().ok_or("the path of tama-hub is not text")?, port),
        false => statusline::unwrap(settings),
    })
}

/// Teaches Claude Code the commands for scripts.
pub fn install_skill() -> io::Result<()> {
    let folder = claude_dir()?.join("skills/tama-hub");
    fs::create_dir_all(&folder)?;
    let path = folder.join("SKILL.md");
    fs::write(&path, include_str!("skill.md"))?;
    println!("wrote {}", path.display());
    Ok(())
}

fn edit_settings(project: Option<&Path>, edit: impl FnOnce(&mut Value) -> Result<(), &'static str>) -> io::Result<()> {
    let path = settings_path(project)?;
    let exists = path.exists();
    let current: Value = if exists { serde_json::from_str(&fs::read_to_string(&path)?)? } else { json!({}) };
    let mut settings = current.clone();
    edit(&mut settings).map_err(io::Error::other)?;
    if settings == current {
        println!("nothing to change in {}", path.display());
        return Ok(());
    }

    let staged = path.with_extension("json.tama-tmp");
    if exists {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        let backup = path.with_extension(format!("json.tama-backup-{now}"));
        fs::copy(&path, &backup)?;
        // Copied first so the staged file inherits the permissions.
        fs::copy(&path, &staged)?;
        println!("backup: {}", backup.display());
    } else if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&staged, format!("{settings:#}\n"))?;
    fs::rename(&staged, &path)?;
    println!("updated {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_hooks_once_and_removes_only_its_own() {
        let mine = json!({ "matcher": "", "hooks": [{ "type": "command", "command": "beep" }] });
        let original = json!({ "model": "opus", "hooks": { "Stop": [mine], "PreToolUse": [] } });
        let mut settings = original.clone();
        add_hooks(&mut settings, 8263).unwrap();
        assert_eq!(settings["hooks"]["Stop"][0], mine);
        assert_eq!(settings["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(settings["hooks"].as_object().unwrap().len(), EVENTS.len() + 1);

        let installed = settings.clone();
        add_hooks(&mut settings, 8263).unwrap();
        assert_eq!(settings, installed);

        remove_hooks(&mut settings, 8263).unwrap();
        assert_eq!(settings, original);
    }

    #[test]
    fn updates_hooks_of_an_older_version() {
        let old = "curl -sf --data-binary @- http://127.0.0.1:8263/hook || true";
        let mut settings = json!({ "hooks": { "Stop": [{ "hooks": [{ "command": old, "timeout": 5 }] }] } });
        add_hooks(&mut settings, 8263).unwrap();
        let stop = &settings["hooks"]["Stop"];
        assert_eq!(stop.as_array().unwrap().len(), 1);
        assert_eq!(stop[0]["hooks"][0]["command"], hook_command(8263));
    }

    #[test]
    fn refuses_settings_it_does_not_understand() {
        for mut settings in [json!([]), json!({ "hooks": [] }), json!({ "hooks": { "Stop": {} } })] {
            assert!(add_hooks(&mut settings, 8263).is_err());
        }
    }
}
