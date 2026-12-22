use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub git: Repo,
    #[serde(default)]
    pub commit: Rules,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub max_scope_depth: Option<usize>,
    pub fallback_scope: Option<String>,
    pub scope_depth: BTreeMap<String, usize>,
}
impl Rules {
    pub fn prefix<'a>(&self, paths: impl Iterator<Item = &'a str>) -> String {
        let mut scope = None;
        for p in paths {
            let root = p.split('/').next().unwrap();
            let max = self.max_scope_depth.unwrap_or(3).max(1);
            let depth = self
                .scope_depth
                .get(root)
                .copied()
                .unwrap_or(match root {
                    "mods" | "profiles" | "plugins" | "root" => 2,
                    _ => max,
                })
                .clamp(1, max);
            let dir = p.rsplit_once('/').map_or(p, |x| x.0);
            let s = dir.split('/').take(depth).collect::<Vec<_>>().join("/");
            if scope.as_ref().is_some_and(|old| old != &s) {
                return format!("{}: ", self.fallback_scope.as_deref().unwrap_or("*"));
            }
            scope = Some(s);
        }
        scope.map_or(String::new(), |s| format!("{s}: "))
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repo {
    pub executable: Option<PathBuf>,
    pub directory: PathBuf,
    pub work_tree: PathBuf,
    pub branch: String,
    pub name: String,
    pub email: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub kind: char,
    pub stamp: Option<(u64, SystemTime)>,
    pub selected: bool,
}
impl Repo {
    fn cmd(&self) -> Command {
        let mut c = Command::new(self.executable.as_deref().unwrap_or(Path::new("git")));
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                c.env_remove(k);
            }
        }
        for key in ["AUTHOR", "COMMITTER"] {
            c.env(format!("GIT_{key}_NAME"), &self.name)
                .env(format!("GIT_{key}_EMAIL"), &self.email);
        }
        c.current_dir(&self.work_tree)
            .arg("--git-dir")
            .arg(&self.directory)
            .arg("--work-tree")
            .arg(&self.work_tree)
            .args([
                "--literal-pathspecs",
                "--no-optional-locks",
                "-c",
                "core.autocrlf=false",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "color.ui=false",
            ])
            .env("GIT_TERMINAL_PROMPT", "0");
        c
    }
    fn run(&self, args: &[&str]) -> Result<String> {
        let o = self.cmd().args(args).output()?;
        ensure!(
            o.status.success(),
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&o.stderr)
        );
        Ok(String::from_utf8(o.stdout)?)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.work_tree.is_absolute()
                && self.directory.is_absolute()
                && self.executable.as_ref().is_none_or(|p| p.is_absolute()),
            "Use absolute paths"
        );
        ensure!(
            !self.name.trim().is_empty() && self.email.contains('@'),
            "Missing commit identity"
        );
        let work = self.work_tree.canonicalize()?;
        let db = self.directory.canonicalize()?;
        ensure!(
            db == work.join(".git")
                || (!db.starts_with(&work)
                    && !work.starts_with(&db)
                    && !work.join(".git").exists()),
            "Unexpected nested repository"
        );
        ensure!(
            self.run(&["symbolic-ref", "HEAD"])?.trim() == format!("refs/heads/{}", self.branch),
            "Unexpected branch"
        );
        for f in [
            "MERGE_HEAD",
            "REBASE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-merge",
            "rebase-apply",
            "sequencer",
            "index.lock",
        ] {
            ensure!(!db.join(f).exists(), "Git busy: {f}");
        }
        Ok(())
    }
    pub fn head(&self) -> Result<String> {
        Ok(self
            .run(&[
                "for-each-ref",
                "--format=%(objectname)",
                &format!("refs/heads/{}", self.branch),
            ])?
            .trim()
            .to_string())
    }
    pub fn scan(&self) -> Result<Vec<File>> {
        self.check()?;
        let s = self.run(&["status", "--porcelain=v2", "-z", "--no-renames", "-uall"])?;
        let mut files = vec![];
        for item in s.split_terminator('\0') {
            let (path, kind) = if let Some(p) = item.strip_prefix("? ") {
                (p, 'A')
            } else {
                let fields: Vec<_> = item.splitn(9, ' ').collect();
                ensure!(
                    fields.len() == 9
                        && fields[0] == "1"
                        && fields[1].starts_with('.')
                        && fields[2] == "N...",
                    "Staged, conflicted or nested changes. Resolve outside vrgit."
                );
                (fields[8], fields[1].as_bytes()[1] as char)
            };
            ensure!(!path.ends_with('/'), "Nested repository: {path}");
            let mut full = self.work_tree.clone();
            for part in path.split('/') {
                full.push(part);
                if let Ok(md) = fs::symlink_metadata(&full) {
                    #[cfg(windows)]
                    {
                        use std::os::windows::fs::MetadataExt;
                        ensure!(md.file_attributes() & 1024 == 0, "Reparse point: {path}");
                    }
                    ensure!(!md.is_symlink(), "Symlink: {path}");
                }
            }
            let stamp = if kind == 'D' {
                None
            } else {
                let md = full.metadata()?;
                Some((md.len(), md.modified()?))
            };
            files.push(File {
                path: path.into(),
                kind,
                stamp,
                selected: false,
            });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }
    pub fn preview(&self, f: &File) -> Result<String> {
        let spec = format!("HEAD:{}", &f.path);
        let old = if f.kind == 'A' {
            0
        } else {
            self.run(&["cat-file", "-s", &spec])?
                .trim()
                .parse::<u64>()?
        };
        let new = f.stamp.map_or(0, |s| s.0);
        let mut out = format!("{}   {old} -> {new} bytes\n", f.path);
        if old.max(new) > 1024 * 1024 {
            out.push_str("Large file: size preview only");
        } else if f.kind == 'A' {
            let data = fs::read(self.work_tree.join(&f.path))?;
            if data.contains(&0) {
                out.push_str("Binary file")
            } else {
                for l in String::from_utf8_lossy(&data).lines() {
                    out.push_str(&format!("+{l}\n"));
                }
            }
        } else {
            out.push_str(&self.run(&["diff", "--no-ext-diff", "--no-textconv", "--", &f.path])?)
        }
        Ok(out)
    }

    pub fn commit(&self, head: &str, files: &[File], message: &str) -> Result<String> {
        ensure!(
            !message.lines().next().unwrap_or("").trim().is_empty(),
            "Empty subject"
        );
        ensure!(files.iter().any(|f| f.selected), "Select files");
        let fresh = self.scan()?;
        let verify = || -> Result<()> {
            ensure!(self.head()? == head, "HEAD changed. Refresh.");
            Ok(())
        };
        verify()?;
        let chosen: Vec<_> = files.iter().filter(|f| f.selected).collect();
        for &f in &chosen {
            let i = fresh
                .binary_search_by(|a| a.path.cmp(&f.path))
                .map_err(|_| anyhow::anyhow!("Refresh {}", f.path))?;
            ensure!(
                fresh[i].stamp == f.stamp && fresh[i].kind == f.kind,
                "Changed since scan: {}",
                f.path
            );
        }
        let index = self.directory.join("index");
        let lock = self.directory.join("index.lock");
        let mut guard = fs::File::create_new(&lock).context("Cannot reserve index")?;
        let mut published = false;
        let result = (|| {
            if index.exists() {
                std::io::copy(&mut fs::File::open(&index)?, &mut guard)?;
            }
            drop(guard);
            if !index.exists() {
                fs::remove_file(&lock)?;
            }
            let invoke = |args: &[&str], input: &[u8]| -> Result<Vec<u8>> {
                let mut child = self
                    .cmd()
                    .env("GIT_INDEX_FILE", &lock)
                    .args(args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()?;
                let sent = child.stdin.take().unwrap().write_all(input);
                let o = child.wait_with_output()?;
                ensure!(
                    o.status.success(),
                    "git {}: {}",
                    args[0],
                    String::from_utf8_lossy(&o.stderr)
                );
                sent?;
                Ok(o.stdout)
            };
            if !index.exists() {
                ensure!(head.is_empty(), "Missing index");
                invoke(&["read-tree", "--empty"], b"")?;
            }
            let names: Vec<u8> = chosen
                .iter()
                .flat_map(|f| f.path.bytes().chain([0]))
                .collect();
            invoke(
                &["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"],
                &names,
            )?;
            let staged = invoke(
                &["diff", "--cached", "--name-only", "--no-renames", "-z"],
                b"",
            )?;
            ensure!(
                staged == names,
                "Staged paths differ from selection. Refresh."
            );
            ensure!(
                invoke(&["diff-files", "--name-only", "-z"], b"")?
                    .split(|b| *b == 0)
                    .all(|p| chosen
                        .binary_search_by(|f| f.path.as_bytes().cmp(p))
                        .is_err()),
                "Files changed during staging"
            );
            verify()?;
            invoke(
                &["commit", "--cleanup=verbatim", "-F", "-"],
                message.as_bytes(),
            )?;
            published = true;
            fs::rename(&lock, &index).context(
                "Committed but index replacement failed. Recover index.lock before continuing",
            )?;
            self.head()
        })();
        if !published {
            let _ = fs::remove_file(lock);
        }
        result
    }
}
