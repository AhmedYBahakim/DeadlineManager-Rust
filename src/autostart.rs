use std::env;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Deadline Manager";
const LEGACY_VALUE_NAME: &str = "DeadlineManager";

pub fn launch_command_string() -> Option<String> {
    let exe = env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

#[cfg(target_os = "windows")]
fn read_value(name: &str) -> Option<String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ).ok()?;
    key.get_value::<String, _>(name).ok()
}

#[cfg(not(target_os = "windows"))]
fn read_value(_name: &str) -> Option<String> {
    None
}

#[cfg(target_os = "windows")]
fn delete_value(name: &str) {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        let _ = key.delete_value(name);
    }
}

#[cfg(not(target_os = "windows"))]
fn delete_value(_name: &str) {}

pub fn is_enabled() -> bool {
    read_value(VALUE_NAME).is_some() || read_value(LEGACY_VALUE_NAME).is_some()
}

#[cfg(target_os = "windows")]
pub fn set_enabled(enabled: bool) -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let Some(cmd) = launch_command_string() else {
            return false;
        };
        let Ok((key, _)) = hkcu.create_subkey(RUN_KEY) else {
            return false;
        };
        if key.set_value(VALUE_NAME, &cmd).is_err() {
            return false;
        }
        delete_value(LEGACY_VALUE_NAME);
        true
    } else {
        delete_value(VALUE_NAME);
        delete_value(LEGACY_VALUE_NAME);
        true
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_enabled(_enabled: bool) -> bool {
    false
}

pub fn sync() {
    if !is_enabled() {
        return;
    }
    if let Some(expected) = launch_command_string() {
        if read_value(VALUE_NAME).as_deref() != Some(expected.as_str()) {
            let _ = set_enabled(true);
        }
    }
}
