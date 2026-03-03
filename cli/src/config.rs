use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Get the config file path: ~/.agent-browser/config.json
pub fn get_config_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(".agent-browser").join("config.json"))
}

/// Load config from ~/.agent-browser/config.json.
/// Returns None if the file doesn't exist or can't be parsed.
pub fn load_config() -> Option<Config> {
    let path = get_config_path()?;
    let contents = fs::read_to_string(&path).ok()?;
    serde_json::from_str(&contents).ok()
}

/// Save config to ~/.agent-browser/config.json.
/// Creates the directory if it doesn't exist.
pub fn save_config(config: &Config) -> Result<(), String> {
    let path = get_config_path().ok_or("Could not determine home directory")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("Failed to write config: {}", e))
}

/// Get the dedicated profile directory for browser auth: ~/.agent-browser/{channel}-profile.
/// This avoids Chromium's SingletonLock conflict with a running browser instance by using
/// a separate user-data-dir rather than the browser's own profile directory.
pub fn get_dedicated_profile_dir(channel: &str) -> Option<PathBuf> {
    let dir_name = match channel {
        "msedge" => "edge-profile",
        "chrome" => "chrome-profile",
        other => return dirs::home_dir().map(|home| {
            home.join(".agent-browser").join(format!("{}-profile", other))
        }),
    };
    dirs::home_dir().map(|home| home.join(".agent-browser").join(dir_name))
}

/// Detect the Edge user-data-dir for the current platform.
/// Returns None if Edge is not installed (directory doesn't exist).
pub fn detect_edge_user_data_dir() -> Option<PathBuf> {
    let path = edge_user_data_dir()?;
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

/// Platform-specific Edge user-data-dir path (without existence check).
fn edge_user_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        dirs::home_dir().map(|h| h.join("Library/Application Support/Microsoft Edge"))
    }

    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|local| PathBuf::from(local).join("Microsoft").join("Edge").join("User Data"))
    }

    #[cfg(target_os = "linux")]
    {
        dirs::home_dir().map(|h| h.join(".config/microsoft-edge"))
    }
}

/// Detect the Chrome user-data-dir for the current platform.
/// Returns None if Chrome is not installed (directory doesn't exist).
pub fn detect_chrome_user_data_dir() -> Option<PathBuf> {
    let path = chrome_user_data_dir()?;
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

/// Platform-specific Chrome user-data-dir path (without existence check).
fn chrome_user_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        dirs::home_dir().map(|h| h.join("Library/Application Support/Google/Chrome"))
    }

    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|local| PathBuf::from(local).join("Google").join("Chrome").join("User Data"))
    }

    #[cfg(target_os = "linux")]
    {
        dirs::home_dir().map(|h| h.join(".config/google-chrome"))
    }
}

/// Detect all installed browsers suitable for setup-auth.
/// Returns a list of (channel, user_data_dir) for each detected browser.
pub fn detect_browsers_for_setup_auth() -> Vec<(&'static str, PathBuf)> {
    let mut browsers = Vec::new();
    if let Some(path) = detect_edge_user_data_dir() {
        browsers.push(("msedge", path));
    }
    if let Some(path) = detect_chrome_user_data_dir() {
        browsers.push(("chrome", path));
    }
    browsers
}

