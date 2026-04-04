//! Configuration management for ph-cli.
//!
//! Config is stored in `~/.config/ph-cli/config.toml` and loaded on every
//! client instantiation.  The file is created with sensible defaults if it
//! does not exist.
//!
//! # Example config
//! ```toml
//! [auth]
//! developer_token = "your_token_from_ph_dashboard"
//!
//! [display]
//! theme = "dark"
//! limit = 15
//!
//! [api]
//! timeout_secs = 10
//! retry_attempts = 3
//! ```

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Default values
const DEFAULT_LIMIT: usize = 15;
const DEFAULT_TIMEOUT_SECS: u64 = 10;
const DEFAULT_RETRY_ATTEMPTS: u32 = 3;
const DEFAULT_THEME: &str = "dark";
const GRAPHQL_URL: &str = "https://api.producthunt.com/v2/api/graphql";

/// Top-level configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    /// Authentication settings.
    #[serde(default)]
    pub auth: AuthConfig,

    /// Display / TUI settings.
    #[serde(default)]
    pub display: DisplayConfig,

    /// API settings.
    #[serde(default)]
    pub api: ApiConfig,
}

impl Config {
    /// Load configuration from the default config path.
    ///
    /// Returns a default config if the file does not exist.
    pub fn load() -> Result<Self> {
        let path = Self::config_path();

        if !path.exists() {
            let config = Self::default();
            config.save()?;
            return Ok(config);
        }

        let content = std::fs::read_to_string(&path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    /// Save the configuration to the default config path.
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(self).map_err(|e| Error::Config(e.to_string()))?;
        std::fs::write(&path, content)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path)?.permissions();
            perms.set_mode(0o600);
            std::fs::set_permissions(&path, perms)?;
        }

        Ok(())
    }

    /// Return the path to the config file.
    pub fn config_path() -> PathBuf {
        let mut path = config_dir();
        path.push("ph-cli");
        path.push("config.toml");
        path
    }

    /// Return the GraphQL API endpoint URL.
    pub fn graphql_url(&self) -> &str {
        GRAPHQL_URL
    }

    /// Check if a developer token is configured.
    pub fn has_developer_token(&self) -> bool {
        self.auth.developer_token.is_some()
            && !self.auth.developer_token.as_ref().unwrap().is_empty()
    }

    /// Set the developer token and save config.
    pub fn set_developer_token(&mut self, token: &str) -> Result<()> {
        self.auth.developer_token = Some(token.to_string());
        self.save()
    }

    /// Clear the developer token and save config.
    pub fn clear_developer_token(&mut self) -> Result<()> {
        self.auth.developer_token = None;
        self.save()
    }
}

/// Authentication-related configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthConfig {
    /// Developer token from the PH dashboard (primary auth method).
    /// Get yours at https://www.producthunt.com/v2/oauth/applications
    pub developer_token: Option<String>,

    /// OAuth client ID.
    pub client_id: Option<String>,

    /// OAuth client secret.
    pub client_secret: Option<String>,
}

/// Display / TUI settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayConfig {
    /// Color theme: "dark" or "light".
    #[serde(default = "default_theme")]
    pub theme: String,

    /// Default number of items to fetch.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_theme() -> String {
    "dark".to_string()
}

fn default_limit() -> usize {
    15
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            theme: DEFAULT_THEME.to_string(),
            limit: DEFAULT_LIMIT,
        }
    }
}

/// API client settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    /// Request timeout in seconds.
    pub timeout_secs: u64,

    /// Number of retry attempts on transient failures.
    pub retry_attempts: u32,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            retry_attempts: DEFAULT_RETRY_ATTEMPTS,
        }
    }
}

/// Return the platform-specific config directory.
fn config_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| {
            let mut p = std::env::current_dir().unwrap_or_default();
            p.push(".config");
            p
        })
}

/// Return the path to the token storage file (legacy, kept for backwards compat).
pub fn token_path() -> PathBuf {
    let mut path = config_dir();
    path.push("ph-cli");
    path.push("token.toml");
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_serializes() {
        let config = Config::default();
        let toml_str = toml::to_string_pretty(&config).expect("serialize");
        assert!(toml_str.contains("[auth]"));
        assert!(toml_str.contains("[display]"));
        assert!(toml_str.contains("[api]"));
    }

    #[test]
    fn default_config_deserializes() {
        let input = r#"
[display]
theme = "light"
limit = 5

[api]
timeout_secs = 30
retry_attempts = 1
"#;
        let config: Config = toml::from_str(input).expect("deserialize");
        assert_eq!(config.display.theme, "light");
        assert_eq!(config.display.limit, 5);
        assert_eq!(config.api.timeout_secs, 30);
        assert_eq!(config.api.retry_attempts, 1);
    }

    #[test]
    fn developer_token_config() {
        let input = r#"
[auth]
developer_token = "test_token_123"

[display]
limit = 10

[api]
timeout_secs = 5
retry_attempts = 2
"#;
        let config: Config = toml::from_str(input).expect("deserialize");
        assert!(config.has_developer_token());
        assert_eq!(
            config.auth.developer_token.as_deref(),
            Some("test_token_123")
        );
    }
}
