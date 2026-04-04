//! # ph-cli-core
//!
//! Core library for the Product Hunt CLI tool.  Provides a type-safe,
//! async API client that can be used both by the `ph` binary and by
//! external programs / LLM agents.
//!
//! # Quick Start
//!
//! ```no_run
//! use ph_cli_core::Client;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut client = Client::new().await?;
//!
//!     // Fetch today's top launches
//!     let posts = client.today(Some(10)).await?;
//!     for post in &posts {
//!         println!("{} = {} ({} votes)", post.name, post.tagline, post.votes_count);
//!     }
//!
//!     // Search for products
//!     let results = client.search("AI", Some(5)).await?;
//!     for result in &results {
//!         println!("{}: {}", result.label(), result.sub_label());
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! # Authentication
//!
//! Before making API calls, the user must authenticate:
//!
//! ```no_run
//! use ph_cli_core::Client;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut client = Client::new().await?;
//!
//!     // Set developer token directly (from PH dashboard)
//!     client.set_developer_token("your_token_here")?;
//!
//!     println!("Authenticated!");
//!     Ok(())
//! }
//! ```
//!
//! # Configuration
//!
//! Config is stored in `~/.config/ph-cli/config.toml`.  See [`Config`]
//! for the full schema.

pub mod auth;
pub mod client;
pub mod config;
pub mod error;
pub mod graphql;
pub mod models;

// Re-export the most commonly used types at the crate root
pub use client::Client;
pub use config::Config;
pub use error::{Error, Result};
pub use models::{Comment, Image, Post, PostDetail, SearchResult, Token, Topic, User};
