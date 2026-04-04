/// Core error types for ph-cli-core.
///
/// All errors in this crate flow through this enum, which implements
/// [`std::error::Error`], [`std::fmt::Display`], and [`std::fmt::Debug`].
///
/// # Design Principles
/// - No `unwrap()` or `panic!()` in production paths
/// - Every variant carries enough context for actionable error messages
/// - Integrates with `color-eyre` for pretty backtraces in the binary crate
use std::time::Duration;

/// All errors that can occur in ph-cli-core.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Authentication is required but no token is available.
    #[error("Authentication required. Run `ph login` first.")]
    NotAuthenticated,

    /// The stored access token has expired and cannot be refreshed.
    #[error("Token expired. Please run `ph login` to re-authenticate.")]
    TokenExpired,

    /// The API responded with a rate-limit error.
    #[error("Rate limited. Retry after {0:?}")]
    RateLimited(Duration),

    /// A GraphQL error returned from the Product Hunt API.
    #[error("GraphQL error: {0}")]
    GraphQLError(String),

    /// An HTTP error from reqwest.
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),

    /// Failed to parse or load the configuration file.
    #[error("Config error: {0}")]
    Config(String),

    /// Failed to access the OS keyring.
    #[error("Keyring error: {0}")]
    Keyring(#[from] keyring::Error),

    /// A standard I/O error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// The requested resource was not found.
    #[error("Not found: {0}")]
    NotFound(String),

    /// Failed to serialize or deserialize JSON.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Failed to parse or load TOML configuration.
    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    /// A URL parsing error.
    #[error("URL error: {0}")]
    Url(#[from] url::ParseError),

    /// A generic error message for unexpected failures.
    #[error("Unexpected error: {0}")]
    Other(String),
}

impl Error {
    /// Returns the recommended exit code for this error when used in a CLI.
    ///
    /// # Exit Codes
    /// - `0` = Success (not an error)
    /// - `1` = General error
    /// - `2` = Authentication required
    /// - `3` = Rate limited
    /// - `4` = Network / HTTP error
    /// - `5` = Not found
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::NotAuthenticated | Error::TokenExpired => 2,
            Error::RateLimited(_) => 3,
            Error::HttpError(_) | Error::Io(_) => 4,
            Error::NotFound(_) => 5,
            _ => 1,
        }
    }
}

/// Result type alias using our [`Error`] type.
pub type Result<T> = std::result::Result<T, Error>;
