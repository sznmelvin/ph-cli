# ph-cli
<!--[![Crates.io](https://img.shields.io/crates/v/ph-cli.svg)](https://crates.io/crates/ph-cli)-->
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

A blazing-fast, lightweight CLI + TUI for **Product Hunt**. Browse today's launches, search products and makers, and view post details with comment threads - all from your terminal.

Built with [ratatui](https://github.com/ratatui-org/ratatui), [tokio](https://tokio.rs), and the [Product Hunt GraphQL API v2](https://api.producthunt.com/v2/docs).

## Features

- **Today's Launches** - See what's trending on Product Hunt right now
- **Fuzzy Search** - Search across products and makers instantly
- **Post Details** - View full post info with comment threads and nested replies
- **JSON Output** - `--json` flag everywhere for piping to scripts and LLM agents
- **Developer Token Auth** - Simple token-based authentication
- **Vim Keybindings** - `j/k` navigation, `/` to search, `Enter` to open
- **PH Orange Theme** - Clean theme with Product Hunt's signature `#DA552F`

## Installation

<!--### From crates.io

```bash
cargo install ph-cli
```-->

### From source

```bash
git clone https://github.com/sznmelvin/ph-cli.git
cd ph-cli
cargo install --path crates/ph-cli
```

### Requirements

- Rust 1.85+ (2024 edition)
- A Product Hunt Developer Token (free from the PH dashboard)

## Quick Start

### 1. Get Your Developer Token

Go to [Product Hunt API Dashboard](https://www.producthunt.com/v2/oauth/applications) and create a new app:

1. Click **Create New App**
2. Copy your **Developer Token**

### 2. Authenticate

```bash
ph login
```

Paste your Developer Token when prompted.

### 3. Start browsing!

```bash
# Launch TUI (default)
ph

# Or use CLI commands
ph today
ph search "AI"
ph post <id>
```

## Usage

### TUI Mode

Just run `ph` to launch the interactive terminal UI:

![ph-cli demo](./demonstrations/demo-image.png)

#### Keybindings

| Key | Action |
|-----|--------|
| `j` / `↓` | Move down / scroll comments |
| `k` / `↑` | Move up / scroll comments |
| `g` | Go to top |
| `G` | Go to bottom |
| `Enter` | Load post comments |
| `Esc` | Unload comments / go back |
| `s` / `/` | Open search |
| `r` | Refresh today's launches |
| `q` | Quit |
| `?` | Show help |

### CLI Commands

#### Today's Launches

```bash
# Human-readable table
ph today

# JSON output (for scripts/agents)
ph today --json

# Custom limit
ph today --limit 50
```

Example JSON output:
```json
[
  {
    "id": "123456",
    "name": "Linear",
    "tagline": "The modern project planner",
    "votes_count": 1234,
    "comments_count": 89,
    "topics": [{"name": "Productivity", "slug": "productivity"}],
    "makers": [{"name": "Karri Saarinen", "username": "karri"}]
  }
]
```

#### Search

```bash
# Search products and makers
ph search "AI"

# JSON output
ph search "design tools" --json --limit 20
```

#### Post Detail

```bash
# View post with comments
ph post 123456

# JSON output
ph post 123456 --json
```

#### Status

```bash
# Check auth and config status
ph status
```

#### Logout

```bash
# Clear stored token
ph logout
```

## Library Usage

`ph-cli-core` is a public library crate that LLM agents and other Rust programs can use directly:

```toml
[dependencies]
ph-cli-core = "0.1"
```

```rust
use ph_cli_core::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = Client::new().await?;
    
    // Fetch today's launches
    let posts = client.today(Some(10)).await?;
    for post in &posts {
        println!("{} - {} ({} votes)", post.name, post.tagline, post.votes_count);
    }
    
    // Search
    let results = client.search("AI", Some(5)).await?;
    
    // Get post detail with comments
    let detail = client.post("123456").await?;
    println!("Comments: {}", detail.comments.len());
    
    Ok(())
}
```

## Configuration

Config file location: `~/.config/ph-cli/config.toml`

```toml
[auth]
developer_token = "your_token_here"

[display]
theme = "dark"           # dark | light
limit = 15               # Default number of results

[api]
timeout_secs = 10        # HTTP request timeout
retry_attempts = 3       # Retry on transient failures
```

## Architecture

```
ph-cli/
├── crates/
│   ├── ph-cli-core/     # Library crate (public API)
│   │   └── src/
│   │       ├── lib.rs   # Public exports
│   │       ├── client.rs # HTTP/GraphQL client
│   │       ├── auth.rs  # Token management
│   │       ├── config.rs # Config management
│   │       ├── error.rs # Error types
│   │       ├── models.rs # Domain models
│   │       └── graphql/ # GraphQL queries
│   └── ph-cli/          # Binary crate (CLI + TUI)
│       └── src/
│           ├── main.rs  # Entry point
│           ├── cli.rs   # clap definitions
│           ├── commands/ # CLI command handlers
│           └── tui/     # TUI (ratatui)
└── scripts/
    └── update-schema.sh # Update GraphQL schema
```

## Development

```bash
# Clone and build
git clone https://github.com/sznmelvin/ph-cli.git
cd ph-cli
cargo build

# Run tests
cargo test --workspace

# Lint
cargo clippy --workspace -- -D warnings

# Format
cargo fmt --all

# Run TUI
cargo run --bin ph

# Run CLI command
cargo run --bin ph -- today --json
```

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Guidelines

- Follow the existing code style (`cargo fmt`)
- Ensure clippy passes cleanly (`cargo clippy -- -D warnings`)
- Add tests for new functionality
- Update documentation as needed

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- [Product Hunt](https://www.producthunt.com) for the amazing API and community
- [ratatui](https://github.com/ratatui-org/ratatui) for the excellent TUI framework
- [tokio](https://tokio.rs) for async runtime
- All contributors and testers
