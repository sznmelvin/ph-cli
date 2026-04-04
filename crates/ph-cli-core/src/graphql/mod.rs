//! GraphQL query execution and response mapping.
//!
//! This module uses raw JSON queries instead of code generation,
//! which is more flexible and avoids schema drift issues.
//!
//! All queries are defined in `queries.graphql` and executed
//! via the [`execute_query`] function.

use tracing::debug;

use crate::error::{Error, Result};
use crate::models::{
    Comment, Image, Post, PostDetail, SearchResult as DomainSearchResult, Topic, User,
};

/// Execute a named GraphQL query and return the raw JSON data payload.
pub async fn execute_query(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    query_name: &str,
    variables: serde_json::Value,
) -> Result<serde_json::Value> {
    let query = extract_query(query_name)?;

    let body = serde_json::json!({
        "query": query,
        "variables": variables,
    });

    debug!("Executing GraphQL query: {}", query_name);

    let resp = http
        .post(url)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", token))
        .json(&body)
        .send()
        .await?;

    let status = resp.status();
    let json: serde_json::Value = resp.json().await?;

    if let Some(errors) = json.get("errors") {
        return Err(Error::GraphQLError(errors.to_string()));
    }

    if !status.is_success() {
        return Err(Error::GraphQLError(format!(
            "HTTP {}: {}",
            status,
            json.get("message")
                .map(|m| m.to_string())
                .unwrap_or_default()
        )));
    }

    Ok(json.get("data").cloned().unwrap_or(json))
}

/// Extract a single query string from the bundled queries.graphql file.
fn extract_query(name: &str) -> Result<String> {
    let content = include_str!("queries.graphql");
    let prefix =
        if name.starts_with("Create") || name.starts_with("Remove") || name.starts_with("Delete") {
            "mutation"
        } else {
            "query"
        };

    let pattern = format!("{} {}", prefix, name);
    let start = content
        .find(&pattern)
        .ok_or_else(|| Error::Other(format!("Query '{}' not found", name)))?;

    let rest = &content[start..];
    let end = rest[1..]
        .find(&format!("\n{}", prefix))
        .map(|i| start + 1 + i)
        .unwrap_or(content.len());

    Ok(content[start..end].trim().to_string())
}

/// Parse a list of posts from the "today" query response.
pub fn parse_posts_response(data: &serde_json::Value) -> Result<Vec<Post>> {
    let edges = data
        .get("posts")
        .and_then(|p| p.get("edges"))
        .and_then(|e| e.as_array())
        .ok_or_else(|| Error::GraphQLError("No posts found in response".to_string()))?;

    edges
        .iter()
        .filter_map(|edge| edge.get("node"))
        .map(parse_post_node)
        .collect()
}

/// Parse a single post from a post detail query response.
pub fn parse_post_response(data: &serde_json::Value) -> Result<Post> {
    let node = data
        .get("post")
        .ok_or_else(|| Error::NotFound("Post not found in response".to_string()))?;

    parse_post_node(node)
}

/// Parse comments from a single GetPost response page.
pub fn parse_comments_from_page(data: &serde_json::Value) -> Result<Vec<Comment>> {
    let edges = data
        .get("post")
        .and_then(|p| p.get("comments"))
        .and_then(|c| c.get("edges"))
        .and_then(|e| e.as_array())
        .ok_or_else(|| Error::GraphQLError("No comments found in response".to_string()))?;

    Ok(edges
        .iter()
        .filter_map(|edge| edge.get("node"))
        .map(parse_comment_node)
        .collect())
}

/// Parse a single comment node including its nested replies.
fn parse_comment_node(node: &serde_json::Value) -> Comment {
    let child_comments = node
        .get("replies")
        .and_then(|r| r.get("edges"))
        .and_then(|e| e.as_array())
        .map(|edges| {
            edges
                .iter()
                .filter_map(|edge| edge.get("node"))
                .map(parse_reply_node)
                .collect()
        })
        .unwrap_or_default();

    Comment {
        id: str_field(node, "id"),
        body: str_field(node, "body"),
        created_at: parse_date(node, "createdAt"),
        votes: int_field(node, "votesCount"),
        user: node
            .get("user")
            .map(parse_user_node_with_profile_image)
            .unwrap_or_default(),
        child_comments,
    }
}

/// Parse a reply node (leaf level = no further replies queried).
fn parse_reply_node(node: &serde_json::Value) -> Comment {
    Comment {
        id: str_field(node, "id"),
        body: str_field(node, "body"),
        created_at: parse_date(node, "createdAt"),
        votes: int_field(node, "votesCount"),
        user: node
            .get("user")
            .map(parse_user_node_with_profile_image)
            .unwrap_or_default(),
        child_comments: vec![],
    }
}

/// Parse a PostDetail from the data payload with pre-collected comments.
pub fn parse_post_detail_with_comments(
    data: &serde_json::Value,
    comments: Vec<Comment>,
) -> Result<PostDetail> {
    let post_node = data
        .get("post")
        .ok_or_else(|| Error::NotFound("Post not found in response".to_string()))?;

    let post = parse_post_node(post_node)?;
    let hunter = post_node
        .get("user")
        .map(parse_user_node_with_profile_image);

    Ok(PostDetail {
        post,
        comments,
        hunter,
    })
}

