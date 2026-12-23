//! Windows Firewall: lets other group members reach LoadShare. Adding the rule
//! needs administrator rights, so Windows shows its UAC prompt, at most once
//! per run until it's allowed.

use std::path::Path;

/// Makes sure Windows Firewall lets other computers connect to this app.
/// The UAC prompt can stay open a while, so call it before taking any lock.
/// It's best effort: if declined, members may still get through, and a
/// failed connection says what to change.
#[cfg(windows)]
pub fn allow_inbound() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static TRIED: AtomicBool = AtomicBool::new(false);
    if TRIED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let rule = rule_name(&exe);
    if !rule_exists(&rule) {
        add_rule(&rule, &exe);
    }
}

#[cfg(not(windows))]
pub fn allow_inbound() {}

/// One rule per copy of the app, named after its path so the name stays ASCII.
fn rule_name(exe: &Path) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(exe.to_string_lossy().to_lowercase().as_bytes());
    format!("RBX Tools Fast Send {:02x}{:02x}{:02x}{:02x}", digest[0], digest[1], digest[2], digest[3])
}

/// Windows' own netsh. A bare name could run a file of that name placed
/// beside this app instead, with administrator rights.
#[cfg(windows)]
fn netsh() -> std::path::PathBuf {
    crate::win32::system_folder().join("netsh.exe")
}

#[cfg(windows)]
fn rule_exists(rule: &str) -> bool {
    let mut command = std::process::Command::new(netsh());
    command.args(["advfirewall", "firewall", "show", "rule", &format!("name={rule}")]);
    crate::win32::hide_console(&mut command)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(windows)]
fn add_rule(rule: &str, exe: &Path) {
    use crate::win32::wide;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb = wide("runas");
    let file = wide(netsh());
    let parameters = wide(format!(
        "advfirewall firewall add rule name=\"{rule}\" dir=in action=allow protocol=TCP program=\"{}\" profile=any",
        exe.display()
    ));
    // SAFETY: SHELLEXECUTEINFOW is plain data; zero is a valid starting state.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: every string outlives the call; `info` is fully initialized.
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        return; // Declined at the UAC prompt.
    }
    // SAFETY: the process handle was returned open and is closed once here.
    unsafe {
        WaitForSingleObject(info.hProcess, 60_000);
        CloseHandle(info.hProcess);
    }
}
