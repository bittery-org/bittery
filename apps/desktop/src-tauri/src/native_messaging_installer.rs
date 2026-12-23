//! Automatic Native Messaging Host Installer
//!
//! This module handles automatic installation of the native messaging host
//! manifest when the Tauri app is launched. No manual user setup required!

use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[cfg(target_os = "macos")]
const CHROME_MANIFEST_DIR: &str = "Library/Application Support/Google/Chrome/NativeMessagingHosts";
#[cfg(target_os = "macos")]
const EDGE_MANIFEST_DIR: &str = "Library/Application Support/Microsoft/Edge/NativeMessagingHosts";
#[cfg(target_os = "macos")]
const BRAVE_MANIFEST_DIR: &str =
    "Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts";

#[cfg(target_os = "linux")]
const CHROME_MANIFEST_DIR: &str = ".config/google-chrome/NativeMessagingHosts";
#[cfg(target_os = "linux")]
const EDGE_MANIFEST_DIR: &str = ".config/microsoft-edge/NativeMessagingHosts";
#[cfg(target_os = "linux")]
const BRAVE_MANIFEST_DIR: &str = ".config/BraveSoftware/Brave-Browser/NativeMessagingHosts";

#[cfg(target_os = "windows")]
const CHROME_REG_KEY: &str = r"Software\Google\Chrome\NativeMessagingHosts\com.bittery.desktop";
#[cfg(target_os = "windows")]
const EDGE_REG_KEY: &str = r"Software\Microsoft\Edge\NativeMessagingHosts\com.bittery.desktop";
#[cfg(target_os = "windows")]
const BRAVE_REG_KEY: &str =
    r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.bittery.desktop";

const MANIFEST_NAME: &str = "com.bittery.desktop.json";
const NATIVE_HOST_NAME: &str = "bittery-native-host";
const DEV_EXTENSION_ID: &str = "blnkglankmihhigfnediedhhighfajei";

pub fn allowed_extension_ids() -> Vec<String> {
    let mut ids = vec![DEV_EXTENSION_ID.to_string()];
    if let Some(prod_id) = option_env!("BITTERY_EXTENSION_ID") {
        if prod_id != DEV_EXTENSION_ID
            && !prod_id.is_empty()
            && prod_id != "YOUR_PRODUCTION_EXTENSION_ID_HERE"
        {
            ids.push(prod_id.to_string());
        }
    }
    ids
}

/// Browser launch origins use the same exact allowlist as the installed manifest.
#[allow(dead_code)]
pub fn allowed_extension_origins() -> Vec<String> {
    allowed_extension_ids()
        .into_iter()
        .map(|id| format!("chrome-extension://{id}/"))
        .collect()
}

#[allow(dead_code)]
pub fn allowed_origin_for_extension_id(extension_id: &str) -> Option<String> {
    allowed_extension_ids()
        .into_iter()
        .find(|id| id == extension_id)
        .map(|id| format!("chrome-extension://{id}/"))
}

/// Accept the browser origin with its optional trailing slash, never a path, query or payload ID.
#[allow(dead_code)]
pub fn extension_id_for_origin(origin: &str) -> Option<String> {
    let origin = origin.strip_suffix('/').unwrap_or(origin);
    let id = origin.strip_prefix("chrome-extension://")?;
    allowed_extension_ids()
        .into_iter()
        .find(|allowed| allowed == id)
}

#[allow(dead_code)]
pub fn is_allowed_extension_origin(origin: &str) -> bool {
    extension_id_for_origin(origin).is_some()
}

