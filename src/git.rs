use anyhow::{Context, Result, ensure};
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
    pub fn selected_prefix(&self, files: &[File]) -> String {
        let selected = files.iter().filter(|f| f.selected);
        if let Some(name) = selected.clone().find_map(|f| mod_folder(&f.path))
            && let Some(root) =
                tracked_install_scope(selected.clone().map(|f| f.path.as_str()), name)
        {
            return self.prefix(std::iter::once(root.as_str()));
        }
        let has_plugin = selected.clone().any(|f| is_mod_plugin(&f.path));
        if let Some(name) = selected.clone().find_map(|f| mod_folder(&f.path))
            && selected.clone().all(|f| {
                mod_folder(&f.path) == Some(name) || accompanies_mod(&f.path, name, has_plugin)
            })
        {
            return self.prefix(
                selected
                    .filter(|f| mod_folder(&f.path) == Some(name))
                    .map(|f| f.path.as_str()),
            );
        }
        self.prefix(selected.map(|f| f.path.as_str()))
    }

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

const RIC_SAVES: &str = "plugins/data/remember_installation_choices/saves_v4/";

fn tracked_install_scope<'a>(paths: impl Iterator<Item = &'a str>, name: &str) -> Option<String> {
    let meta = format!("mods/{name}/meta.ini");
    let mut tracked = false;
    let mut stylesheet = false;
    let mut tool = None;
    let mut plugin = None;
    let mut multiple = false;
    let mut plugin_data = false;
    for path in paths {
        if path == meta {
            tracked = true;
        } else if accompanies_mod(path, name, false) {
            continue;
        } else if let Some(folder) = tool_folder(path) {
            if tool.replace(folder).is_some_and(|old| old != folder) {
                return None;
            }
        } else if path.starts_with("stylesheets/") {
            stylesheet = true;
        } else if path.starts_with(RIC_SAVES) {
            // A save for another mod is unrelated, even inside plugins/data.
            return None;
        } else if path.starts_with("plugins/data/") {
            plugin_data = true;
        } else {
            let entry = path.strip_prefix("plugins/")?;
            let id = match entry.split_once('/') {
                Some((folder, _)) => folder,
                None => {
                    let (stem, ext) = entry.rsplit_once('.')?;
                    if !ext.eq_ignore_ascii_case("py") && !ext.eq_ignore_ascii_case("dll") {
                        return None;
                    }
                    stem
                }
            };
            multiple |= plugin.replace(id).is_some_and(|old| old != id);
        }
    }
    if !tracked {
        return None;
    }
    if let Some(tool) = tool {
        return (!stylesheet && plugin.is_none() && !plugin_data).then(|| format!("tools/{tool}/"));
    }
    // Use the tracking mod name for a theme with multiple palettes and a companion.
    if stylesheet {
        return Some(format!("stylesheets/{name}/"));
    }
    let id = plugin?;
    Some(if multiple {
        "plugins/".into()
    } else {
        format!("plugins/{id}/")
    })
}

fn tool_folder(path: &str) -> Option<&str> {
    let (name, _) = path.strip_prefix("tools/")?.split_once('/')?;
    Some(name)
}

fn mod_folder(path: &str) -> Option<&str> {
    let (name, _) = path.strip_prefix("mods/")?.split_once('/')?;
    Some(name)
}

fn is_mod_plugin(path: &str) -> bool {
    let Some((_, file)) = path.strip_prefix("mods/").and_then(|p| p.split_once('/')) else {
        return false;
    };
    !file.contains('/')
        && file.rsplit_once('.').is_some_and(|(_, ext)| {
            ["esp", "esm", "esl"]
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
        })
}

