//! Authentication for Product Hunt.
//!
//! Developer Token - paste token from PH dashboard.
//! Covers all read operations. Instant setup, no browser needed.

use std::collections::HashMap;
use std::net::SocketAddr;

use chrono::{Duration, Utc};
use serde::Deserialize;
use tokio::sync::oneshot;
use tracing::{debug, info};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::models::Token;

/// OAuth endpoints for Product Hunt.
const AUTHORIZE_URL: &str = "https://www.producthunt.com/v2/oauth/authorize";
const TOKEN_URL: &str = "https://api.producthunt.com/v2/oauth/token";

/// Credentials needed for the full OAuth flow.
pub struct OAuthCredentials {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    state: String,
}

/// Manages authentication with Product Hunt.
pub struct AuthManager {
    config: Config,
    http: reqwest::Client,
}

impl AuthManager {
    /// Create a new auth manager.
    pub fn new(config: Config, http: reqwest::Client) -> Self {
        Self { config, http }
    }

    /// Get the developer token if configured.
    pub fn developer_token(&self) -> Option<String> {
        let token = self.config.auth.developer_token.clone()?;
        if token.is_empty() { None } else { Some(token) }
    }

    /// Set and persist the developer token.
    pub fn set_developer_token(&mut self, token: &str) -> Result<()> {
        self.config.set_developer_token(token)
    }

    /// Clear the developer token.
    pub fn clear_developer_token(&mut self) -> Result<()> {
        self.config.clear_developer_token()
    }

    /// Generate the authorization URL for the full OAuth flow.
    ///
    /// Returns the URL the user should visit and the credentials needed
    /// to exchange the code later.
    pub fn authorize_url(&self, port: u16) -> Result<(String, OAuthCredentials)> {
        let client_id = self.config.auth.client_id.clone().ok_or_else(|| {
            Error::Config(
                "client_id is not set. Add it to ~/.config/ph-cli/config.toml".to_string(),
            )
        })?;

        let client_secret = self.config.auth.client_secret.clone().ok_or_else(|| {
            Error::Config(
                "client_secret is not set. Add it to ~/.config/ph-cli/config.toml".to_string(),
            )
        })?;

        let state = generate_state();
        let redirect_uri = format!("http://localhost:{}/callback", port);

        let url = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&scope=public+private+write&state={}",
            AUTHORIZE_URL,
            client_id,
            urlencoding::encode(&redirect_uri),
            state,
        );

        let creds = OAuthCredentials {
            client_id,
            client_secret,
            redirect_uri,
            state,
        };

        Ok((url, creds))
    }

    /// Start a local HTTP server to catch the OAuth redirect and exchange the code.
    ///
    /// This blocks until the user completes authorization in their browser.
    pub async fn oauth_flow(&mut self) -> Result<Token> {
        let port = 8080u16;

        let (url, creds) = self.authorize_url(port)?;

        println!("\n1. Open this URL in your browser:");
        println!("   {}\n", url);
        println!("2. Authorize the application");
        println!("3. The browser will redirect back automatically\n");

        // Start local server to catch the redirect
        let (tx, rx) = oneshot::channel::<String>();
        let server_tx = tx;

        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
            Error::Config(format!(
                "Failed to bind to port {}. Is another process using it? {}",
                port, e
            ))
        })?;

        info!("OAuth callback server listening on {}", addr);

        // Spawn server task
        tokio::spawn(async move {
            if let Ok((stream, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                if let Ok(n) = stream.try_read(&mut buf) {
                    let request = String::from_utf8_lossy(&buf[..n]);

                    if let Some(code) = extract_code_from_request(&request) {
                        let response = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n\
                            <html><body><h1>Authentication successful!</h1>\
                            <p>You can close this tab and return to the terminal.</p></body></html>";
                        let _ = stream.try_write(response.as_bytes());
                        let _ = server_tx.send(code);
                    }
                }
            }
        });

        // Wait for the code
        let code = rx
            .await
            .map_err(|_| Error::Other("OAuth server closed unexpectedly".to_string()))?;

        debug!("Received authorization code");

        // Exchange code for token
        self.exchange_code(&code, &creds).await
    }

    /// Exchange an authorization code for an access token.
    async fn exchange_code(&mut self, code: &str, creds: &OAuthCredentials) -> Result<Token> {
        debug!("Exchanging authorization code for token");

        let params = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", creds.client_id.as_str()),
            ("client_secret", creds.client_secret.as_str()),
            ("redirect_uri", creds.redirect_uri.as_str()),
            ("state", creds.state.as_str()),
        ];

        let resp = self
            .http
            .post(TOKEN_URL)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .form(&params)
            .send()
            .await?;

        let status = resp.status();

        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            #[serde(default)]
            refresh_token: Option<String>,
            #[serde(default)]
            expires_in: Option<u64>,
            #[serde(default)]
            scope: Option<String>,
        }

        if status.is_success() {
            let body: TokenResponse = resp.json().await?;

            let expires_at = body
                .expires_in
                .map(|secs| Utc::now() + Duration::seconds(secs as i64));

            let scopes = body
                .scope
                .map(|s| s.split_whitespace().map(String::from).collect())
                .unwrap_or_default();

            let token = Token {
                access_token: body.access_token.clone(),
                refresh_token: body.refresh_token,
                expires_at,
                scopes,
            };

            // Save as developer token for future use
            self.config.set_developer_token(&body.access_token)?;

            return Ok(token);
        }

        let body = resp.text().await.unwrap_or_default();
        Err(Error::GraphQLError(format!(
            "Token exchange failed ({}): {}",
            status, body
        )))
    }
}

/// Extract the authorization code from an HTTP GET request.
fn extract_code_from_request(request: &str) -> Option<String> {
    let first_line = request.lines().next()?;
    let path = first_line.split_whitespace().nth(1)?;

    if !path.starts_with("/callback?") {
        return None;
    }

    let query = path.trim_start_matches("/callback?");
    let params: HashMap<_, _> = query
        .split('&')
        .filter_map(|pair| {
            let mut parts = pair.splitn(2, '=');
            Some((parts.next()?, parts.next()?))
        })
        .collect();

    params.get("code").map(|s| s.to_string())
}

/// Generate a random state string for CSRF protection.
fn generate_state() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{:x}", timestamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_code_from_valid_request() {
        let request =
            "GET /callback?code=abc123&state=xyz HTTP/1.1\r\nHost: localhost:8080\r\n\r\n";
        let code = extract_code_from_request(request);
        assert_eq!(code, Some("abc123".to_string()));
    }

    #[test]
    fn extract_code_from_invalid_path() {
        let request = "GET /other?code=abc123 HTTP/1.1\r\n\r\n";
        let code = extract_code_from_request(request);
        assert_eq!(code, None);
    }

    #[test]
    fn token_expiry_check() {
        let mut token = Token {
            access_token: "test".to_string(),
            refresh_token: None,
            expires_at: None,
            scopes: vec![],
        };
        assert!(!token.is_expired());

        token.expires_at = Some(Utc::now() - Duration::hours(1));
        assert!(token.is_expired());

        token.expires_at = Some(Utc::now() + Duration::hours(1));
        assert!(!token.is_expired());
    }
}