/// Parse a post detail (post + comments) from a GetPost response.
pub fn parse_post_detail(data: &serde_json::Value) -> Result<PostDetail> {
    let post_node = data
        .get("post")
        .ok_or_else(|| Error::NotFound("Post not found in response".to_string()))?;

    let post = parse_post_node(post_node)?;

    // Parse hunter (user who submitted the post)
    let hunter = post_node
        .get("user")
        .map(parse_user_node_with_profile_image);

    // Parse comments
    let comments = parse_comments_from_page(data).unwrap_or_default();

    Ok(PostDetail {
        post,
        comments,
        hunter,
    })
}

/// Parse search results. PH API doesn't have a search endpoint,
/// so this returns empty. Search is done client-side via fuzzy matching.
pub fn parse_search_results(_data: &serde_json::Value) -> Result<Vec<DomainSearchResult>> {
    Ok(vec![])
}

/// Parse comments from a post detail query response.
pub fn parse_comments_response(data: &serde_json::Value) -> Result<Vec<Comment>> {
    let edges = data
        .get("post")
        .and_then(|p| p.get("comments"))
        .and_then(|c| c.get("edges"))
        .and_then(|e| e.as_array())
        .ok_or_else(|| Error::GraphQLError("No comments found in response".to_string()))?;

    edges
        .iter()
        .filter_map(|edge| edge.get("node"))
        .map(|node| {
            Ok(Comment {
                id: str_field(node, "id"),
                body: str_field(node, "body"),
                created_at: parse_date(node, "createdAt"),
                votes: int_field(node, "votesCount"),
                user: node
                    .get("user")
                    .map(parse_user_node_with_profile_image)
                    .unwrap_or_default(),
                child_comments: vec![],
            })
        })
        .collect()
}

/// Parse a Post from a JSON node.
fn parse_post_node(node: &serde_json::Value) -> Result<Post> {
    // Parse thumbnail: the API returns { ... on ImageMedia { url } }
    // which in JSON is just { "url": "..." }
    let thumbnail_url = node
        .get("thumbnail")
        .and_then(|t| t.get("url"))
        .and_then(|v| v.as_str())
        .map(String::from);

    // Parse media gallery images (flat array)
    let media_urls: Vec<String> = node
        .get("media")
        .and_then(|m| m.as_array())
        .map(|media| {
            media
                .iter()
                .filter_map(|m| m.get("url"))
                .filter_map(|v| v.as_str())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    Ok(Post {
        id: str_field(node, "id"),
        name: str_field(node, "name"),
        tagline: str_field(node, "tagline"),
        description: node
            .get("description")
            .and_then(|v| v.as_str())
            .map(String::from),
        url: str_field(node, "url"),
        redirect_url: None,
        votes_count: int_field(node, "votesCount"),
        comments_count: int_field(node, "commentsCount"),
        featured_at: node
            .get("featuredAt")
            .and_then(|v| v.as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc)),
        created_at: parse_date(node, "createdAt"),
        thumbnail: thumbnail_url.clone().map(|url| Image {
            original: url.clone(),
            thumbnail: Some(url),
        }),
        screenshot_url: None,
        // Media URLs for image preview carousel
        media_urls,
        topics: node
            .get("topics")
            .and_then(|t| t.get("edges"))
            .and_then(|e| e.as_array())
            .map(|edges| {
                edges
                    .iter()
                    .filter_map(|e| e.get("node"))
                    .map(|n| Topic {
                        id: str_field(n, "id"),
                        name: str_field(n, "name"),
                        slug: str_field(n, "slug"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        // makers is a flat array with profileImage field
        makers: node
            .get("makers")
            .and_then(|m| m.as_array())
            .map(|makers| {
                makers
                    .iter()
                    .map(parse_user_node_with_profile_image)
                    .collect()
            })
            .unwrap_or_default(),
        website: node
            .get("website")
            .and_then(|v| v.as_str())
            .map(String::from),
    })
}

/// Parse a User from a JSON node with profileImage field.
fn parse_user_node_with_profile_image(node: &serde_json::Value) -> User {
    User {
        id: str_field(node, "id"),
        name: str_field(node, "name"),
        username: str_field(node, "username"),
        headline: node
            .get("headline")
            .and_then(|v| v.as_str())
            .map(String::from),
        profile_url: str_field(node, "url"),
        image_url: None,
        profile_image: node
            .get("profileImage")
            .and_then(|v| v.as_str())
            .map(String::from),
        twitter_username: None,
        website_url: None,
    }
}

/// Helper: extract a string field, defaulting to empty string.
fn str_field(node: &serde_json::Value, key: &str) -> String {
    node.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Helper: extract an integer field, defaulting to 0.
fn int_field(node: &serde_json::Value, key: &str) -> i64 {
    node.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

/// Helper: parse a date field, defaulting to now.
fn parse_date(node: &serde_json::Value, key: &str) -> chrono::DateTime<chrono::Utc> {
    node.get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(chrono::Utc::now)
}
