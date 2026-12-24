//! What changed in a repository, as the user reviews it on the phone.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

const DIFF_CHARS: usize = 200_000;
const COMMITS: &str = "--max-count=50";
// The repository's own configuration must not run programs, and a rename shows
// as a deletion and a new file.
const PLAIN_DIFF: [&str; 4] = ["--no-ext-diff", "--no-textconv", "--no-color", "--no-renames"];

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Staged,
    Unstaged,
    Untracked,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    path: String,
    area: Area,
    /// As git names it: "M", "A", "D", "U" (conflict)…
    status: String,
    /// Unknown for binary and untracked files.
    added: Option<u32>,
    removed: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Changes {
    root: PathBuf,
    branch: String,
    /// Commits to push and to pull, when the branch follows another.
    ahead: Option<u32>,
    behind: Option<u32>,
    files: Vec<Change>,
}

#[derive(Debug, Serialize)]
pub struct Diff {
    text: String,
    is_clipped: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Commit {
    hash: String,
    subject: String,
    author: String,
    at: u64,
}

pub struct Repository {
    root: PathBuf,
}

impl Repository {
    pub async fn containing(dir: &Path) -> io::Result<Self> {
        let root = text(git(dir, &["rev-parse", "--show-toplevel"]).await?)?;
        Ok(Repository { root: root.trim_end_matches('\n').into() })
    }

    pub async fn changes(&self) -> io::Result<Changes> {
        let diff = |extra: &'static [&'static str]| async move {
            let args = [&["diff", "--raw", "--numstat", "-z"], &PLAIN_DIFF[..], extra].concat();
            text(git(&self.root, &args).await?)
        };
        let status = ["status", "--porcelain=v2", "--branch", "--untracked-files=no"];
        let others = ["ls-files", "--others", "--exclude-standard", "-z"];
        let (staged, unstaged) = tokio::try_join!(diff(&["--cached"]), diff(&[]))?;
        let (branch, untracked) = tokio::try_join!(git(&self.root, &status), git(&self.root, &others))?;
        let (branch, untracked) = (text(branch)?, text(untracked)?);

        let header = |name: &str| branch.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
        let (ahead, behind) = header("# branch.ab").and_then(|counts| counts.split_once(' ')).unzip();
        let mut files = parse_changes(&staged, Area::Staged);
        files.extend(parse_changes(&unstaged, Area::Unstaged));
        files.extend(untracked.split_terminator('\0').map(|path| Change {
            path: path.into(),
            area: Area::Untracked,
            status: "?".into(),
            added: None,
            removed: None,
        }));
        Ok(Changes {
            root: self.root.clone(),
            branch: header("# branch.head").unwrap_or_default().into(),
            ahead: ahead.and_then(|count| count.trim_start_matches('+').parse().ok()),
            behind: behind.and_then(|count| count.trim_start_matches('-').parse().ok()),
            files,
        })
    }

    pub async fn diff(&self, path: &str, area: Area) -> io::Result<Diff> {
        let kind: &[&str] = match area {
            Area::Staged => &["--cached", "--"],
            Area::Unstaged => &["--"],
            Area::Untracked => &["--no-index", "--", "/dev/null"],
        };
        let args = [&["diff"], &PLAIN_DIFF[..], kind, &[path]].concat();
        let output = git(&self.root, &args).await?;
        // With --no-index, 1 only says that the files differ.
        if area == Area::Untracked && output.status.code() == Some(1) {
            return Ok(clip(String::from_utf8_lossy(&output.stdout).into_owned()));
        }
        Ok(clip(text(output)?))
    }

    pub async fn stage(&self, path: &str, is_staged: bool) -> io::Result<()> {
        let args: &[&str] = if is_staged { &["add", "--", path] } else { &["reset", "--quiet", "--", path] };
        text(git(&self.root, args).await?).map(drop)
    }

    /// The only file whose path ends like this, tracked or new.
    pub async fn file_ending_in(&self, ending: &str) -> io::Result<Option<PathBuf>> {
        let files = text(git(&self.root, &["ls-files", "--cached", "--others", "--exclude-standard", "--deduplicate", "-z"]).await?)?;
        let mut matching = files.split_terminator('\0').filter(|path| Path::new(path).ends_with(ending));
        let found = matching.next().filter(|_| matching.next().is_none());
        Ok(found.map(|path| self.root.join(path)).filter(|path| path.is_file()))
    }

    pub async fn commits(&self) -> io::Result<Vec<Commit>> {
        let output = text(git(&self.root, &["log", COMMITS, "-z", "--format=%H%x09%at%x09%an%x09%s"]).await?)?;
        Ok(output.split_terminator('\0').filter_map(parse_commit).collect())
    }

