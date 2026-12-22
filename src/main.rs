mod git;
use anyhow::{Context, Result, ensure};
use std::{env, fs, path::PathBuf};
fn main() -> Result<()> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
        }
        for dll in ["usvfs_x64.dll", "usvfs_x86.dll"] {
            let name: Vec<_> = dll.encode_utf16().chain([0]).collect();
            ensure!(
                unsafe { GetModuleHandleW(name.as_ptr()) }.is_null(),
                "USVFS detected. Blacklist vrgit.exe in MO2."
            );
        }
    }
    let mut path = env::current_exe()?.with_extension("toml");
    let mut status = false;
    let mut args = env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--config") => path = PathBuf::from(args.next().context("Missing TOML path")?),
            Some("--status") => status = true,
            _ => anyhow::bail!("Usage: vrgit [--config PATH] [--status]"),
        }
    }
    let cfg: git::Config = toml::from_str(
        &fs::read_to_string(&path).with_context(|| format!("Read {}", path.display()))?,
    )?;
    cfg.git.check()?;
    let head = cfg.git.head()?;
    let files = cfg.git.scan()?;
    if status {
        println!("{} {head} | {} changes", cfg.git.branch, files.len());
        for f in files {
            println!("{} {}", f.kind, f.path)
        }
        return Ok(());
    }
    ui::run(cfg, head, files)
}
mod ui;
