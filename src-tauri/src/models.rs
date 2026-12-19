use serde::{Deserialize, Serialize};

/// A browser profile database found on disk.
#[derive(Debug, Clone)]
pub struct DiscoveredSource {
    pub id: String,
    pub browser: String,
    pub profile: String,
    pub db_path: String,
}

/// A browser profile plus its local index statistics, sent to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSource {
    pub id: String,
    pub browser: String,
    pub profile: String,
    pub db_path: String,
    pub imported_count: i64,
    pub last_import_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub sources_scanned: usize,
    pub sources_imported: usize,
    pub visits_added: i64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryQuery {
    pub query: Option<String>,
    pub browser: Option<String>,
    pub source_id: Option<String>,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: i64,
    pub source_id: String,
    pub browser: String,
    pub profile: String,
    pub url: String,
    pub title: String,
    pub visit_time_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total_visits: i64,
    pub total_sources: i64,
    pub earliest_ms: Option<i64>,
    pub latest_ms: Option<i64>,
}
