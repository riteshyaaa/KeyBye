//! On Windows, run through scripts/check-insertion.ps1 in a dedicated session.
#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    use anyhow::ensure;
    use keybye_target as win;
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::GetWindowTextW};
    let _apt = win::Apartment::enter()?;
    let mut args = std::env::args_os().skip(1);
    let first = args.next().expect("Test HWND or --inspect");
    if first == "--inspect" {
        // Only check permissions and focus. Never fetch text or send keys.
        let target = win::Target::capture(win::foreground())?;
        std::thread::sleep(std::time::Duration::from_millis(300));
        target.validate()?;
        println!("Editable target verified");
        return Ok(());
    }
    let window = first.to_string_lossy().parse()?;
    let mut title = [0; 64];
    let n = unsafe { GetWindowTextW(HWND(window), &mut title) };
    ensure!(
        String::from_utf16_lossy(&title[..n as usize]) == "KeyBye insertion check",
        "Use the disposable test editor"
    );
    let target = win::Target::capture(window)?;
    println!("READY");
    let source = args.next();
    if let Some(wav) = source {
        let output = std::process::Command::new("target/release/keybye.exe")
            .args(["wav", "en"])
            .arg(wav)
            .output()?;
        ensure!(output.status.success(), "Speech fixture failed");
        let transcript = String::from_utf8(output.stdout)?;
        ensure!(
            transcript.to_lowercase().contains("meeting notes"),
            "Unexpected recognition result"
        );
        return target.insert(transcript.trim());
    }
    std::thread::sleep(std::time::Duration::from_millis(900));
    target.insert("KeyBye हिन्दी मराठी 🧭")
}

#[cfg(not(windows))]
fn main() -> anyhow::Result<()> {
    // Read-only by default. Never print the content or title of a target.
    let write = std::env::args().nth(1).as_deref() == Some("--insert");
    if write {
        eprintln!("Will insert a test phrase. Focus a disposable editor within 5 seconds.");
    } else {
        eprintln!("Focus the control to check within 5 seconds. No text will be sent.");
    }
    std::thread::sleep(std::time::Duration::from_secs(5));
    let field = keybye_target::Target::capture(keybye_target::foreground())?;
    std::thread::sleep(std::time::Duration::from_secs(1));
    field.validate()?;
    if write {
        field.insert("KeyBye हिन्दी मराठी 🧭")?;
    }
    println!("Target checks passed");
    Ok(())
}
