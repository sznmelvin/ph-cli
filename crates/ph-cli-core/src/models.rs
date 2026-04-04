/// Domain models for Product Hunt entities.
///
/// These structs mirror the shape of Product Hunt GraphQL responses and are
/// used both by the library crate (for programmatic access) and the binary
/// crate (for TUI rendering).
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A Product Hunt post (product launch).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    /// Unique identifier.
    pub id: String,
    /// Product name.
    pub name: String,
    /// Short one-liner shown on the homepage.
    pub tagline: String,
    /// Longer description (may be HTML).
    pub description: Option<String>,
    /// Product Hunt discussion URL.
    pub url: String,
    /// Redirect URL to the actual product website.
    pub redirect_url: Option<String>,
    /// Number of upvotes.
    pub votes_count: i64,
    /// Number of comments.
    pub comments_count: i64,
    /// When the post was featured.
    pub featured_at: Option<DateTime<Utc>>,
    /// When the post was created.
    pub created_at: DateTime<Utc>,
    /// Thumbnail image.
    pub thumbnail: Option<Image>,
    /// URL to a screenshot of the product.
    pub screenshot_url: Option<String>,
    /// Media gallery URLs (screenshots, images).
    #[serde(default)]
    pub media_urls: Vec<String>,
    /// Topics the post belongs to.
    pub topics: Vec<Topic>,
    /// Makers / creators of the post.
    pub makers: Vec<User>,
    /// Product's own website URL.
    pub website: Option<String>,
}

/// A Product Hunt user (maker, hunter, commenter).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct User {
    /// Unique identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Username (handle).
    pub username: String,
    /// Short headline / bio line.
    pub headline: Option<String>,
    /// Profile URL on Product Hunt.
    pub profile_url: String,
    /// URL to the user's avatar image.
    pub image_url: Option<String>,
    /// Profile image URL (from PH API).
    pub profile_image: Option<String>,
    /// Twitter/X username.
    pub twitter_username: Option<String>,
    /// Personal website URL.
    pub website_url: Option<String>,
}

/// A topic / category on Product Hunt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    /// Unique identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// URL-friendly slug.
    pub slug: String,
}

/// An image associated with a post.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Image {
    /// Original / full-size URL.
    pub original: String,
    /// Thumbnail URL (smaller).
    pub thumbnail: Option<String>,
}

/// A comment on a post.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    /// Unique identifier.
    pub id: String,
    /// Comment body text (may contain HTML).
    pub body: String,
    /// When the comment was posted.
    pub created_at: DateTime<Utc>,
    /// Number of votes on this comment.
    pub votes: i64,
    /// The user who posted the comment.
    pub user: User,
    /// Nested replies.
    #[serde(default)]
    pub child_comments: Vec<Comment>,
}

/// Detailed view of a single post including comments.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostDetail {
    /// The post itself.
    #[serde(flatten)]
    pub post: Post,
    /// The hunter (user who submitted the post).
    #[serde(default)]
    pub hunter: Option<User>,
    /// Top-level comments (may contain nested replies).
    pub comments: Vec<Comment>,
}

/// A search result that can be either a post or a user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SearchResult {
    /// A product/post result.
    Post(Post),
    /// A user/maker result.
    User(User),
}

impl SearchResult {
    /// Return a display label for this result.
    pub fn label(&self) -> &str {
        match self {
            SearchResult::Post(p) => &p.name,
            SearchResult::User(u) => &u.name,
        }
    }

    /// Return a secondary label (tagline or username).
    pub fn sub_label(&self) -> &str {
        match self {
            SearchResult::Post(p) => &p.tagline,
            SearchResult::User(u) => &u.username,
        }
    }
}

/// OAuth token data stored after successful authentication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    /// The access token used for API requests.
    pub access_token: String,
    /// Refresh token for obtaining a new access token.
    pub refresh_token: Option<String>,
    /// When the access token expires (UTC).
    pub expires_at: Option<DateTime<Utc>>,
    /// Scopes granted to this token.
    pub scopes: Vec<String>,
}

impl Token {
    /// Check whether the token is expired.
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .map(|exp| Utc::now() >= exp)
            .unwrap_or(false)
    }
}