    pub async fn commit_diff(&self, hash: &str) -> io::Result<Diff> {
        if hash.is_empty() || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(io::Error::other("not a commit"));
        }
        let args = [&["show", "--format=", "--first-parent"], &PLAIN_DIFF[..], &[hash]].concat();
        Ok(clip(text(git(&self.root, &args).await?)?))
    }
}

/// Reads `--raw --numstat -z`: first the status of every file, then its counts.
fn parse_changes(output: &str, area: Area) -> Vec<Change> {
    let mut fields = output.split_terminator('\0');
    let mut changes: Vec<Change> = Vec::new();
    while let Some(field) = fields.next() {
        if field.starts_with(':') {
            let (Some(status), Some(path)) = (field.split(' ').next_back(), fields.next()) else { break };
            // A file in conflict comes once more, as modified.
            if !changes.iter().any(|change| change.path == path) {
                changes.push(Change { path: path.into(), area, status: status.into(), added: None, removed: None });
            }
        } else if let [added, removed, path] = field.splitn(3, '\t').collect::<Vec<_>>()[..]
            && let Some(change) = changes.iter_mut().find(|change| change.path == path)
        {
            (change.added, change.removed) = (added.parse().ok(), removed.parse().ok());
        }
    }
    changes
}

fn parse_commit(line: &str) -> Option<Commit> {
    let [hash, at, author, subject] = line.splitn(4, '\t').collect::<Vec<_>>()[..] else { return None };
    Some(Commit { hash: hash.into(), subject: subject.into(), author: author.into(), at: at.parse().ok()? })
}

fn clip(text: String) -> Diff {
    match text.char_indices().nth(DIFF_CHARS) {
        Some((end, _)) => Diff { text: text[..end].into(), is_clipped: true },
        None => Diff { text, is_clipped: false },
    }
}

async fn git(dir: &Path, args: &[&str]) -> io::Result<Output> {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir).args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"]).args(args);
    // Paths are not patterns, and reading must not get in the way of Claude's own git.
    command.env("GIT_LITERAL_PATHSPECS", "1").env("GIT_OPTIONAL_LOCKS", "0").output().await
}

fn text(output: Output) -> io::Result<String> {
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reviews_a_repository() {
        let dir = std::env::temp_dir().join(format!("tama git {}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let run = async |args: &[&str]| text(git(&dir, args).await.unwrap()).unwrap();
        let write = |name: &str, content: &str| std::fs::write(dir.join(name), content).unwrap();
        run(&["init", "--quiet", "--initial-branch=work"]).await;
        for (key, value) in [("user.name", "Ana"), ("user.email", "a@example.com"), ("commit.gpgsign", "false")] {
            run(&["config", key, value]).await;
        }
        let repository = Repository::containing(&dir.join("sub")).await.unwrap();
        write("first.txt", "a\n");
        repository.stage("first.txt", true).await.unwrap();
        repository.stage("first.txt", false).await.unwrap();
        assert_eq!(repository.changes().await.unwrap().files[0].area, Area::Untracked, "also before the first commit");

        write("ação [1].txt", "one\ntwo\n");
        write("gone.txt", "x\n");
        run(&["add", "."]).await;
        run(&["commit", "--quiet", "-m", "start\tnow"]).await;
        write("ação [1].txt", "one\n2\nthree\n");
        write("sub/new.txt", "new\n");
        std::fs::remove_file(dir.join("gone.txt")).unwrap();
        repository.stage("gone.txt", true).await.unwrap();

        let changes = repository.changes().await.unwrap();
        assert_eq!((changes.branch.as_str(), changes.ahead), ("work", None));
        let change = |path: &str, area, status: &str, counts: Option<(u32, u32)>| {
            let (added, removed) = counts.unzip();
            Change { path: path.into(), area, status: status.into(), added, removed }
        };
        let expected = [
            change("gone.txt", Area::Staged, "D", Some((0, 1))),
            change("ação [1].txt", Area::Unstaged, "M", Some((2, 1))),
            change("sub/new.txt", Area::Untracked, "?", None),
        ];
        assert_eq!(changes.files, expected);
        assert!(repository.diff("ação [1].txt", Area::Unstaged).await.unwrap().text.contains("-two\n+2\n+three"));
        assert!(repository.diff("sub/new.txt", Area::Untracked).await.unwrap().text.contains("+new"));

        let commits = repository.commits().await.unwrap();
        assert_eq!((commits.len(), commits[0].subject.as_str(), commits[0].author.as_str()), (1, "start\tnow", "Ana"));
        assert!(repository.commit_diff(&commits[0].hash).await.unwrap().text.contains("+two"));
        assert!(repository.commit_diff("--output=/tmp/x").await.is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
