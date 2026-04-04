//! The main API client for Product Hunt.
//!
//! This is the primary public interface of `ph-cli-core`.  It handles:
//! - HTTP client lifecycle
//! - Token management (developer token)
//! - All high-level API operations (today, search, post)
//!
//! # Example
//! ```no_run
//! use ph_cli_core::Client;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut client = Client::new().await?;
//!     let posts = client.today(Some(15)).await?;
//!     for post in &posts {
//!         println!("{} - {}", post.name, post.tagline);
//!     }
//!     Ok(())
//! }
//! ```

use std::time::Duration;

use tracing::{debug, info, warn};

use crate::auth::AuthManager;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::graphql::{execute_query, parse_posts_response};
use crate::models::{Post, PostDetail, SearchResult, Token};

/// Product Hunt API client.
pub struct Client {
    config: Config,
    http: reqwest::Client,
    auth: AuthManager,
    /// OAuth token from auth flow (optional, dev token is primary).
    oauth_token: Option<Token>,
}

impl Client {
    /// Create a new client with default configuration.
    ///
    /// This loads config from `~/.config/ph-cli/config.toml` and checks
    /// for a developer token.
    pub async fn new() -> Result<Self> {
        let config = Config::load()?;
        Self::with_config(config).await
    }

    /// Create a client with a specific configuration.
    pub async fn with_config(config: Config) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.api.timeout_secs))
            .user_agent("ph-cli/0.1.0")
            .build()?;

        let auth = AuthManager::new(config.clone(), http.clone());

        Ok(Self {
            config,
            http,
            auth,
            oauth_token: None,
        })
    }

    // ─── Authentication ────────────────────────────────────────────────────

    /// Set the developer token directly and persist it to config.
    ///
    /// This is the fastest way to get started. Paste your token from
    /// https://www.producthunt.com/v2/oauth/applications
    pub fn set_developer_token(&mut self, token: &str) -> Result<()> {
        self.auth.set_developer_token(token)
    }

    /// Clear the stored token and remove from config.
    pub fn logout(&mut self) -> Result<()> {
        self.oauth_token = None;
        self.auth.clear_developer_token()
    }

    /// Check if the client is authenticated.
    pub fn is_authenticated(&self) -> bool {
        self.auth.developer_token().is_some()
            || self
                .oauth_token
                .as_ref()
                .map(|t| !t.is_expired())
                .unwrap_or(false)
    }

    /// Get the access token for API requests.
    ///
    /// Priority: OAuth token > Developer token from config.
    fn access_token(&self) -> Result<String> {
        // Check OAuth token first (has expiry tracking)
        if let Some(ref token) = self.oauth_token {
            if !token.is_expired() {
                return Ok(token.access_token.clone());
            }
            warn!("OAuth token expired");
        }

        // Fall back to developer token from config
        if let Some(token) = self.auth.developer_token() {
            return Ok(token);
        }

        Err(Error::NotAuthenticated)
    }

    // ─── API Operations ────────────────────────────────────────────────────

    /// Fetch today's top launches.
    pub async fn today(&mut self, limit: Option<usize>) -> Result<Vec<Post>> {
        let token = self.access_token()?;
        let first = limit.unwrap_or(self.config.display.limit);

        debug!("Fetching today's posts (limit={})", first);

        let data = execute_query(
            &self.http,
            self.config.graphql_url(),
            &token,
            "GetTodaysPosts",
            serde_json::json!({
                "first": first,
                "after": null,
            }),
        )
        .await?;

        let posts = parse_posts_response(&data)?;
        info!("Fetched {} posts", posts.len());
        Ok(posts)
    }

    /// Search across products and makers (client-side fuzzy matching).
    ///
    /// Since PH API doesn't expose a search endpoint, this fetches a batch
    /// of today's posts and filters them client-side using fuzzy matching.
    pub async fn search(&mut self, query: &str, limit: Option<usize>) -> Result<Vec<SearchResult>> {
        let first = limit.unwrap_or(self.config.display.limit);

        debug!("Searching for '{}' (limit={})", query, first);

        // Fetch posts for client-side search (PH API complexity cap limits batch size)
        let batch = 15usize;
        let posts = self.today(Some(batch)).await?;

        // Fuzzy match against post names, taglines, and maker names
        let query_lower = query.to_lowercase();
        let results: Vec<SearchResult> = posts
            .iter()
            .filter(|post| {
                post.name.to_lowercase().contains(&query_lower)
                    || post.tagline.to_lowercase().contains(&query_lower)
                    || post.makers.iter().any(|m| {
                        m.name.to_lowercase().contains(&query_lower)
                            || m.username.to_lowercase().contains(&query_lower)
                    })
                    || post.topics.iter().any(|t| {
                        t.name.to_lowercase().contains(&query_lower)
                            || t.slug.to_lowercase().contains(&query_lower)
                    })
            })
            .map(|post| SearchResult::Post(post.clone()))
            .take(first)
            .collect();

        info!("Found {} search results", results.len());
        Ok(results)
    }

    /// Get detailed information about a single post.
    /// Fetches all comments by paginating through the API.
    pub async fn post(&mut self, id: &str) -> Result<PostDetail> {
        let token = self.access_token()?;

        debug!("Fetching post detail for id={}", id);

        // First request: fetch post + first page of comments
        let mut data = execute_query(
            &self.http,
            self.config.graphql_url(),
            &token,
            "GetPost",
            serde_json::json!({
                "id": id,
                "commentAfter": null,
            }),
        )
        .await?;

        // Collect all comments across pages
        let mut all_comments = Vec::new();

        loop {
            let comments = crate::graphql::parse_comments_from_page(&data)?;
            all_comments.extend(comments);

            let page_info = data
                .get("post")
                .and_then(|p| p.get("comments"))
                .and_then(|c| c.get("pageInfo"));

            let has_next = page_info
                .and_then(|p| p.get("hasNextPage"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if !has_next {
                break;
            }

            let cursor = page_info
                .and_then(|p| p.get("endCursor"))
                .and_then(|v| v.as_str())
                .map(String::from);

            debug!("Fetching next page of comments, cursor={:?}", cursor);

            data = execute_query(
                &self.http,
                self.config.graphql_url(),
                &token,
                "GetPost",
                serde_json::json!({
                    "id": id,
                    "commentAfter": cursor,
                }),
            )
            .await?;
        }

        crate::graphql::parse_post_detail_with_comments(&data, all_comments)
    }

    /// Get the current configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Get the auth manager for advanced token operations.
    pub fn auth(&self) -> &AuthManager {
        &self.auth
    }
}