fn accompanies_mod(path: &str, name: &str, has_plugin: bool) -> bool {
    if let Some(profile) = path.strip_prefix("profiles/") {
        return match profile.split_once('/') {
            Some((_, "modlist.txt")) => true,
            Some((_, "plugins.txt" | "loadorder.txt")) => has_plugin,
            _ => false,
        };
    }
    path.strip_prefix(RIC_SAVES)
        .and_then(|save| save.split_once('/'))
        .and_then(|(_, file)| file.strip_suffix(".json"))
        == Some(name)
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
    fn database(&self) -> Result<PathBuf> {
        if self.directory.is_file() {
            ensure!(
                self.directory.canonicalize()? == self.work_tree.join(".git").canonicalize()?,
                "Unexpected Git pointer"
            );
            return Ok(PathBuf::from(
                self.run(&["rev-parse", "--absolute-git-dir"])?.trim_end(),
            ));
        }
        Ok(self.directory.clone())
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
        let db = self.database()?.canonicalize()?;
        let dot = self.work_tree.join(".git");
        if dot.try_exists()? {
            let resolved = self.run(&["rev-parse", "--resolve-git-dir", ".git"])?;
            ensure!(
                self.work_tree.join(resolved.trim_end()).canonicalize()? == db,
                "Worktree .git points to a different repository"
            );
        }
        if db != work.join(".git") {
            ensure!(
                !db.starts_with(&work) && !work.starts_with(&db),
                "Unexpected nested repository"
            );
            if !dot.is_file() {
                let configured = self
                    .run(&["config", "--local", "--path", "--get", "core.worktree"])
                    .context("Split Git directory needs local core.worktree")?;
                ensure!(
                    db.join(configured.trim()).canonicalize()? == work,
                    "Wrong work tree for this Git directory"
                );
            }
        }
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
        // Both refresh and commit use binary search on the selected paths.
        files.sort_by(|a, b| a.path.cmp(&b.path));
        // Status can report a size change even when a clean filter produces
        // the indexed bytes. Ask Git once for all actual unstaged differences.
        if files.iter().any(|f| f.kind == 'M') {
            let diff = self.run(&[
                "-c",
                "diff.autoRefreshIndex=true",
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
                "--name-only",
                "-z",
                "--",
            ])?;
            let changed: std::collections::HashSet<_> = diff.split_terminator('\0').collect();
            let empty: Vec<_> = files
                .iter()
                .filter(|f| f.kind == 'M' && !changed.contains(f.path.as_str()))
                .collect();
            if !empty.is_empty() {
                self.update_index(&self.head()?, &empty, None)?;
                files.retain(|f| f.kind != 'M' || changed.contains(f.path.as_str()));
            }
        }
        Ok(files)
    }

    pub fn preview(&self, f: &File) -> Result<String> {
        let spec = format!("HEAD:{}", f.path);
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
        self.update_index(head, &chosen, Some(message))
    }

    // With no commit message, refresh stat data only. Re-adding a changed
    // file directly could stage an edit made between the scan and the add.
    fn update_index(&self, head: &str, chosen: &[&File], message: Option<&str>) -> Result<String> {
        let verify = || -> Result<()> {
            ensure!(
                self.head()? == head
                    && self.run(&["symbolic-ref", "HEAD"])?.trim()
                        == format!("refs/heads/{}", self.branch),
                "Branch or HEAD changed. Refresh."
            );
            Ok(())
        };
        verify()?;
        let db = self.database()?;
        let index = db.join("index");
        let lock = db.join("index.lock");

        let temp = tempfile::tempdir_in(&db)?;
        let pending = temp.path().join("index");
        let guard = fs::File::create_new(&lock).context("Cannot reserve index")?;
        drop(guard);
        let mut published = false;
        let result = (|| {
            if index.exists() {
                fs::copy(&index, &pending)?;
                ensure!(
                    self.run(&["diff", "--cached", "--no-renames", "--name-only", "-z"])?
                        .is_empty(),
                    "Git index changed during capture"
                );
            }

            let invoke = |args: &[&str], input: &[u8]| -> Result<Vec<u8>> {
                let mut child = self
                    .cmd()
                    .env("GIT_INDEX_FILE", &pending)
                    .args(args)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()?;
                let mut stdin = child.stdin.take().unwrap();
                let (o, sent) = std::thread::scope(|s| {
                    let writer = s.spawn(move || stdin.write_all(input));
                    (child.wait_with_output(), writer.join().unwrap())
                });
                let o = o?;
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
            for f in chosen {
                let path = self.work_tree.join(&f.path);
                if let Some((size, time)) = f.stamp {
                    let meta = path.metadata()?;
                    ensure!(
                        meta.len() == size && meta.modified()? == time,
                        "Changed while staging: {}",
                        f.path
                    );
                } else {
                    ensure!(!path.try_exists()?, "Deleted path reappeared: {}", f.path);
                }
            }
            let staged = invoke(
                &["diff", "--cached", "--name-only", "--no-renames", "-z"],
                b"",
            )?;
            if message.is_none() {
                ensure!(
                    staged.is_empty(),
                    "Refresh would stage changes. Scan again."
                );
            } else {
                ensure!(
                    staged == names,
                    "Staged paths differ from selection. Refresh."
                );
            }
            ensure!(
                invoke(&["diff-files", "--name-only", "-z"], b"")?
                    .split(|b| *b == 0)
                    .all(|p| chosen
                        .binary_search_by(|f| f.path.as_bytes().cmp(p))
                        .is_err()),
                "Files changed during staging"
            );
            verify()?;
            if let Some(message) = message {
                invoke(
                    &["commit", "--cleanup=verbatim", "-F", "-"],
                    message.as_bytes(),
                )?;
            } else {
                fs::rename(&pending, &lock).context("Cannot prepare refreshed index")?;
                fs::rename(&lock, &index).context("Cannot publish refreshed index")?;
                published = true;
                return Ok(head.to_owned());
            }
            published = true;
            fs::rename(&pending, &lock)
                .context("Commit made, rebuild Git index before proceeding")?;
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

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Repo) {
        let tmp = tempfile::tempdir().unwrap();
        let work_tree = tmp.path().join("portable instance");
        let directory = tmp.path().join("split.git");
        fs::create_dir(&work_tree).unwrap();
        let r = Repo {
            executable: None,
            directory,
            work_tree,
            branch: "main".into(),
            name: "Test Modder".into(),
            email: "test@example.invalid".into(),
        };
        assert!(
            r.cmd()
                .args(["init", "-b", "main"])
                .output()
                .unwrap()
                .status
                .success()
        );
        r.run(&["config", "core.worktree", r.work_tree.to_str().unwrap()])
            .unwrap();
        (tmp, r)
    }
    #[test]
    fn refresh_filter_only_edits_but_keep_real_changes() -> Result<()> {
        let (_tmp, r) = fixture();
        let name = "[test] 雪.cfg";
        let path = r.work_tree.join(name);
        fs::write(
            r.directory.join("info/attributes"),
            "*.cfg -text filter=strip\n",
        )?;
        r.run(&["config", "filter.strip.clean", "sed '/^volatile=/d'"])?;
        r.run(&["config", "filter.strip.required", "true"])?;
        fs::write(&path, "keep=1\nvolatile=x\n")?;
        fs::write(r.work_tree.join("binary"), [0, 1])?;
        fs::write(r.work_tree.join("removed"), "old")?;
        r.run(&["add", "-A"])?;
        r.run(&["commit", "-m", "initial"])?;
        fs::write(&path, "keep=1\nvolatile=longer\n")?;
        let head = r.head()?;
        let entries = r.run(&["ls-files", "--stage", "-z"])?;
        assert!(r.run(&["status", "--porcelain", "-z"])?.contains(name));
        assert!(r.scan()?.is_empty());
        assert_eq!(r.head()?, head);
        assert_eq!(entries, r.run(&["ls-files", "--stage", "-z"])?);
        assert!(r.run(&["status", "--porcelain", "-z"])?.is_empty());
        assert_eq!(fs::read_to_string(&path)?, "keep=1\nvolatile=longer\n");
        r.run(&["rebase", "HEAD"])?;
        fs::write(&path, "keep=1\nvolatile=longer again\n")?;

        fs::write(r.work_tree.join("binary"), [0, 2, 3])?;
        fs::remove_file(r.work_tree.join("removed"))?;
        fs::write(r.work_tree.join("new.cfg"), "volatile=x\n")?;
        let files = r.scan()?;
        assert_eq!(
            files
                .iter()
                .map(|f| (f.path.as_str(), f.kind))
                .collect::<Vec<_>>(),
            [("binary", 'M'), ("new.cfg", 'A'), ("removed", 'D')]
        );
        assert!(!r.run(&["status", "--porcelain", "-z"])?.contains(name));
        assert_eq!(entries, r.run(&["ls-files", "--stage", "-z"])?);
        fs::write(&path, "keep=2\nvolatile=longer\n")?;
        let mut files = r.scan()?;
        let edited = files.iter_mut().find(|f| f.path == name).unwrap();
        assert!(r.preview(edited)?.contains("+keep=2"));
        // A real edit reaching the refresh path must never be published.
        let before = fs::read(r.directory.join("index"))?;
        let err = r.update_index(&head, &[edited], None).unwrap_err();
        assert!(err.to_string().contains("would stage changes"));
        assert_eq!(before, fs::read(r.directory.join("index"))?);
        assert!(!r.directory.join("index.lock").exists());
        edited.selected = true;
        r.commit(&r.head()?, &files, "update")?;
        assert_eq!(r.run(&["show", &format!("HEAD:{name}")])?, "keep=2\n");
        assert_eq!(fs::read_to_string(path)?, "keep=2\nvolatile=longer\n");
        r.run(&["config", "filter.strip.clean", "exit 1"])?;
        fs::write(r.work_tree.join(name), "keep=3\nvolatile=more changes\n")?;
        assert!(r.scan().is_err());
        Ok(())
    }

    #[test]
    fn refresh_multiple_paths_only_with_a_clean_index() -> Result<()> {
        let (_tmp, r) = fixture();
        fs::write(
            r.directory.join("info/attributes"),
            "*.cfg -text filter=strip\n",
        )?;
        r.run(&["config", "filter.strip.clean", "sed '/^volatile=/d'"])?;
        let paths = ["a.cfg", "b [2].cfg"];
        for name in paths {
            fs::write(r.work_tree.join(name), "keep\nvolatile=x\n")?;
        }
        let other = r.work_tree.join("real.txt");
        fs::write(&other, "one")?;
        r.run(&["add", "-A"])?;
        r.run(&["commit", "-m", "initial"])?;
        for name in paths {
            fs::write(r.work_tree.join(name), "keep\nvolatile=longer\n")?;
        }
        fs::write(&other, "two!")?;
        r.run(&["add", "real.txt"])?;
        let staged = fs::read(r.directory.join("index"))?;
        assert!(r.scan().is_err());
        assert_eq!(staged, fs::read(r.directory.join("index"))?);
        r.run(&["restore", "--staged", "--", "real.txt"])?;
        let files = r.scan()?;
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "real.txt");
        assert_eq!(r.run(&["status", "--porcelain", "-z"])?, " M real.txt\0");
        assert!(r.run(&["diff", "--cached", "--name-only"])?.is_empty());
        Ok(())
    }

    #[test]
    fn fomod_install_keeps_all_selected_files() -> Result<()> {
        let (_tmp, r) = fixture();
        let rules = Rules::default();
        let name = "Scrambled Bugs - Vendor Respawn Fix";
        let parent = "mods/Scrambled Bugs/meta.ini";
        let list = "profiles/VoidRim/modlist.txt";
        let meta = format!("mods/{name}/meta.ini");
        let dll = format!("mods/{name}/SKSE/Plugins/VendorRespawnFix.dll");
        let ric = format!(
            "plugins/data/remember_installation_choices/saves_v4/Skyrim_Special_Edition/{name}.json"
        );
        let write = |path: &str, data: &str| -> Result<()> {
            let path = r.work_tree.join(path);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, data)?;
            Ok(())
        };
        fs::write(
            r.directory.join("info/attributes"),
            "/mods/*/meta.ini -text filter=mo2meta\n",
        )?;
        fs::write(
            r.directory.join("meta.sed"),
            include_bytes!("../examples/mo2-meta-clean.sed"),
        )?;
        r.run(&[
            "config",
            "filter.mo2meta.clean",
            "sed -b -E -f ../split.git/meta.sed",
        ])?;
        r.run(&["config", "filter.mo2meta.required", "true"])?;
        r.run(&["config", "filter.mo2meta.smudge", "sed -b -e ''"])?;
        let initial = "[General]\r\nversion=1\r\nlastNexusQuery=2026-12-23T12:13:43Z\r\nlastNexusUpdate=2026-12-23T12:13:43Z\r\n";
        write(parent, initial)?;
        write(list, "base\n")?;
        r.run(&["add", "-A"])?;
        r.run(&["commit", "-m", "base"])?;
        let updated = initial.replace("12:13:43", "12:16:42");
        write(parent, &updated)?;
        assert_eq!(
            r.run(&["show", &format!("HEAD:{parent}")])?,
            initial.replace("2026-12-23T12:13:43Z", "2011-11-11T11:11:11Z")
        );
        write(list, "base\n+fix\n")?;
        for path in [&meta, &dll, &ric] {
            write(path, "added")?;
        }
        let mut files = r.scan()?;
        assert!(!files.iter().any(|f| f.path == parent));
        let expected = format!("mods/{name}: ");
        for paths in [
            vec![&meta[..], list],
            vec![&meta, &ric],
            vec![&meta, &ric, list, &dll],
        ] {
            for f in &mut files {
                f.selected = paths.contains(&f.path.as_str());
            }
            assert_eq!(rules.selected_prefix(&files), expected);
        }
        r.commit(&r.head()?, &files, &format!("{expected}add"))?;
        let changed = r.run(&["diff", "--name-only", "HEAD^", "HEAD"])?;
        assert_eq!(changed.lines().count(), 4);
        assert_eq!(fs::read_to_string(r.work_tree.join(parent))?, updated);
        assert!(r.scan()?.is_empty());

        write(parent, &updated.replace("version=1", "version=2"))?;
        write(&meta, "changed")?;
        let mut files = r.scan()?;
        for f in &mut files {
            f.selected = true;
        }
        assert_eq!(rules.selected_prefix(&files), "*: ");
        Ok(())
    }

    fn file(path: &str) -> File {
        File {
            path: path.into(),
            kind: 'A',
            selected: true,
            stamp: None,
        }
    }

    #[test]
    fn tracked_mo2_plugin_scopes() {
        let mut rules = Rules::default();
        for (paths, expected) in [
            (
                vec!["plugins/voidrim_helper.py"],
                "plugins/voidrim_helper: ",
            ),
            (vec!["plugins/bsplugins.dll"], "plugins/bsplugins: "),
            (
                vec![
                    "plugins/rootbuilder/__init__.py",
                    "plugins/rootbuilder/plugin/sub.py",
                ],
                "plugins/rootbuilder: ",
            ),
            (
                vec!["plugins/data/DDS/DDSFile.py", "plugins/DDSPreview.py"],
                "plugins/DDSPreview: ",
            ),
            (
                vec![
                    "plugins/preview_nif.dll",
                    "plugins/preview_nif_browser.dll",
                    "plugins/data/shaders/a.vert",
                ],
                "plugins: ",
            ),
        ] {
            let mut files = vec![
                file("mods/Tracker/meta.ini"),
                file("profiles/VoidRim/modlist.txt"),
                file("plugins/data/remember_installation_choices/saves_v4/Skyrim/Tracker.json"),
            ];
            files.extend(paths.into_iter().map(file));
            assert_eq!(rules.selected_prefix(&files), expected);
            files.reverse();
            assert_eq!(rules.selected_prefix(&files), expected);
        }
        rules.scope_depth.insert("plugins".into(), 1);
        assert_eq!(
            rules.selected_prefix(&[file("mods/Tracker/meta.ini"), file("plugins/bsplugins.dll")]),
            "plugins: "
        );
    }

    #[test]
    fn stylesheet_precedes_companion() {
        let mut rules = Rules::default();
        let mut files = vec![
            file("mods/Void Theme/meta.ini"),
            file("profiles/VoidRim/modlist.txt"),
            file("plugins/Void-theme.py"),
            file("stylesheets/Void.qss"),
            file("stylesheets/Void Light.qss"),
            file("stylesheets/Void/shared/indicators/checkbox-checked-selected.svg"),
            file("stylesheets/Void/LICENSE"),
        ];
        assert_eq!(rules.selected_prefix(&files), "stylesheets/Void Theme: ");
        files[2].selected = false;
        assert_eq!(rules.selected_prefix(&files), "stylesheets/Void Theme: ");
        for f in &mut files[3..] {
            f.selected = false;
        }
        files[2].selected = true;
        assert_eq!(rules.selected_prefix(&files), "plugins/Void-theme: ");
        for other in [
            "mods/Other/meta.ini",
            "mods/Void Theme/extra.txt",
            "tools/X/x.exe",
            "profiles/VoidRim/plugins.txt",
            "ModOrganizer.ini",
            "plugins/data/remember_installation_choices/saves_v4/Skyrim/Other.json",
        ] {
            files.push(file(other));
            assert_eq!(rules.selected_prefix(&files), "*: ", "{other}");
            files[3].selected = true;
            assert_eq!(rules.selected_prefix(&files), "*: ", "{other}");
            files[3].selected = false;
            files.pop();
        }
        files[3].selected = true;
        rules.max_scope_depth = Some(1);
        assert_eq!(rules.selected_prefix(&files), "stylesheets: ");
        files[0].selected = false;
        assert_eq!(rules.selected_prefix(&files), "*: ");
    }

    #[test]
    fn tool_install_scope() {
        let mut rules = Rules::default();
        let mut files = vec![
            file("tools/DIP/7-zip/7z.dll"),
            file("mods/Dynamic Interface Patcher/meta.ini"),
            file("profiles/VoidRim/modlist.txt"),
            file("tools/DIP/DIP.exe"),
            file(
                "plugins/data/remember_installation_choices/saves_v4/Skyrim/Dynamic Interface Patcher.json",
            ),
        ];
        assert_eq!(rules.selected_prefix(&files), "tools/DIP: ");
        assert_eq!(rules.selected_prefix(&files[..2]), "tools/DIP: ");
        assert_eq!(rules.selected_prefix(&files[..1]), "tools/DIP/7-zip: ");
        for other in [
            "tools/xEdit/xTESEdit.exe",
            "tools/README.md",
            "mods/Other/meta.ini",
            "mods/Dynamic Interface Patcher/extra.txt",
            "profiles/VoidRim/skyrim.ini",
            "profiles/VoidRim/plugins.txt",
            "ModOrganizer.ini",
            "plugins/data/remember_installation_choices/saves_v4/Skyrim/Other.json",
        ] {
            files.push(file(other));
            assert_eq!(rules.selected_prefix(&files), "*: ", "{other}");
            files.last_mut().unwrap().selected = false;
            assert_eq!(rules.selected_prefix(&files), "tools/DIP: ");
            files.pop();
        }
        files[1].selected = false;
        assert_eq!(rules.selected_prefix(&files), "*: ");
        files[1].selected = true;
        rules.scope_depth.insert("tools".into(), 1);
        assert_eq!(rules.selected_prefix(&files), "tools: ");
    }

    #[test]
    fn plugin_install_scope() {
        let rules = Rules::default();
        for (name, plugin, ric) in [
            ("SkyUI", "SkyUI_SE.esp", false),
            ("SkyUI MCM Helper", "MCMHelper.esp", true),
            ("Master", "Base.ESM", false),
            ("Light", "Patch.esl", false),
        ] {
            let mut files = vec![
                file("profiles/VoidRim/plugins.txt"),
                file("profiles/VoidRim/loadorder.txt"),
                file("profiles/VoidRim/modlist.txt"),
                file(&format!("mods/{name}/meta.ini")),
                file(&format!("mods/{name}/{plugin}")),
            ];
            if ric {
                files.push(file(&format!("plugins/data/remember_installation_choices/saves_v4/Skyrim_Special_Edition/{name}.json")));
            }
            assert_eq!(rules.selected_prefix(&files), format!("mods/{name}: "));
            files[4].selected = false;
            assert_eq!(rules.selected_prefix(&files), "*: ");
        }
        for extra in [
            "profiles/VoidRim/backup/plugins.txt",
            "profiles/VoidRim/skyrim.ini",
            "mods/B/B.esp",
        ] {
            assert_eq!(
                rules.selected_prefix(&[file("mods/A/A.esp"), file(extra)]),
                "*: "
            );
        }
        assert_eq!(
            rules.selected_prefix(&[
                file("mods/A/backup/A.esp"),
                file("profiles/Test/loadorder.txt")
            ]),
            "*: "
        );
    }

    #[test]
    fn unrelated_changes_keep_normal_scope() {
        let rules = Rules::default();
        let list = "profiles/VoidRim/modlist.txt";
        let ric =
            "plugins/data/remember_installation_choices/saves_v4/Skyrim_Special_Edition/Other.json";
        assert_eq!(rules.selected_prefix(&[file(list)]), "profiles/VoidRim: ");
        assert_eq!(rules.selected_prefix(&[file(ric)]), "plugins/data: ");
        for other in [
            ric,
            "profiles/VoidRim/plugins.txt",
            "profiles/Test/backup/modlist.txt",
            "mods/Other/meta.ini",
            "plugins/data/other/A.json",
        ] {
            assert_eq!(
                rules.selected_prefix(&[file("mods/A/meta.ini"), file(list), file(other)]),
                "*: "
            );
        }
    }

    #[test]
    fn scope() {
        let rules = Rules::default();
        for (path, expected) in [
            ("mods/CBBE/foo/bar.dds", "mods/CBBE: "),
            (
                "tools/xEdit/Edit Scripts/a.pas",
                "tools/xEdit/Edit Scripts: ",
            ),
            ("ModOrganizer.ini", "ModOrganizer.ini: "),
        ] {
            assert_eq!(rules.prefix([path].into_iter()), expected);
        }
        assert_eq!(rules.prefix(["mods/A/t", "mods/B/t"].into_iter()), "*: ");
    }
    #[test]
    fn split_and_merge() -> Result<()> {
        let (_tmp, r) = fixture();
        let dir = r.work_tree.join("mods/[test] 雪");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("meta.ini"), b"old\r\n")?;
        fs::write(dir.join("a.dds"), [0, 2, 3])?;
        fs::write(r.work_tree.join("other"), b"not selected")?;
        fs::write(r.work_tree.join("skip.log"), b"ignore")?;
        fs::write(r.directory.join("info/exclude"), "*.log\n")?;
        let mut files = r.scan()?;
        assert_eq!(files.len(), 3);
        for f in &mut files {
            f.selected = f.path.starts_with("mods/");
        }
        let id = r.commit("", &files, "mods/test: install\n\none\ntwo\n")?;
        assert_eq!(r.run(&["show", "HEAD:mods/[test] 雪/meta.ini"])?, "old\r\n");
        assert_eq!(
            r.run(&["log", "-1", "--format=%an %ae %cn %ce"])?.trim(),
            "Test Modder test@example.invalid Test Modder test@example.invalid"
        );
        assert_eq!(
            r.run(&["log", "-1", "--format=%B"])?.trim(),
            "mods/test: install\n\none\ntwo"
        );
        assert_eq!(r.scan()?.len(), 1);
        fs::remove_file(dir.join("a.dds"))?;
        fs::write(dir.join("meta.ini"), "new version")?;
        fs::write(dir.join("new.dds"), [0, 3])?;
        files = r.scan()?;
        for f in &mut files {
            f.selected = f.path.starts_with("mods/");
            let _ = r.preview(f)?;
        }
        r.commit(&id, &files, "mods/test: merge")?;
        assert_eq!(r.scan()?[0].path, "other");
        assert_eq!(
            r.run(&["ls-tree", "-r", "--name-only", "HEAD"])?
                .lines()
                .count(),
            2
        );
        Ok(())
    }
    #[test]
    fn refuse_drift_and_staged_files() -> Result<()> {
        let (_tmp, r) = fixture();
        let p = r.work_tree.join("file");
        fs::write(&p, "hello")?;
        let mut files = r.scan()?;
        files[0].selected = true;
        fs::write(&p, "changed")?;
        assert!(r.commit("", &files, "subject").is_err());
        r.run(&["add", "file"])?;
        assert!(r.scan().is_err());
        assert!(r.head()?.is_empty());
        Ok(())
    }
    #[test]
    fn failed_hook_leaves_index_untouched() -> Result<()> {
        let (_tmp, r) = fixture();
        let p = r.work_tree.join("file");
        fs::write(&p, "original")?;
        let mut files = r.scan()?;
        files[0].selected = true;
        let head = r.commit("", &files, "first")?;
        let hooks = r.directory.join("hooks");
        r.run(&["config", "core.hooksPath", hooks.to_str().unwrap()])?;
        fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755))?;
        }
        fs::write(&p, "edited")?;
        let mut files = r.scan()?;
        files[0].selected = true;
        let index = fs::read(r.directory.join("index"))?;
        assert!(r.commit(&head, &files, "reject").is_err());
        assert_eq!(r.head()?, head);
        assert_eq!(index, fs::read(r.directory.join("index"))?);
        assert_eq!(r.scan()?.len(), 1);
        Ok(())
    }
    #[test]
    fn pointer_uses_external_index() -> Result<()> {
        let (_tmp, mut r) = fixture();
        r.run(&["config", "--unset", "core.worktree"])?;
        let db = r.directory.clone();
        r.directory = r.work_tree.join(".git");
        fs::write(&r.directory, "gitdir: ../split.git\n")?;
        let path = r.work_tree.join("file");
        for data in ["first", "second"] {
            fs::write(&path, data)?;
            let mut files = r.scan()?;
            files[0].selected = true;
            r.commit(&r.head()?, &files, "file: update")?;
            assert!(r.scan()?.is_empty());
            assert!(db.join("index").is_file());
        }
        fs::write(db.join("index.lock"), "busy")?;
        assert!(r.scan().is_err());
        assert_eq!(fs::read_to_string(&r.directory)?, "gitdir: ../split.git\n");
        Ok(())
    }
}
