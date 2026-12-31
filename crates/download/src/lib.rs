use anyhow::{Context, Result, ensure};
use std::{fs, path::Path, process::Command};
use typeless_engine::{Pack, REVISION};
pub fn fetch(root: &Path, p: Pack) -> Result<()> {
    fs::create_dir_all(root)?;
    let dest = root.join(p.file);
    if p.verify(&dest).is_ok() {
        eprintln!("Verified {}", p.file);
        return Ok(());
    }
    let part = dest.with_extension("gz.part");
    if part.exists() && part.metadata()?.len() >= p.size && p.verify(&part).is_err() {
        fs::remove_file(&part)?;
    }
    if p.verify(&part).is_err() {
        let url = format!(
            "https://huggingface.co/TelegramMessenger/TinyASR/resolve/{REVISION}/models/{}",
            p.file
        );
        eprintln!("Downloading {} ({} bytes). Ctrl+C pauses.", p.file, p.size);
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new(
                Path::new(&std::env::var_os("SystemRoot").context("Missing system path")?)
                    .join("System32/curl.exe"),
            );
            c.creation_flags(0x08000000);
            c
        };
        #[cfg(not(windows))]
        let mut command = Command::new("curl");
        let status = command
            .args([
                "-q",
                "--proto",
                "=https",
                "--fail",
                "--location",
                "--progress-bar",
                "--retry",
                "2",
                "--connect-timeout",
                "15",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(&part)
            .arg(url)
            .status()
            .context("Install curl to fetch packs")?;
        ensure!(
            status.success(),
            "Transfer interrupted. Rerun fetch to resume"
        );
    }
    if let Err(e) = p.verify(&part) {
        fs::remove_file(&part)?;
        return Err(e);
    }
    fs::rename(part, dest)?;
    Ok(())
}
