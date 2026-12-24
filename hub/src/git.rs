//! What changed in a repository, as the user reviews it on the phone.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::process::Command;

const DIFF_CHARS: usize = 200_000;
const COMMITS: &str = "--max-count=50";
const BRANCHES: &str = "--count=100";
/// A push also runs the repository's own checks.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(5 * 60);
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
    pub hash: String,
    subject: String,
    author: String,
    at: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Branch {
    name: String,
    upstream: Option<String>,
    /// As git says it: "ahead 1, behind 2", or "gone".
    track: Option<String>,
    at: u64,
    /// The folder it is checked out in.
    folder: Option<PathBuf>,
    is_current: bool,
    subject: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct PullRequest {
    number: u64,
    title: String,
    url: String,
    branch: String,
    is_draft: bool,
    checks: Checks,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Checks {
    passed: u32,
    failed: u32,
    pending: u32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sync {
    Fetch,
    Pull,
    Push,
}

#[derive(Debug, Serialize)]
pub struct OldEntry {
    name: String,
    is_folder: bool,
    size: u64,
}

/// The name of the repository `dir` is in, or its own outside one. Claude moves through the folders of a project.
pub fn project_name(dir: &Path) -> String {
    // A home folder kept in git is not the project of everything inside it.
    let home = std::env::home_dir();
    let is_root = |dir: &&Path| Some(*dir) != home.as_deref() && dir.join(".git").exists();
    let root = dir.ancestors().find(is_root).unwrap_or(dir);
    root.file_name().unwrap_or(root.as_os_str()).to_string_lossy().into_owned()
}

/// Where a folder stands, in one line of the list.
#[derive(Debug, PartialEq, Serialize)]
pub struct Head {
    /// None when no branch is checked out.
    branch: Option<String>,
    /// Something is not committed, new files included.
    is_dirty: bool,
}

pub async fn head(dir: &Path) -> io::Result<Head> {
    let status = text(git(dir, &["status", "--porcelain=v2", "--branch"]).await?)?;
    let branch = status.lines().find_map(|line| line.strip_prefix("# branch.head ")).filter(|name| *name != "(detached)");
    Ok(Head { branch: branch.map(Into::into), is_dirty: status.lines().any(|line| !line.starts_with('#')) })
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

    /// The latest whose message has `search`, after the first `skip`.
    pub async fn commits(&self, search: &str, skip: u32) -> io::Result<Vec<Commit>> {
        let (search, skip) = (format!("--grep={search}"), format!("--skip={skip}"));
        let filter = ["--regexp-ignore-case", "--fixed-strings", &search];
        let args = [&["log", COMMITS, &skip, "-z", "--format=%H%x09%at%x09%an%x09%s"], &filter[..]].concat();
        let output = text(git(&self.root, &args).await?)?;
        Ok(output.split_terminator('\0').filter_map(parse_commit).collect())
    }

    pub async fn branches(&self) -> io::Result<Vec<Branch>> {
        let output = text(git(&self.root, &["for-each-ref", "refs/heads", "--sort=-committerdate", BRANCHES, BRANCH_FIELDS]).await?)?;
        Ok(output.lines().filter_map(parse_branch).collect())
    }

    /// The open ones on GitHub, as its `gh` sees them.
    pub async fn pull_requests(&self) -> io::Result<Vec<PullRequest>> {
        let mut gh = Command::new("gh");
        gh.args(["pr", "list", "--state", "open", "--limit", "50", "--json"]);
        gh.arg("number,title,url,headRefName,isDraft,statusCheckRollup").current_dir(&self.root).env("GH_PROMPT_DISABLED", "1");
        let list: Vec<Value> = serde_json::from_str(&text(finish(&mut gh).await?)?)?;
        Ok(list.iter().filter_map(parse_pull_request).collect())
    }

    /// Only plain advances, never forced: when the two sides diverged, git refuses.
    pub async fn sync(&self, action: Sync) -> io::Result<()> {
        let branch = text(git(&self.root, &["branch", "--show-current"]).await?)?;
        let has_upstream = git(&self.root, &["rev-parse", "--verify", "--quiet", "@{upstream}"]).await?.status.success();
        let args: &[&str] = match action {
            Sync::Fetch => &["fetch"],
            Sync::Pull => &["pull", "--ff-only"],
            Sync::Push if has_upstream => &["push"],
            Sync::Push => &["push", "--set-upstream", "origin", branch.trim()],
        };
        text(finish(&mut command(&self.root, args)).await?).map(drop)
    }

    /// A folder of its own for `branch`, next to the repository's. Creates the branch if it is new.
    pub async fn add_worktree(&self, branch: &str) -> io::Result<PathBuf> {
        if !git(&self.root, &["check-ref-format", "--branch", branch]).await?.status.success() {
            return Err(io::Error::other("bad_name"));
        }
        let name = self.root.file_name().unwrap_or_default().to_string_lossy();
        let folder = self.root.with_file_name(format!("{name}-{}", branch.replace('/', "-")));
        if folder.exists() {
            return Err(io::Error::other("exists"));
        }
        let place = folder.to_str().ok_or_else(|| io::Error::other("bad_name"))?;
        let known = git(&self.root, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]).await?;
        let args: &[&str] = if known.status.success() {
            &["worktree", "add", place, branch]
        } else {
            &["worktree", "add", "-b", branch, place]
        };
        text(finish(&mut command(&self.root, args)).await?)?;
        Ok(folder)
    }

    /// A folder as it was in a commit; the root is "".
    pub async fn tree(&self, hash: &str, path: &str) -> io::Result<Vec<OldEntry>> {
        let listing = git(&self.root, &["ls-tree", "-z", "--long", &format!("{}:{path}", checked(hash)?)]).await?;
        let mut entries: Vec<OldEntry> = text(listing)?.split_terminator('\0').filter_map(parse_old_entry).collect();
        entries.sort_by_cached_key(|entry| (!entry.is_folder, entry.name.to_lowercase()));
        Ok(entries)
    }

    pub async fn old_file(&self, hash: &str, path: &str, limit: u64) -> io::Result<Vec<u8>> {
        let object = format!("{}:{path}", checked(hash)?);
        let size = git(&self.root, &["cat-file", "-s", &object]).await?;
        let size: u64 = text(size).ok().and_then(|size| size.trim().parse().ok()).ok_or_else(|| io::Error::other("no_file"))?;
        if size > limit {
            return Err(io::Error::other("too_big"));
        }
        let content = git(&self.root, &["cat-file", "blob", &object]).await?;
        if content.status.success() { Ok(content.stdout) } else { Err(io::Error::other("no_file")) }
    }

    pub async fn commit_diff(&self, hash: &str) -> io::Result<Diff> {
        let hash = checked(hash)?;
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

/// Only a hash, which git cannot take for an option.
fn checked(hash: &str) -> io::Result<&str> {
    let is_hash = !hash.is_empty() && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
    if is_hash { Ok(hash) } else { Err(io::Error::other("not a commit")) }
}

/// From "<mode> <type> <object> <size>\t<name>".
fn parse_old_entry(line: &str) -> Option<OldEntry> {
    let (about, name) = line.split_once('\t')?;
    let mut about = about.split_ascii_whitespace().skip(1);
    let is_folder = about.next()? == "tree";
    Some(OldEntry { name: name.into(), is_folder, size: about.nth(1)?.parse().unwrap_or(0) })
}

fn parse_commit(line: &str) -> Option<Commit> {
    let [hash, at, author, subject] = line.splitn(4, '\t').collect::<Vec<_>>()[..] else { return None };
    Some(Commit { hash: hash.into(), subject: subject.into(), author: author.into(), at: at.parse().ok()? })
}

const BRANCH_FIELDS: &str = "--format=%(refname:short)%09%(upstream:short)%09%(upstream:track,nobracket)%09%(committerdate:unix)%09%(worktreepath)%09%(HEAD)%09%(contents:subject)";

fn parse_branch(line: &str) -> Option<Branch> {
    let [name, upstream, track, at, folder, head, subject] = line.splitn(7, '\t').collect::<Vec<_>>()[..] else { return None };
    let known = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
    Some(Branch {
        name: name.into(),
        upstream: known(upstream),
        track: known(track),
        at: at.parse().ok()?,
        folder: known(folder).map(PathBuf::from),
        is_current: head == "*",
        subject: subject.into(),
    })
}

fn parse_pull_request(pull: &Value) -> Option<PullRequest> {
    let mut checks = Checks::default();
    for check in pull["statusCheckRollup"].as_array().into_iter().flatten() {
        // A check has a conclusion once it ends; the older kind only has a state.
        let result = check["conclusion"].as_str().filter(|text| !text.is_empty()).or(check["state"].as_str());
        match result.unwrap_or_default() {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => checks.passed += 1,
            "" | "PENDING" | "EXPECTED" => checks.pending += 1,
            _ => checks.failed += 1,
        }
    }
    let field = |name: &str| pull[name].as_str().map(str::to_string);
    Some(PullRequest {
        number: pull["number"].as_u64()?,
        title: field("title")?,
        url: field("url")?,
        branch: field("headRefName")?,
        is_draft: pull["isDraft"] == true,
        checks,
    })
}

fn clip(text: String) -> Diff {
    match text.char_indices().nth(DIFF_CHARS) {
        Some((end, _)) => Diff { text: text[..end].into(), is_clipped: true },
        None => Diff { text, is_clipped: false },
    }
}

async fn git(dir: &Path, args: &[&str]) -> io::Result<Output> {
    command(dir, args).output().await
}

/// For what may take long: the network, or the repository's hooks.
async fn finish(command: &mut Command) -> io::Result<Output> {
    let output = command.stdin(Stdio::null()).kill_on_drop(true).output();
    tokio::time::timeout(NETWORK_TIMEOUT, output).await.map_err(|_| io::Error::other("too_slow"))?
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir).args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"]).args(args);
    // Paths are not patterns, and reading must not get in the way of Claude's own git.
    command.env("GIT_LITERAL_PATHSPECS", "1").env("GIT_OPTIONAL_LOCKS", "0");
    // Nobody is there to type a password.
    command.env("GIT_TERMINAL_PROMPT", "0").env("SSH_ASKPASS_REQUIRE", "never");
    // Some of its messages are recognised.
    command.env("LC_ALL", "C.UTF-8");
    command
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

    #[test]
    fn a_project_is_its_repository() {
        let root = std::env::temp_dir().join(format!("tama-project-{}", std::process::id()));
        std::fs::create_dir_all(root.join("shop/web/src")).unwrap();
        std::fs::create_dir_all(root.join("shop/.git")).unwrap();
        assert_eq!(project_name(&root.join("shop/web/src")), "shop");
        assert_eq!(project_name(&root.join("notes")), "notes");
        assert_eq!(project_name(Path::new("/")), "/");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn counts_the_checks_of_a_pull_request() {
        let checks = serde_json::json!([
            { "conclusion": "SUCCESS" }, { "conclusion": "", "status": "IN_PROGRESS" }, { "conclusion": "FAILURE" },
            { "state": "PENDING" }, { "state": "SUCCESS" },
        ]);
        let pull = serde_json::json!({
            "number": 7, "title": "t", "url": "u", "headRefName": "b", "isDraft": true, "statusCheckRollup": checks,
        });
        assert_eq!(parse_pull_request(&pull).unwrap().checks, Checks { passed: 2, failed: 1, pending: 2 });
    }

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

        let work = |is_dirty| Head { branch: Some("work".into()), is_dirty };
        assert_eq!(head(&dir.join("sub")).await.unwrap(), work(true));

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

        let commits = repository.commits("", 0).await.unwrap();
        assert_eq!((commits.len(), commits[0].subject.as_str(), commits[0].author.as_str()), (1, "start\tnow", "Ana"));
        assert!(repository.commit_diff(&commits[0].hash).await.unwrap().text.contains("+two"));
        assert_eq!(repository.commits("START", 0).await.unwrap(), commits);
        assert!(repository.commits("st.rt", 0).await.unwrap().is_empty());
        assert!(repository.commits("", 1).await.unwrap().is_empty());
        let branches = repository.branches().await.unwrap();
        assert_eq!((branches.len(), branches[0].name.as_str(), branches[0].is_current), (1, "work", true));
        assert_eq!(repository.add_worktree("-b").await.unwrap_err().to_string(), "bad_name");
        assert!(repository.commit_diff("--output=/tmp/x").await.is_err());
        run(&["add", "."]).await;
        run(&["commit", "--quiet", "-m", "rest"]).await;
        assert_eq!(head(&dir).await.unwrap(), work(false));
        run(&["checkout", "--quiet", "--detach"]).await;
        assert_eq!(head(&dir).await.unwrap(), Head { branch: None, is_dirty: false });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
