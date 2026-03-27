use color_eyre::eyre::{Result, WrapErr};
use serde::{Deserialize, Serialize};

const DOCS_BASE: &str = "https://docs.ditto.live";
const INKEEP_API: &str = "https://api.inkeep.com/graphql";
const INKEEP_TOKEN: &str = "0a7225010a13d0efffb09f01d707689d32bea957ec3636a2";

const SEARCH_QUERY: &str = r#"
query GetSearchResults($searchInput: SearchInput!) {
  search(searchInput: $searchInput) {
    searchHits {
      id
      url
      title
      preview
      ... on DocumentationHit {
        rootRecord {
          __typename
          id
          title
          url
          preview
          ... on DocumentationRecord {
            pathBreadcrumbs
          }
        }
        pathHeadings {
          anchor
          content
        }
      }
      ... on StackOverflowHit {
        rootRecord {
          __typename
          id
          title
          url
          preview
        }
      }
      ... on GitHubIssueHit {
        rootRecord {
          __typename
          id
          title
          url
          preview
          ... on GitHubIssueRecord {
            state
          }
        }
      }
      ... on DiscourseHit {
        rootRecord {
          __typename
          id
          title
          url
          preview
        }
      }
    }
    searchQuery
  }
}
"#;

#[derive(Debug, Serialize)]
struct GraphQLRequest {
    query: &'static str,
    variables: Variables,
}

#[derive(Debug, Serialize)]
struct Variables {
    #[serde(rename = "searchInput")]
    search_input: SearchInput,
}

#[derive(Debug, Serialize)]
struct SearchInput {
    #[serde(rename = "searchQuery")]
    search_query: String,
    filters: Filters,
}

#[derive(Debug, Serialize)]
struct Filters {
    limit: u32,
}

#[derive(Debug, Deserialize)]
struct GraphQLResponse {
    data: Option<SearchData>,
    errors: Option<Vec<GraphQLError>>,
}

#[derive(Debug, Deserialize)]
struct GraphQLError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct SearchData {
    search: SearchResult,
}

#[derive(Debug, Deserialize)]
struct SearchResult {
    #[serde(rename = "searchHits")]
    search_hits: Vec<RawSearchHit>,
}

#[derive(Debug, Deserialize)]
struct RawSearchHit {
    url: Option<String>,
    title: Option<String>,
    preview: Option<String>,
    #[serde(rename = "rootRecord")]
    root_record: Option<RootRecord>,
    #[serde(rename = "pathHeadings")]
    path_headings: Option<Vec<Heading>>,
}

#[derive(Debug, Deserialize)]
struct RootRecord {
    #[serde(rename = "__typename")]
    typename: Option<String>,
    title: Option<String>,
    url: Option<String>,
    preview: Option<String>,
    #[serde(rename = "pathBreadcrumbs")]
    path_breadcrumbs: Option<serde_json::Value>,
    #[allow(dead_code)]
    state: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Heading {
    content: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub preview: String,
    pub breadcrumbs: Vec<String>,
    pub source_type: String,
    pub headings: Vec<String>,
}

/// Fetch a docs page as markdown text.
/// Accepts a full URL (https://docs.ditto.live/...) or a path (/sdk/latest/...).
pub async fn fetch_page(page: &str) -> Result<String> {
    // Strip fragment (e.g. #creating-indexes) before building the .md URL
    let (page, _fragment) = page.split_once('#').unwrap_or((page, ""));

    let url = if page.starts_with("http://") || page.starts_with("https://") {
        let base = page.trim_end_matches(".md");
        format!("{base}.md")
    } else {
        let path = page.trim_start_matches('/');
        let path = path.trim_end_matches(".md");
        format!("{DOCS_BASE}/{path}.md")
    };

    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .send()
        .await
        .wrap_err("Failed to fetch docs page")?;

    let status = resp.status();
    if !status.is_success() {
        color_eyre::eyre::bail!("Page not found (HTTP {status}): {url}");
    }

    resp.text().await.wrap_err("Failed to read page body")
}

pub async fn search(query: &str, limit: u32) -> Result<Vec<SearchHit>> {
    let client = reqwest::Client::new();

    let body = GraphQLRequest {
        query: SEARCH_QUERY,
        variables: Variables {
            search_input: SearchInput {
                search_query: query.to_string(),
                filters: Filters { limit },
            },
        },
    };

    let resp = client
        .post(INKEEP_API)
        .header("authorization", format!("Bearer {INKEEP_TOKEN}"))
        .header("content-type", "application/json")
        .header("origin", "https://docs.ditto.live")
        .header("referer", "https://docs.ditto.live/")
        .json(&body)
        .send()
        .await
        .wrap_err("Failed to reach Inkeep API")?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        color_eyre::eyre::bail!("API returned {status}: {text}");
    }

    let text = resp.text().await.wrap_err("Failed to read response body")?;
    let gql: GraphQLResponse =
        serde_json::from_str(&text).wrap_err("Failed to parse API response")?;

    if let Some(errors) = gql.errors {
        let msgs: Vec<_> = errors.iter().map(|e| e.message.as_str()).collect();
        color_eyre::eyre::bail!("GraphQL errors: {}", msgs.join("; "));
    }

    let hits = gql
        .data
        .map(|d| d.search.search_hits)
        .unwrap_or_default();

    let results: Vec<SearchHit> = hits
        .into_iter()
        .filter_map(|raw| {
            let url = raw
                .url
                .or_else(|| raw.root_record.as_ref()?.url.clone())?;
            let title = raw
                .title
                .or_else(|| raw.root_record.as_ref()?.title.clone())
                .map(|t| strip_html_tags(&t))
                .unwrap_or_else(|| "(untitled)".into());
            let preview = raw
                .preview
                .or_else(|| raw.root_record.as_ref()?.preview.clone())
                .map(|p| strip_html_tags(&p))
                .unwrap_or_default();
            let breadcrumbs = raw
                .root_record
                .as_ref()
                .and_then(|r| r.path_breadcrumbs.as_ref())
                .and_then(|v| match v {
                    serde_json::Value::Array(arr) => Some(
                        arr.iter()
                            .filter_map(|s| s.as_str().map(String::from))
                            .collect(),
                    ),
                    serde_json::Value::String(s) => Some(vec![s.clone()]),
                    _ => None,
                })
                .unwrap_or_default();
            let source_type = raw
                .root_record
                .as_ref()
                .and_then(|r| r.typename.clone())
                .unwrap_or_else(|| "Unknown".into());
            let headings: Vec<String> = raw
                .path_headings
                .unwrap_or_default()
                .into_iter()
                .filter_map(|h| h.content)
                .collect();

            Some(SearchHit {
                title,
                url,
                preview,
                breadcrumbs,
                source_type,
                headings,
            })
        })
        .collect();

    Ok(results)
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}
