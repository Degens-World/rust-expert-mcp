use std::sync::Arc;

use anyhow::Result;
use base64::Engine as _;
use rmcp::{handler::server::wrapper::Parameters, schemars, tool, tool_router, ServiceExt, transport::stdio};
use serde::Deserialize;
use tracing_subscriber::EnvFilter;

// ─── Parameter types ─────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchCodeParams {
    /// Search query — keywords, function/type names, snippets (e.g. "impl Iterator for", "unsafe impl Send")
    pub query: String,
    /// Specific rust-lang repo to scope the search (e.g. "rust", "cargo", "rfcs", "book", "reference", "nomicon", "clippy"). Omit to search all rust-lang repos.
    pub repo: Option<String>,
    /// Max results (1–30, default 10)
    pub limit: Option<u8>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchIssuesParams {
    /// Search query for issue/PR titles and bodies
    pub query: String,
    /// Specific repo (e.g. "rust", "cargo", "clippy", "rfcs"). Omit to search all rust-lang repos.
    pub repo: Option<String>,
    /// State filter: "open", "closed", or "all" (default "open")
    pub state: Option<String>,
    /// Max results (1–20, default 10)
    pub limit: Option<u8>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRepoFileParams {
    /// Repository name in rust-lang org (e.g. "rust", "cargo", "rfcs", "book", "reference", "nomicon", "rust-by-example")
    pub repo: String,
    /// File path inside the repo (e.g. "src/main.rs", "README.md", "text/2094-nll.md")
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExplainErrorParams {
    /// Compiler error code such as "E0505", "E0502", "E0277", "E0308"
    pub error_code: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetBookParams {
    /// Chapter filename without the .md extension.
    /// Use "SUMMARY" to get the full table of contents.
    /// Examples: "ch01-00-getting-started", "ch04-01-what-is-ownership",
    /// "ch10-02-traits", "ch15-00-smart-pointers", "ch16-00-concurrency"
    pub chapter: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetReferenceParams {
    /// Section filename without .md extension.
    /// Use "SUMMARY" for the table of contents.
    /// Examples: "types", "expressions", "items/functions", "trait-objects",
    /// "lifetime-elision", "const_eval", "unsafe-keyword", "attributes"
    pub section: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetNomiconParams {
    /// Section filename without .md extension.
    /// Use "SUMMARY" for the table of contents.
    /// Examples: "meet-safe-and-unsafe", "ownership", "lifetimes", "references",
    /// "send-and-sync", "vec/vec", "ffi", "repr", "subtyping", "phantom-data"
    pub section: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRustByExampleParams {
    /// Path without .md extension.
    /// Use "SUMMARY" for the table of contents.
    /// Examples: "hello", "primitives", "custom_types/structs",
    /// "fn/closures", "trait", "lifetimes", "error", "std_misc", "macro_rules"
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRfcParams {
    /// RFC number — e.g. 2094 (NLL), 2349 (Pin), 1422 (pub(restricted)),
    /// 2678 (Editions), 2945 (C-unwind ABI), 3498 (async closures)
    pub number: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchRfcsParams {
    /// Keywords to search RFC file names and content (e.g. "async", "const generics", "stabilize", "trait alias")
    pub query: String,
    /// Max results (1–30, default 20)
    pub limit: Option<u8>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCrateParams {
    /// Crate name on crates.io (e.g. "serde", "tokio", "rayon", "diesel", "actix-web")
    pub name: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListReposParams {
    /// Max repositories to list (1–100, default 60)
    pub limit: Option<u8>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetRustEditionParams {
    /// Edition year: 2015, 2018, 2021, or 2024
    pub edition: u16,
}

// ─── GitHub API types ─────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct GhSearchCode {
    total_count: u32,
    items: Vec<GhCodeItem>,
}

#[derive(Deserialize)]
struct GhCodeItem {
    name: String,
    path: String,
    html_url: String,
    repository: GhRepoShort,
}

#[derive(Deserialize)]
struct GhRepoShort {
    full_name: String,
}

#[derive(Deserialize)]
struct GhSearchIssues {
    total_count: u32,
    items: Vec<GhIssue>,
}

#[derive(Deserialize)]
struct GhIssue {
    number: u32,
    title: String,
    html_url: String,
    state: String,
    body: Option<String>,
    created_at: String,
    user: GhUser,
    labels: Vec<GhLabel>,
    pull_request: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct GhUser {
    login: String,
}

#[derive(Deserialize)]
struct GhLabel {
    name: String,
}

#[derive(Deserialize)]
struct GhFileContent {
    content: Option<String>,
    encoding: Option<String>,
    html_url: Option<String>,
    size: Option<u64>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct GhRepo {
    name: String,
    description: Option<String>,
    stargazers_count: u32,
    language: Option<String>,
    updated_at: String,
    archived: bool,
    fork: bool,
}

// ─── crates.io API types ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct CratesIoResponse {
    #[serde(rename = "crate")]
    info: CrateInfo,
}

#[derive(Deserialize)]
struct CrateInfo {
    name: String,
    description: Option<String>,
    documentation: Option<String>,
    homepage: Option<String>,
    repository: Option<String>,
    downloads: u64,
    recent_downloads: Option<u64>,
    max_version: String,
    max_stable_version: Option<String>,
    created_at: String,
    updated_at: String,
}

// ─── Server ───────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct RustExpert {
    client: Arc<reqwest::Client>,
    github_token: Option<String>,
}

impl RustExpert {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("rust-expert-mcp/1.0.0")
            .build()
            .expect("failed to create HTTP client");

        let github_token = std::env::var("GITHUB_TOKEN").ok();
        if github_token.is_some() {
            tracing::info!("GitHub auth: using GITHUB_TOKEN (5000 req/hr)");
        } else {
            tracing::warn!("No GITHUB_TOKEN — unauthenticated GitHub API (60 req/hr, 10 search/min). Set GITHUB_TOKEN for higher limits.");
        }

        Self { client: Arc::new(client), github_token }
    }

    async fn gh_get(&self, url: &str) -> reqwest::Result<reqwest::Response> {
        let mut req = self.client.get(url)
            .header("Accept", "application/vnd.github.v3+json");
        if let Some(t) = &self.github_token {
            req = req.header("Authorization", format!("Bearer {t}"));
        }
        req.send().await
    }

    async fn raw_get(&self, url: &str) -> reqwest::Result<reqwest::Response> {
        self.client.get(url).send().await
    }

    fn decode_b64(content: &str) -> Result<String, String> {
        let clean = content.replace('\n', "");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&clean)
            .map_err(|e| format!("base64 decode failed: {e}"))?;
        String::from_utf8(bytes).map_err(|e| format!("UTF-8 decode failed: {e}"))
    }

    async fn fetch_raw_md(&self, url: &str, title: &str, source_url: &str) -> String {
        match self.raw_get(url).await {
            Ok(r) if r.status().is_success() => {
                let text = r.text().await.unwrap_or_default();
                format!("# {title}\n\n{text}\n\n---\n*Source: {source_url}*")
            }
            Ok(r) if r.status().as_u16() == 404 => {
                format!("Not found: `{url}`\n\nTip: use 'SUMMARY' to browse the table of contents.")
            }
            Ok(r) => format!("HTTP {} fetching {url}", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }
}

// ─── Tools ────────────────────────────────────────────────────────────────────

#[tool_router(server_handler)]
impl RustExpert {
    #[tool(description = "Search source code across all rust-lang GitHub repositories. Finds implementations, usages, and examples in rustc (the compiler), the standard library, Cargo, Clippy, rustfmt, rustdoc, and every other official Rust project. Supports any code search query.")]
    async fn search_rust_source(&self, Parameters(p): Parameters<SearchCodeParams>) -> String {
        let limit = p.limit.unwrap_or(10).clamp(1, 30);
        let q = match &p.repo {
            Some(r) => format!("{}+repo:rust-lang/{r}", encode_query(&p.query)),
            None    => format!("{}+org:rust-lang", encode_query(&p.query)),
        };
        let url = format!("https://api.github.com/search/code?q={q}&per_page={limit}");

        match self.gh_get(&url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<GhSearchCode>().await {
                    Ok(res) if res.items.is_empty() => {
                        format!("No source code results for '{}'.", p.query)
                    }
                    Ok(res) => {
                        let mut out = format!(
                            "**{}** total matches for `{}` (showing {}):\n\n",
                            res.total_count, p.query, res.items.len()
                        );
                        for item in &res.items {
                            out.push_str(&format!(
                                "- `{}` → `{}`\n  Repo: **{}** | [View]({url})\n\n",
                                item.name, item.path, item.repository.full_name, url = item.html_url
                            ));
                        }
                        out
                    }
                    Err(e) => format!("Parse error: {e}"),
                }
            }
            Ok(r) if r.status().as_u16() == 403 => {
                "GitHub search rate limit reached. Set the GITHUB_TOKEN environment variable for higher limits (30 searches/min vs 10/min unauthenticated).".to_string()
            }
            Ok(r) => format!("GitHub API error {}: {}", r.status(), r.text().await.unwrap_or_default()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Search issues and pull requests in rust-lang GitHub repositories. Find bug reports, feature requests, tracking issues, stabilization PRs, and discussions in rustc, Cargo, Clippy, rfcs, and all other official Rust repos.")]
    async fn search_rust_issues(&self, Parameters(p): Parameters<SearchIssuesParams>) -> String {
        let limit = p.limit.unwrap_or(10).clamp(1, 20);
        let state = p.state.as_deref().unwrap_or("open");
        let q = match &p.repo {
            Some(r) => format!("{}+repo:rust-lang/{r}+state:{state}", encode_query(&p.query)),
            None    => format!("{}+org:rust-lang+state:{state}", encode_query(&p.query)),
        };
        let url = format!("https://api.github.com/search/issues?q={q}&per_page={limit}");

        match self.gh_get(&url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<GhSearchIssues>().await {
                    Ok(res) if res.items.is_empty() => {
                        format!("No {state} issues/PRs found for '{}'.", p.query)
                    }
                    Ok(res) => {
                        let mut out = format!(
                            "**{}** {state} issues/PRs for `{}` (showing {}):\n\n",
                            res.total_count, p.query, res.items.len()
                        );
                        for item in &res.items {
                            let kind = if item.pull_request.is_some() { "PR" } else { "Issue" };
                            let labels: Vec<&str> = item.labels.iter().map(|l| l.name.as_str()).collect();
                            out.push_str(&format!(
                                "### [{kind} #{}] {}\n- Author: @{} | State: {} | Date: {}\n- Labels: {}\n- URL: {}\n",
                                item.number, item.title,
                                item.user.login, item.state, &item.created_at[..10],
                                if labels.is_empty() { "—".to_string() } else { labels.join(", ") },
                                item.html_url
                            ));
                            if let Some(body) = &item.body {
                                let preview: String = body.lines()
                                    .filter(|l| !l.trim().is_empty())
                                    .take(2)
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                if !preview.is_empty() {
                                    out.push_str(&format!("- Preview: _{}_\n", &preview[..preview.len().min(200)]));
                                }
                            }
                            out.push('\n');
                        }
                        out
                    }
                    Err(e) => format!("Parse error: {e}"),
                }
            }
            Ok(r) => format!("GitHub API error {}: {}", r.status(), r.text().await.unwrap_or_default()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Read the raw contents of any file from a rust-lang GitHub repository. Use this to read source code from the Rust compiler (repo='rust'), Cargo (repo='cargo'), RFCs (repo='rfcs', path='text/NNNN-name.md'), The Book (repo='book'), the Reference (repo='reference'), Nomicon (repo='nomicon'), Clippy (repo='rust-clippy'), and more.")]
    async fn get_repo_file(&self, Parameters(p): Parameters<GetRepoFileParams>) -> String {
        let url = format!("https://api.github.com/repos/rust-lang/{}/contents/{}", p.repo, p.path);

        match self.gh_get(&url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<GhFileContent>().await {
                    Ok(file) => {
                        if let Some(msg) = &file.message {
                            return format!("GitHub error: {msg}");
                        }
                        match (&file.content, &file.encoding) {
                            (Some(content), Some(enc)) if enc == "base64" => {
                                match Self::decode_b64(content) {
                                    Ok(text) => {
                                        let size_kb = file.size.unwrap_or(0) / 1024;
                                        format!(
                                            "# {}\n**Repo**: rust-lang/{} | **Size**: {} KB\n**URL**: {}\n\n---\n\n{}",
                                            p.path, p.repo, size_kb,
                                            file.html_url.as_deref().unwrap_or(""),
                                            text
                                        )
                                    }
                                    Err(e) => format!("Decode error: {e}"),
                                }
                            }
                            _ => "File has no decodable content (may be a directory or binary).".to_string(),
                        }
                    }
                    Err(e) => format!("Parse error: {e}"),
                }
            }
            Ok(r) if r.status().as_u16() == 404 => {
                format!("File not found: rust-lang/{}/{}\n\nCheck the repo name and path. Use list_rust_repos to see available repos.", p.repo, p.path)
            }
            Ok(r) => format!("GitHub API error {}", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "List public repositories in the rust-lang GitHub organization sorted by recent activity. Shows all official Rust project repos: the compiler, Cargo, Clippy, rustfmt, rustdoc, books, RFCs, embedded Rust, Rust toolchain, and more.")]
    async fn list_rust_repos(&self, Parameters(p): Parameters<ListReposParams>) -> String {
        let limit = p.limit.unwrap_or(60).clamp(1, 100);
        let url = format!(
            "https://api.github.com/orgs/rust-lang/repos?per_page={limit}&sort=updated&type=public"
        );

        match self.gh_get(&url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<Vec<GhRepo>>().await {
                    Ok(repos) => {
                        let active: Vec<_> = repos.iter().filter(|r| !r.archived && !r.fork).collect();
                        let mut out = format!(
                            "**rust-lang** org — {} active public repos (showing {}):\n\n",
                            active.len(), active.len()
                        );
                        for r in &active {
                            out.push_str(&format!(
                                "- **{}** ⭐{} [{}] {}\n  {}\n",
                                r.name,
                                r.stargazers_count,
                                r.language.as_deref().unwrap_or("misc"),
                                &r.updated_at[..10],
                                r.description.as_deref().unwrap_or("—"),
                            ));
                        }
                        out
                    }
                    Err(e) => format!("Parse error: {e}"),
                }
            }
            Ok(r) => format!("GitHub API error {}", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Get the full official explanation for a Rust compiler error code (E0xxx). Returns the detailed description, example code that triggers the error, and how to fix it — sourced directly from the rustc source tree.")]
    async fn explain_compiler_error(&self, Parameters(p): Parameters<ExplainErrorParams>) -> String {
        let code = {
            let c = p.error_code.trim().to_uppercase();
            if c.starts_with('E') { c } else { format!("E{c}") }
        };

        let url = format!(
            "https://raw.githubusercontent.com/rust-lang/rust/master/compiler/rustc_error_codes/src/error_codes/{code}.md"
        );

        match self.raw_get(&url).await {
            Ok(r) if r.status().is_success() => {
                let text = r.text().await.unwrap_or_default();
                format!(
                    "# Rust Compiler Error {code}\n\n{text}\n\n---\n*Full index: https://doc.rust-lang.org/error_codes/error-index.html*"
                )
            }
            Ok(r) if r.status().as_u16() == 404 => {
                format!(
                    "Error code `{code}` not found in the rustc source.\n\nCheck the code is correct (format: E0NNN). Full index: https://doc.rust-lang.org/error_codes/error-index.html"
                )
            }
            Ok(r) => format!("HTTP {} fetching error docs", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Read a chapter from 'The Rust Programming Language' book (aka 'The Book') — the official, beginner-friendly guide to Rust. Use chapter='SUMMARY' to browse all chapters. Chapter names look like 'ch04-01-what-is-ownership', 'ch10-02-traits', 'ch16-01-threads'.")]
    async fn get_rust_book(&self, Parameters(p): Parameters<GetBookParams>) -> String {
        let chapter = p.chapter.trim_end_matches(".md");
        let url = format!(
            "https://raw.githubusercontent.com/rust-lang/book/main/src/{chapter}.md"
        );
        self.fetch_raw_md(
            &url,
            &format!("The Rust Programming Language — {chapter}"),
            "https://doc.rust-lang.org/book/",
        ).await
    }

    #[tool(description = "Read a section from the official Rust Reference — the formal language specification covering syntax, semantics, types, expressions, items, and attributes. Use section='SUMMARY' for the table of contents. Examples: 'types', 'expressions', 'items/functions', 'trait-objects', 'lifetime-elision', 'unsafe-keyword'.")]
    async fn get_rust_reference(&self, Parameters(p): Parameters<GetReferenceParams>) -> String {
        let section = p.section.trim_end_matches(".md");
        let url = format!(
            "https://raw.githubusercontent.com/rust-lang/reference/master/src/{section}.md"
        );
        self.fetch_raw_md(
            &url,
            &format!("The Rust Reference — {section}"),
            "https://doc.rust-lang.org/reference/",
        ).await
    }

    #[tool(description = "Read a section from the Rustonomicon (Nomicon) — 'The Dark Arts of Advanced and Unsafe Rust'. Covers unsafe code, raw pointers, memory layout, FFI, variance, subtyping, and writing safe abstractions around unsafe code. Use section='SUMMARY' for the table of contents.")]
    async fn get_rust_nomicon(&self, Parameters(p): Parameters<GetNomiconParams>) -> String {
        let section = p.section.trim_end_matches(".md");
        let url = format!(
            "https://raw.githubusercontent.com/rust-lang/nomicon/master/src/{section}.md"
        );
        self.fetch_raw_md(
            &url,
            &format!("The Rustonomicon — {section}"),
            "https://doc.rust-lang.org/nomicon/",
        ).await
    }

    #[tool(description = "Read a chapter from Rust By Example — annotated, runnable code examples teaching Rust concepts hands-on. Great for seeing idiomatic usage of language features. Use path='SUMMARY' for the table of contents. Examples: 'hello', 'primitives', 'custom_types/structs', 'fn/closures', 'trait', 'lifetimes', 'error', 'macro_rules'.")]
    async fn get_rust_by_example(&self, Parameters(p): Parameters<GetRustByExampleParams>) -> String {
        let path = p.path.trim_end_matches(".md");
        let url = format!(
            "https://raw.githubusercontent.com/rust-lang/rust-by-example/master/src/{path}.md"
        );
        self.fetch_raw_md(
            &url,
            &format!("Rust by Example — {path}"),
            "https://doc.rust-lang.org/rust-by-example/",
        ).await
    }

    #[tool(description = "Fetch the full text of a specific Rust RFC (Request for Comments) by its number. RFCs document new language features, standard library additions, toolchain changes, and Rust governance decisions. Example numbers: 2094 (NLL / non-lexical lifetimes), 2349 (Pin), 1422 (pub(restricted)), 2678 (Rust Editions), 2945 (C-unwind ABI), 3498 (async closures).")]
    async fn get_rust_rfc(&self, Parameters(p): Parameters<GetRfcParams>) -> String {
        // Directory listing to resolve NNNN-name.md filename
        let dir_url = "https://api.github.com/repos/rust-lang/rfcs/contents/text";
        let prefix = format!("{:04}-", p.number);

        match self.gh_get(dir_url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<Vec<serde_json::Value>>().await {
                    Ok(items) => {
                        let filename = items.iter()
                            .find_map(|item| {
                                item["name"].as_str()
                                    .filter(|n| n.starts_with(&prefix))
                                    .map(|s| s.to_owned())
                            });

                        match filename {
                            Some(fname) => {
                                let raw_url = format!(
                                    "https://raw.githubusercontent.com/rust-lang/rfcs/master/text/{fname}"
                                );
                                let title_slug = fname
                                    .trim_end_matches(".md")
                                    .trim_start_matches(&prefix)
                                    .replace('-', " ");
                                let source = format!("https://github.com/rust-lang/rfcs/blob/master/text/{fname}");
                                self.fetch_raw_md(&raw_url, &format!("RFC {} — {title_slug}", p.number), &source).await
                            }
                            None => format!(
                                "RFC {} not found in the accepted RFCs directory.\n\nIt may be a pre-numbered RFC, an open PR, or rejected. Try search_rust_rfcs to find related RFCs by keyword.\n\nBrowse all RFCs: https://github.com/rust-lang/rfcs/tree/master/text",
                                p.number
                            ),
                        }
                    }
                    Err(e) => format!("Failed to parse RFC directory: {e}"),
                }
            }
            Ok(r) => format!("GitHub API error {} fetching RFC list", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Search RFC filenames and content in the rust-lang/rfcs repository. Returns matching RFC numbers and titles. Use this to discover relevant RFCs before reading them with get_rust_rfc.")]
    async fn search_rust_rfcs(&self, Parameters(p): Parameters<SearchRfcsParams>) -> String {
        let limit = p.limit.unwrap_or(20).clamp(1, 30);
        let q = format!("{}+repo:rust-lang/rfcs+path:text", encode_query(&p.query));
        let url = format!("https://api.github.com/search/code?q={q}&per_page={limit}");

        match self.gh_get(&url).await {
            Ok(r) if r.status().is_success() => {
                match r.json::<GhSearchCode>().await {
                    Ok(res) if res.items.is_empty() => {
                        format!("No RFCs found matching '{}'.", p.query)
                    }
                    Ok(res) => {
                        let mut out = format!(
                            "**{}** RFCs matching `{}` (showing {}):\n\n",
                            res.total_count, p.query, res.items.len()
                        );
                        for item in &res.items {
                            let fname = &item.name;
                            let num = fname.split('-').next().unwrap_or("?").trim_start_matches('0');
                            let title = fname
                                .trim_end_matches(".md")
                                .splitn(2, '-')
                                .nth(1)
                                .unwrap_or(fname)
                                .replace('-', " ");
                            out.push_str(&format!(
                                "- **RFC {num}** — {title}\n  File: `{fname}` | [Read]({url})\n\n",
                                url = item.html_url
                            ));
                        }
                        out
                    }
                    Err(e) => format!("Parse error: {e}"),
                }
            }
            Ok(r) if r.status().as_u16() == 403 => {
                "Search rate limited. Set GITHUB_TOKEN for higher limits.".to_string()
            }
            Ok(r) => format!("GitHub API error {}", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Get detailed information about any crate from crates.io — Rust's official package registry. Returns description, latest version, download counts, documentation link, source repository, and publication dates.")]
    async fn get_crate_info(&self, Parameters(p): Parameters<GetCrateParams>) -> String {
        let url = format!("https://crates.io/api/v1/crates/{}", p.name);

        match self.client.get(&url)
            .header("User-Agent", "rust-expert-mcp/1.0.0")
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                match r.json::<CratesIoResponse>().await {
                    Ok(data) => {
                        let c = &data.info;
                        let doc_url = c.documentation.clone()
                            .unwrap_or_else(|| format!("https://docs.rs/{}", c.name));
                        format!(
                            "# Crate: {name}\n\n**Version**: {version} (stable: {stable})\n**Downloads**: {dl} total · {rdl} recent\n**Created**: {created} | **Updated**: {updated}\n\n**Description**: {desc}\n\n**Docs**: {docs}\n**Homepage**: {home}\n**Repository**: {repo}",
                            name    = c.name,
                            version = c.max_version,
                            stable  = c.max_stable_version.as_deref().unwrap_or("same"),
                            dl      = fmt_num(c.downloads),
                            rdl     = fmt_num(c.recent_downloads.unwrap_or(0)),
                            created = &c.created_at[..10],
                            updated = &c.updated_at[..10],
                            desc    = c.description.as_deref().unwrap_or("—"),
                            docs    = doc_url,
                            home    = c.homepage.as_deref().unwrap_or("—"),
                            repo    = c.repository.as_deref().unwrap_or("—"),
                        )
                    }
                    Err(e) => format!("Failed to parse crates.io response: {e}"),
                }
            }
            Ok(r) if r.status().as_u16() == 404 => {
                format!("Crate '{}' not found on crates.io.", p.name)
            }
            Ok(r) => format!("crates.io API error {}", r.status()),
            Err(e) => format!("Network error: {e}"),
        }
    }

    #[tool(description = "Fetch the migration guide and changelog for a specific Rust Edition (2015, 2018, 2021, or 2024) from the official Rust Edition Guide. Editions are Rust's way of introducing breaking changes with an opt-in migration path.")]
    async fn get_rust_edition_guide(&self, Parameters(p): Parameters<GetRustEditionParams>) -> String {
        let (branch, path) = match p.edition {
            2015 => ("main", "src/rust-2015"),
            2018 => ("main", "src/rust-2018"),
            2021 => ("main", "src/rust-2021"),
            2024 => ("main", "src/rust-2024"),
            _    => return format!("Unknown edition {}. Valid editions: 2015, 2018, 2021, 2024.", p.edition),
        };

        // Fetch the edition's SUMMARY/index first
        let index_url = format!(
            "https://raw.githubusercontent.com/rust-lang/edition-guide/{branch}/{path}/SUMMARY.md"
        );
        let fallback_url = format!(
            "https://raw.githubusercontent.com/rust-lang/edition-guide/{branch}/{path}.md"
        );

        let resp = self.raw_get(&index_url).await;
        match resp {
            Ok(r) if r.status().is_success() => {
                let text = r.text().await.unwrap_or_default();
                format!(
                    "# Rust {} Edition Guide\n\n{text}\n\n---\n*Source: https://doc.rust-lang.org/edition-guide/*",
                    p.edition
                )
            }
            _ => {
                // Try the flat .md path
                match self.raw_get(&fallback_url).await {
                    Ok(r) if r.status().is_success() => {
                        let text = r.text().await.unwrap_or_default();
                        format!(
                            "# Rust {} Edition Guide\n\n{text}\n\n---\n*Source: https://doc.rust-lang.org/edition-guide/*",
                            p.edition
                        )
                    }
                    _ => {
                        // Fall back to fetching from the edition-guide repo README
                        let readme_url = format!(
                            "https://raw.githubusercontent.com/rust-lang/edition-guide/{branch}/src/introduction.md"
                        );
                        self.fetch_raw_md(
                            &readme_url,
                            &format!("Rust {} Edition Guide — Introduction", p.edition),
                            "https://doc.rust-lang.org/edition-guide/",
                        ).await
                    }
                }
            }
        }
    }
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn encode_query(s: &str) -> String {
    s.chars().map(|c| match c {
        'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
        ' ' => '+'.to_string(),
        c   => format!("%{:02X}", c as u32),
    }).collect()
}

fn fmt_num(n: u64) -> String {
    if n >= 1_000_000 { format!("{:.1}M", n as f64 / 1_000_000.0) }
    else if n >= 1_000 { format!("{:.1}K", n as f64 / 1_000.0) }
    else { n.to_string() }
}

// ─── Entry point ──────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    tracing::info!("Starting rust-expert-mcp server v{}", env!("CARGO_PKG_VERSION"));

    let service = RustExpert::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
