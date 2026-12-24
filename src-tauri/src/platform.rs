use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemAccent {
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub source: String,
}

/// Parses a Windows DWM AccentColor REG_DWORD (`0xAABBGGRR`) into `(r, g, b)`.
pub fn parse_windows_accent_dword(output: &str) -> Option<(u8, u8, u8)> {
    let hex_token = output
        .split_whitespace()
        .find(|tok| tok.starts_with("0x") || tok.starts_with("0X"))?;
    let val = u32::from_str_radix(&hex_token[2..], 16).ok()?;
    let r = (val & 0xff) as u8;
    let g = ((val >> 8) & 0xff) as u8;
    let b = ((val >> 16) & 0xff) as u8;
    Some((r, g, b))
}

pub fn read_system_accent_color() -> SystemAccent {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("reg");
        cmd.args(["query", r"HKCU\SOFTWARE\Microsoft\Windows\DWM", "/v", "AccentColor"]);
        configure_background_process(&mut cmd);
        if let Ok(output) = cmd.output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                if let Some((r, g, b)) = parse_windows_accent_dword(&text) {
                    return SystemAccent {
                        hex: format!("#{r:02x}{g:02x}{b:02x}"),
                        r,
                        g,
                        b,
                        source: "windows-dwm".to_string(),
                    };
                }
            }
        }
    }

    SystemAccent {
        hex: "#0a84ff".to_string(),
        r: 10,
        g: 132,
        b: 255,
        source: "default".to_string(),
    }
}

/// Small OS adapter so Windows-specific APIs stay out of domain modules.
#[cfg(windows)]
pub fn configure_background_process(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn configure_background_process(_cmd: &mut Command) {}

pub fn sidecar_file_names() -> Vec<String> {
    let mut names = Vec::new();
    #[cfg(windows)]
    {
        names.push("tectonic.exe".to_string());
        names.push("tectonic-x86_64-pc-windows-msvc.exe".to_string());
        names.push("tectonic-aarch64-pc-windows-msvc.exe".to_string());
    }
    #[cfg(not(windows))]
    {
        names.push("tectonic".to_string());
        names.push("tectonic-x86_64-unknown-linux-gnu".to_string());
        names.push("tectonic-aarch64-apple-darwin".to_string());
        names.push("tectonic-x86_64-apple-darwin".to_string());
    }
    names
}

pub fn executable_name(stem: &str) -> String {
    #[cfg(windows)]
    {
        format!("{stem}.exe")
    }
    #[cfg(not(windows))]
    {
        stem.to_string()
    }
}

pub fn init_credential_store() -> Result<(), String> {
    #[cfg(windows)]
    {
        let store = windows_native_keyring_store::Store::new()
            .map_err(|err| format!("Could not initialize Windows Credential Manager: {err}"))?;
        let _ = keyring_core::set_default_store(store);
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn tectonic_cache_dir() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(std::path::PathBuf::from(base).join("TectonicProject"))
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        Some(
            std::path::PathBuf::from(home)
                .join("Library")
                .join("Caches")
                .join("Tectonic"),
        )
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
            return Some(std::path::PathBuf::from(xdg).join("Tectonic"));
        }
        let home = std::env::var_os("HOME")?;
        Some(
            std::path::PathBuf::from(home)
                .join(".cache")
                .join("Tectonic"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_windows_accent_dword;

    #[test]
    fn parses_dwm_abgr_accent_color_dword() {
        let out = "HKEY_CURRENT_USER\\SOFTWARE\\Microsoft\\Windows\\DWM\n    AccentColor    REG_DWORD    0xff810068\n";
        assert_eq!(parse_windows_accent_dword(out), Some((0x68, 0x00, 0x81)));
        assert_eq!(parse_windows_accent_dword("no hex here"), None);
    }
}