/// Install native messaging host manifest for all detected browsers
pub fn install_native_messaging_host(
    app_handle: &tauri::AppHandle,
) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("🔧 Installing native messaging host...");

    // Get path to the native host binary
    let native_host_path = get_native_host_path(app_handle)?;

    eprintln!("📍 Native host binary: {:?}", native_host_path);

    // Verify binary exists
    if !native_host_path.exists() {
        return Err(format!("Native host binary not found: {:?}", native_host_path).into());
    }

    // Install for each browser
    let mut installed_count = 0;

    if install_for_chrome(&native_host_path).is_ok() {
        eprintln!("✅ Installed for Chrome");
        installed_count += 1;
    }

    if install_for_edge(&native_host_path).is_ok() {
        eprintln!("✅ Installed for Edge");
        installed_count += 1;
    }

    if install_for_brave(&native_host_path).is_ok() {
        eprintln!("✅ Installed for Brave");
        installed_count += 1;
    }

    if installed_count > 0 {
        eprintln!(
            "🎉 Native messaging host installed for {} browser(s)",
            installed_count
        );
        Ok(())
    } else {
        Err("Failed to install native messaging host for any browser".into())
    }
}

/// Get the path to the native host binary bundled with the app
fn get_native_host_path(
    app_handle: &tauri::AppHandle,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(target_os = "windows")]
    let binary_name = format!("{}.exe", NATIVE_HOST_NAME);
    #[cfg(not(target_os = "windows"))]
    let binary_name = NATIVE_HOST_NAME.to_string();

    #[cfg(debug_assertions)]
    let preferred_profile = "debug";
    #[cfg(not(debug_assertions))]
    let preferred_profile = "release";

    #[cfg(debug_assertions)]
    let build_hint = "cargo build --bin bittery-native-host";
    #[cfg(not(debug_assertions))]
    let build_hint = "cargo build --release --bin bittery-native-host";

    // In development, prefer the current profile and do not silently fall back
    // to an older release binary. That can leave the browser manifest pointing
    // at a stale native host that no longer matches the running desktop app.
    if let Ok(current_dir) = std::env::current_dir() {
        let dev_paths = vec![
            current_dir
                .join("apps/desktop/src-tauri/target")
                .join(preferred_profile)
                .join(&binary_name),
            current_dir
                .join("src-tauri/target")
                .join(preferred_profile)
                .join(&binary_name),
            current_dir
                .join("target")
                .join(preferred_profile)
                .join(&binary_name),
        ];

        for path in dev_paths {
            if path.exists() {
                return Ok(path);
            }
        }
    }

    // Try bundled resources (production)
    let resource_path = app_handle.path().resource_dir()?;
    let native_host_path = resource_path.join(&binary_name);

    if native_host_path.exists() {
        return Ok(native_host_path);
    }

    Err(format!(
        "Native host binary '{}' not found for the '{}' profile. Build it first with: {}",
        binary_name, preferred_profile, build_hint
    )
    .into())
}

/// Create the manifest JSON content
///
/// Note: Chrome doesn't support wildcards in allowed_origins, but DOES support multiple IDs.
/// We include both dev (unpacked) and production (Chrome Web Store) extension IDs.
fn create_manifest_json(native_host_path: &Path) -> serde_json::Value {
    let allowed_origins = allowed_extension_ids()
        .into_iter()
        .map(|id| format!("chrome-extension://{}/", id))
        .collect::<Vec<_>>();

    json!({
        "name": "com.bittery.desktop",
        "description": "Bittery Desktop Native Messaging Host",
        "path": native_host_path.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": allowed_origins,
    })
}

