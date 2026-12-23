use crate::git::{Config, File};
use anyhow::{Result, ensure};
use crossterm::{
    event::{self, Event, KeyCode as K, KeyEventKind, KeyModifiers as M},
    execute,
    terminal::*,
};
use ratatui::{prelude::*, widgets::*};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, IsTerminal},
    time::Duration,
};
use tui_textarea::TextArea;

#[derive(Default)]
struct Row {
    path: String,
    depth: usize,
    dir: bool,
    ids: Vec<usize>,
    counts: [usize; 3],
    n: usize,
}
fn tree(files: &[File], filter: &str, closed: &BTreeSet<String>) -> Vec<Row> {
    let mut rows = BTreeMap::new();
    let needle = filter.to_lowercase();
    for (i, f) in files.iter().enumerate() {
        if !f.path.to_lowercase().contains(&needle) {
            continue;
        }
        let parts = f.path.split('/').collect::<Vec<_>>();
        for d in 0..parts.len() {
            let key = &parts[..=d];
            let r = rows.entry(key.to_vec()).or_insert_with(|| Row {
                path: key.join("/"),
                depth: d,
                dir: d + 1 < parts.len(),
                ..Default::default()
            });
            r.ids.push(i);
            r.n += usize::from(f.selected);
            r.counts[match f.kind {
                'A' => 0,
                'D' => 2,
                _ => 1,
            }] += 1;
            if filter.is_empty() && closed.contains(&r.path) {
                break;
            }
        }
    }
    rows.into_values().collect()
}
fn label(r: &Row, closed: &BTreeSet<String>, filtered: bool) -> String {
    let mark = if r.n == 0 {
        " "
    } else if r.n == r.ids.len() {
        "x"
    } else {
        "-"
    };
    let arrow = if !r.dir {
        " "
    } else if !filtered && closed.contains(&r.path) {
        ">"
    } else {
        "v"
    };
    let counts = ["+", "~", "-"]
        .iter()
        .zip(r.counts)
        .filter(|(_, n)| *n > 0)
        .map(|(s, n)| format!("{s}{n}"))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{}[{mark}] {arrow} {}  {counts}",
        "  ".repeat(r.depth),
        r.path.rsplit('/').next().unwrap()
    )
}
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}
fn field(title: &str, active: bool) -> Block<'_> {
    Block::bordered()
        .title(title)
        .border_style(Style::default().fg(if active {
            Color::LightCyan
        } else {
            Color::DarkGray
        }))
}
pub fn run(cfg: Config, head: String, files: Vec<File>) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Interactive terminal required or use --status"
    );
    enable_raw_mode()?;
    let _restore = Restore;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    session(&mut term, cfg, head, files, event::read)
}
fn session(
    term: &mut Terminal<impl Backend>,
    cfg: Config,
    mut head: String,
    mut files: Vec<File>,
    mut read: impl FnMut() -> io::Result<Event>,
) -> Result<()> {
    cfg.git.mark_nexus_timestamps(&mut files);
    let mut closed = BTreeSet::new();
    let mut state = ListState::default();
    let mut pos = 0usize;
    let mut focus = 0;
    let mut subject = TextArea::default();
    let mut body = TextArea::default();
    let mut auto = true;
    let mut filter = String::new();
    let mut notice = String::new();
    let mut preview: Option<String> = None;
    let mut scroll = 0u16;
    let mut rows = tree(&files, &filter, &closed);
    let mut count = 0;
    loop {
        pos = pos.min(rows.len().saturating_sub(1));
        state.select(Some(pos));
        let info = format!(
            " vrgit  {}  {}   {count}/{} selected   /{}  {}",
            cfg.git.branch,
            head.get(..8).unwrap_or("unborn"),
            files.len(),
            filter,
            notice
        );
        term.draw(|f|{
 let [bar,mid,sub,msg,help]=Layout::vertical([Constraint::Length(2),Constraint::Min(3),Constraint::Length(3),Constraint::Length(6),Constraint::Length(2)]).areas(f.area());
 f.render_widget(Paragraph::new(info).fg(Color::LightCyan).wrap(Wrap{trim:false}),bar);
 if let Some(diff)=&preview{
 f.render_widget(Paragraph::new(diff.as_str()).block(field(" Preview | Esc close ",true)).scroll((scroll,0)).wrap(Wrap{trim:false}),mid);
 }else{
 let items=rows.iter().map(|r|ListItem::new(label(r,&closed,!filter.is_empty())).fg(if r.n>0{Color::LightGreen}else{Color::White}));
 let title=if files.is_empty(){" Clean "}else if rows.is_empty(){" No matches "}else{" Changes "};
 f.render_stateful_widget(List::new(items).block(field(title,focus==0||focus==3)).highlight_style(Style::default().bg(Color::DarkGray).bold()),mid,&mut state);
 }
 subject.set_block(field(" Subject ",focus==1));body.set_block(field(" Body ",focus==2));
 f.render_widget(&subject,sub);f.render_widget(&body,msg);
 let hint=if preview.is_some(){"j/k scroll   PgUp/PgDn   Esc close"}else{match focus{
 0=>"Space toggle   a all visible   h/l collapse/expand   / filter   d diff   r refresh   q quit\nTab edit   Ctrl+S commit   Esc clear filter",
 3=>"Type to filter   Enter accept   Esc clear",
 _=>"Tab next   Esc tree   Ctrl+S commit"}};
 f.render_widget(Paragraph::new(hint),help);
 })?;
        let Event::Key(key) = read()? else { continue };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let k = key.code;
        if preview.is_some() {
            match k {
                K::Esc | K::Char('q' | 'd') => preview = None,
                K::Down | K::Char('j') => scroll = scroll.saturating_add(1),
                K::Up | K::Char('k') => scroll = scroll.saturating_sub(1),
                K::PageDown => scroll = scroll.saturating_add(15),
                K::PageUp => scroll = scroll.saturating_sub(15),
                _ => {}
            }
            continue;
        }
        notice.clear();
        let mut refresh = false;
        if focus == 3 {
            match k {
                K::Esc => {
                    filter.clear();
                    focus = 0
                }
                K::Enter => focus = 0,
                K::Backspace => {
                    filter.pop();
                }
                K::Char(c) => filter.push(c),
                _ => {}
            }
            pos = 0;
        } else if k == K::Char('s') && key.modifiers.contains(M::CONTROL) {
            if subject.lines().len() != 1 {
                notice = "Subject must be one line".into();
                continue;
            }
            let title = subject.lines()[0].trim();
            if count == 0 || title.is_empty() || title.ends_with(':') {
                notice = "Select changes and complete the subject".into();
                continue;
            }
            let message = format!("{title}\n\n{}", body.lines().join("\n"))
                .trim_end()
                .to_owned()
                + "\n";
            let repo = cfg.git.clone();
            let snapshot = files.clone();
            let base = head.clone();
            let task = std::thread::spawn(move || repo.commit(&base, &snapshot, &message));
            let mut tick = 0;
            while !task.is_finished() {
                let spin = ["|", "/", "-", "\\"][tick % 4];
                tick += 1;
                let _ = term.draw(|f| {
                    f.render_widget(
                        Paragraph::new(format!(
                            " {spin} Validating and committing {count} files... {}s",
                            tick / 10
                        )),
                        f.area(),
                    )
                });
                std::thread::sleep(Duration::from_millis(100));
            }
            match task
                .join()
                .map_err(|_| anyhow::anyhow!("Commit worker failed"))?
            {
                Ok(id) => {
                    notice = format!("Committed {}", &id[..8]);
                    refresh = true;
                    focus = 0;
                    auto = true;
                    body = TextArea::default();
                    filter.clear();
                    pos = 0;
                }
                Err(e) => {
                    preview = Some(format!("{e:#}"));
                    scroll = 0;
                    continue;
                }
            }
        } else if k == K::Tab {
            focus = (focus + 1) % 3;
            continue;
        } else if k == K::Esc {
            if focus == 0 {
                filter.clear()
            }
            focus = 0;
        } else if focus == 1 {
            if k == K::Enter {
                focus = 2;
            } else {
                let before = subject.lines()[0].clone();
                subject.input(key);
                if before != subject.lines()[0] {
                    auto = subject.lines()[0].is_empty();
                }
            }
            continue;
        } else if focus == 2 {
            body.input(key);
            continue;
        } else {
            let cur = rows.get(pos);
            match k {
                K::Char('q') => break,
                K::Char('/') => {
                    focus = 3;
                    continue;
                }
                K::Char('r') => refresh = true,
                K::Char('j') | K::Down => {
                    pos += 1;
                    continue;
                }
                K::Char('k') | K::Up => {
                    pos = pos.saturating_sub(1);
                    continue;
                }
                K::PageDown => {
                    pos += 15;
                    continue;
                }
                K::PageUp => {
                    pos = pos.saturating_sub(15);
                    continue;
                }
                K::Home => {
                    pos = 0;
                    continue;
                }
                K::End => {
                    pos = rows.len();
                    continue;
                }
                K::Char('a') => {
                    let visible = rows.iter().filter(|r| r.depth == 0);
                    let on = visible.clone().any(|r| r.n < r.ids.len());
                    for i in visible.flat_map(|r| &r.ids) {
                        files[*i].selected = on;
                    }
                }
                _ if cur.is_none() => continue,
                K::Char(' ') => {
                    let r = cur.unwrap();
                    for i in &r.ids {
                        files[*i].selected = r.n != r.ids.len();
                    }
                }
                K::Char('h') | K::Left => {
                    let r = cur.unwrap();
                    if (!r.dir || !closed.insert(r.path.clone())) && r.depth > 0 {
                        pos = rows[..pos]
                            .iter()
                            .rposition(|p| p.depth < r.depth)
                            .unwrap_or(0);
                    }
                }
                K::Char('l') | K::Right | K::Enter => {
                    let r = cur.unwrap();
                    if r.dir && !closed.remove(&r.path) {
                        pos += 1
                    }
                }
                K::Char('d') => {
                    let r = cur.unwrap();
                    if !r.dir {
                        preview = Some(
                            cfg.git
                                .preview(&files[r.ids[0]])
                                .unwrap_or_else(|e| e.to_string()),
                        );
                        scroll = 0;
                    }
                    continue;
                }
                _ => continue,
            }
        }
        if refresh {
            head = cfg.git.head()?;
            files = cfg.git.scan()?;
            cfg.git.mark_nexus_timestamps(&mut files);
        }
        rows = tree(&files, &filter, &closed);
        count = files.iter().filter(|f| f.selected).count();
        if auto {
            let prefix = cfg.commit.selected_prefix(&files);
            subject = TextArea::new(vec![prefix]);
            subject.move_cursor(tui_textarea::CursorMove::End);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEvent;
    use std::{fs, process::Command};
    #[test]
    fn interactive_checkpoint() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let work = tmp.path().join("work");
        fs::create_dir(&work)?;
        let mut cfg: Config = toml::from_str(include_str!("../vrgit.example.toml"))?;
        let repo = &mut cfg.git;
        repo.directory = work.join(".git");
        repo.work_tree = work.clone();
        repo.executable = None;
        repo.name = "Fixture".into();
        repo.email = "fixture@example.invalid".into();
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .current_dir(&work)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap()
        };
        git(&["init", "-b", "main"]);
        let dir = work.join("profiles/Test");
        fs::create_dir_all(&dir)?;
        let file = dir.join("modlist.txt");
        if let Some(p) = std::env::var_os("VRGIT_TEST_MODLIST") {
            fs::copy(p, &file)?;
        } else {
            fs::write(&file, "+Example")?;
        }
        fs::write(dir.join("leave.txt"), "no")?;
        let files = repo.scan()?;
        let mut term = Terminal::new(ratatui::backend::TestBackend::new(100, 28))?;
        let mut keys = vec![];
        let mut key = |code| keys.push(KeyEvent::new(code, M::NONE));
        for c in "/modlist".chars() {
            key(K::Char(c))
        }
        for code in [
            K::Enter,
            K::Down,
            K::Down,
            K::Char('d'),
            K::Esc,
            K::Char(' '),
            K::Tab,
        ] {
            key(code)
        }
        for c in "enable".chars() {
            key(K::Char(c))
        }
        key(K::Enter);
        key(K::Char('a'));
        key(K::Enter);
        key(K::Char('b'));
        keys.push(KeyEvent::new(K::Char('s'), M::CONTROL));
        keys.push(KeyEvent::new(K::Char('q'), M::NONE));
        let mut keys = keys.into_iter();
        session(&mut term, cfg, String::new(), files, || {
            Ok(Event::Key(keys.next().unwrap()))
        })?;
        assert_eq!(
            git(&["log", "-1", "--format=%B"]).trim(),
            "profiles/Test: enable\n\na\nb"
        );
        assert_eq!(git(&["ls-files"]).trim(), "profiles/Test/modlist.txt");
        assert_eq!(
            git(&["status", "--porcelain"]).trim(),
            "?? profiles/Test/leave.txt"
        );
        Ok(())
    }
}