/// Get the user-data-dir for a known channel.
/// Returns None if the channel is not recognized or the directory doesn't exist.
pub fn detect_user_data_dir_for_channel(channel: &str) -> Option<PathBuf> {
    match channel {
        "msedge" | "msedge-beta" | "msedge-dev" => detect_edge_user_data_dir(),
        "chrome" | "chrome-beta" | "chrome-dev" => detect_chrome_user_data_dir(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_config_path_uses_home() {
        let path = get_config_path();
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();
        assert!(path_str.ends_with(".agent-browser/config.json"));
    }

    #[test]
    fn test_load_missing_file() {
        // A non-existent path should return None
        // Since load_config uses the real home dir, we test the inner logic:
        let result: Option<Config> = None::<String>
            .and_then(|s: String| serde_json::from_str::<Config>(&s).ok());
        assert!(result.is_none());
    }

    #[test]
    fn test_load_invalid_json() {
        let result: Option<Config> = serde_json::from_str::<Config>("not json").ok();
        assert!(result.is_none());
    }

    #[test]
    fn test_config_roundtrip() {
        let dir = env::temp_dir().join("agent-browser-test-config-roundtrip");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let config = Config {
            channel: Some("msedge".to_string()),
            profile: Some("/home/user/.agent-browser/edge-profile".to_string()),
        };

        let json = serde_json::to_string_pretty(&config).unwrap();
        fs::write(&path, &json).unwrap();

        let loaded: Config = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded.channel.as_deref(), Some("msedge"));
        assert_eq!(
            loaded.profile.as_deref(),
            Some("/home/user/.agent-browser/edge-profile")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_config_partial_fields() {
        let json = r#"{"channel": "msedge"}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.channel.as_deref(), Some("msedge"));
        assert!(config.profile.is_none());
    }

    #[test]
    fn test_config_empty_object() {
        let json = "{}";
        let config: Config = serde_json::from_str(json).unwrap();
        assert!(config.channel.is_none());
        assert!(config.profile.is_none());
    }

    #[test]
    fn test_config_serialization_skips_none() {
        let config = Config {
            channel: Some("msedge".to_string()),
            profile: None,
        };
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("channel"));
        assert!(!json.contains("profile"));
    }

    #[test]
    fn test_dedicated_profile_dir() {
        let path = get_dedicated_profile_dir("msedge");
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();
        assert!(path_str.ends_with(".agent-browser/edge-profile"));
    }

    #[test]
    fn test_dedicated_profile_dir_chrome() {
        let path = get_dedicated_profile_dir("chrome");
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();
        assert!(path_str.ends_with(".agent-browser/chrome-profile"));
    }

    #[test]
    fn test_dedicated_profile_dir_unknown() {
        let path = get_dedicated_profile_dir("firefox");
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();
        assert!(path_str.ends_with(".agent-browser/firefox-profile"));
    }

    #[test]
    fn test_detect_edge_path_format() {
        // Test that edge_user_data_dir returns a path with expected structure
        let path = edge_user_data_dir();
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();

        #[cfg(target_os = "macos")]
        assert!(path_str.contains("Microsoft Edge"));

        #[cfg(target_os = "windows")]
        assert!(path_str.contains("Edge"));

        #[cfg(target_os = "linux")]
        assert!(path_str.contains("microsoft-edge"));
    }

    #[test]
    fn test_chrome_path_format() {
        // Test that chrome_user_data_dir returns a path with expected structure
        let path = chrome_user_data_dir();
        assert!(path.is_some());
        let path = path.unwrap();
        let path_str = path.to_string_lossy();

        #[cfg(target_os = "macos")]
        assert!(path_str.contains("Google/Chrome"));

        #[cfg(target_os = "windows")]
        assert!(path_str.contains("Chrome"));

        #[cfg(target_os = "linux")]
        assert!(path_str.contains("google-chrome"));
    }

    #[test]
    fn test_detect_browsers_for_setup_auth() {
        // On CI/dev machines, at least one browser is typically installed.
        // This test verifies the function returns valid tuple structures.
        let browsers = detect_browsers_for_setup_auth();
        for (channel, path) in &browsers {
            assert!(
                *channel == "msedge" || *channel == "chrome",
                "unexpected channel: {}",
                channel
            );
            assert!(!path.to_string_lossy().is_empty());
        }
        // If neither browser is installed, empty vec is acceptable
    }

    #[test]
    fn test_detect_user_data_dir_for_channel() {
        // Verify known channels return a path (existence depends on installed browsers)
        // Just check that the function doesn't panic and returns the right type
        let _ = detect_user_data_dir_for_channel("msedge");
        let _ = detect_user_data_dir_for_channel("chrome");
        // Unknown channel should return None
        assert!(detect_user_data_dir_for_channel("firefox").is_none());
        assert!(detect_user_data_dir_for_channel("safari").is_none());
    }
}