#[cfg(not(target_os = "windows"))]
fn install_for_chrome(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let home = std::env::home_dir().ok_or("Could not get home directory")?;
    let manifest_dir = home.join(CHROME_MANIFEST_DIR);

    // Check if Chrome is installed
    if !manifest_dir.parent().map(|p| p.exists()).unwrap_or(false) {
        return Err("Chrome not installed".into());
    }

    fs::create_dir_all(&manifest_dir)?;

    let manifest_path = manifest_dir.join(MANIFEST_NAME);
    let manifest_json = create_manifest_json(native_host_path);

    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn install_for_edge(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let home = std::env::home_dir().ok_or("Could not get home directory")?;
    let manifest_dir = home.join(EDGE_MANIFEST_DIR);

    // Check if Edge is installed
    if !manifest_dir.parent().map(|p| p.exists()).unwrap_or(false) {
        return Err("Edge not installed".into());
    }

    fs::create_dir_all(&manifest_dir)?;

    let manifest_path = manifest_dir.join(MANIFEST_NAME);
    let manifest_json = create_manifest_json(native_host_path);

    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn install_for_brave(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let home = std::env::home_dir().ok_or("Could not get home directory")?;
    let manifest_dir = home.join(BRAVE_MANIFEST_DIR);

    // Check if Brave is installed
    if !manifest_dir.parent().map(|p| p.exists()).unwrap_or(false) {
        return Err("Brave not installed".into());
    }

    fs::create_dir_all(&manifest_dir)?;

    let manifest_path = manifest_dir.join(MANIFEST_NAME);
    let manifest_json = create_manifest_json(native_host_path);

    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn install_for_chrome(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use winreg::enums::*;
    use winreg::RegKey;

    // Create a temporary manifest file
    let temp_dir = std::env::temp_dir();
    let manifest_path = temp_dir.join("bittery-chrome-manifest.json");

    let manifest_json = create_manifest_json(native_host_path);
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    // Write to registry
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.create_subkey(CHROME_REG_KEY)?;
    key.0
        .set_value("", &manifest_path.to_string_lossy().to_string())?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn install_for_edge(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use winreg::enums::*;
    use winreg::RegKey;

    // Create a temporary manifest file
    let temp_dir = std::env::temp_dir();
    let manifest_path = temp_dir.join("bittery-edge-manifest.json");

    let manifest_json = create_manifest_json(native_host_path);
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    // Write to registry
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.create_subkey(EDGE_REG_KEY)?;
    key.0
        .set_value("", &manifest_path.to_string_lossy().to_string())?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn install_for_brave(native_host_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use winreg::enums::*;
    use winreg::RegKey;

    // Create a temporary manifest file
    let temp_dir = std::env::temp_dir();
    let manifest_path = temp_dir.join("bittery-brave-manifest.json");

    let manifest_json = create_manifest_json(native_host_path);
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest_json)?,
    )?;

    // Write to registry
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.create_subkey(BRAVE_REG_KEY)?;
    key.0
        .set_value("", &manifest_path.to_string_lossy().to_string())?;

    Ok(())
}

/// Check if native messaging host is already installed.
///
/// Only called from the release-build branch of the Tauri `setup` hook in
/// `lib.rs` (debug builds always reinstall), so it is dead code in debug
/// builds and in the `bittery-native-host` binary target.
#[allow(dead_code)]
pub fn is_installed() -> bool {
    #[cfg(not(target_os = "windows"))]
    {
        let home = match std::env::home_dir() {
            Some(h) => h,
            None => return false,
        };

        let chrome_path = home.join(CHROME_MANIFEST_DIR).join(MANIFEST_NAME);
        let edge_path = home.join(EDGE_MANIFEST_DIR).join(MANIFEST_NAME);
        let brave_path = home.join(BRAVE_MANIFEST_DIR).join(MANIFEST_NAME);

        chrome_path.exists() || edge_path.exists() || brave_path.exists()
    }

    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        hkcu.open_subkey(CHROME_REG_KEY).is_ok()
            || hkcu.open_subkey(EDGE_REG_KEY).is_ok()
            || hkcu.open_subkey(BRAVE_REG_KEY).is_ok()
    }
}

#[cfg(test)]
mod origin_tests {
    use super::{is_allowed_extension_origin, DEV_EXTENSION_ID};

    #[test]
    fn native_browser_origin_accepts_manifest_origin_and_rejects_payload_like_values() {
        assert!(is_allowed_extension_origin(&format!(
            "chrome-extension://{DEV_EXTENSION_ID}/"
        )));
        for origin in [
            DEV_EXTENSION_ID.to_owned(),
            format!("https://{DEV_EXTENSION_ID}/"),
            format!("chrome-extension://{DEV_EXTENSION_ID}/unexpected"),
            format!("chrome-extension://{DEV_EXTENSION_ID}//"),
            format!("chrome-extension://{DEV_EXTENSION_ID}/?origin=trusted"),
            format!("chrome-extension://{DEV_EXTENSION_ID}.attacker/"),
            "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/".to_owned(),
            String::new(),
        ] {
            assert!(!is_allowed_extension_origin(&origin));
        }
    }
}
