use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection};

use crate::models::{HistoryItem, HistoryPage, HistoryQuery, Stats};

pub(crate) struct Store {
    pub(crate) conn: Connection,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct SourceStat {
    pub imported_count: i64,
    pub last_import_ms: Option<i64>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("无法创建数据目录 {}: {err}", parent.display()))?;
        }

        let conn = Connection::open(path)
            .map_err(|err| format!("无法打开本地数据库 {}: {err}", path.display()))?;
        conn.busy_timeout(Duration::from_millis(5000))
            .map_err(|err| format!("无法设置数据库超时: {err}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS sources (
                id TEXT PRIMARY KEY,
                browser TEXT NOT NULL,
                profile TEXT NOT NULL,
                db_path TEXT NOT NULL,
                last_import_ms INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS visits (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_id TEXT NOT NULL,
                browser TEXT NOT NULL,
                profile TEXT NOT NULL,
                url TEXT NOT NULL,
                title TEXT NOT NULL DEFAULT '',
                visit_time_ms INTEGER NOT NULL,
                UNIQUE(source_id, url, visit_time_ms)
            );

            CREATE INDEX IF NOT EXISTS idx_visits_time ON visits(visit_time_ms DESC);
            CREATE INDEX IF NOT EXISTS idx_visits_source ON visits(source_id);
            CREATE INDEX IF NOT EXISTS idx_visits_browser ON visits(browser);
            ",
        )
        .map_err(|err| format!("无法初始化本地数据库: {err}"))?;

        Ok(Self { conn })
    }

    pub fn source_stats(&self) -> Result<HashMap<String, SourceStat>, String> {
        let mut stats = HashMap::new();

        {
            let mut stmt = self
                .conn
                .prepare("SELECT source_id, COUNT(*) FROM visits GROUP BY source_id")
                .map_err(|err| format!("无法读取来源统计: {err}"))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|err| format!("无法查询来源统计: {err}"))?;

            for row in rows {
                let (id, count) = row.map_err(|err| format!("无法读取来源统计行: {err}"))?;
                stats.insert(
                    id,
                    SourceStat {
                        imported_count: count,
                        last_import_ms: None,
                    },
                );
            }
        }

        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, last_import_ms FROM sources")
                .map_err(|err| format!("无法读取导入记录: {err}"))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|err| format!("无法查询导入记录: {err}"))?;

            for row in rows {
                let (id, last_import_ms) = row.map_err(|err| format!("无法读取导入记录行: {err}"))?;
                let entry = stats.entry(id).or_default();
                entry.last_import_ms = if last_import_ms > 0 {
                    Some(last_import_ms)
                } else {
                    None
                };
            }
        }

        Ok(stats)
    }

    pub fn stats(&self) -> Result<Stats, String> {
        let (total_visits, earliest_ms, latest_ms) = self
            .conn
            .query_row(
                "SELECT COUNT(*), MIN(visit_time_ms), MAX(visit_time_ms) FROM visits",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, Option<i64>>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                    ))
                },
            )
            .map_err(|err| format!("无法读取历史统计: {err}"))?;

        let total_sources = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sources WHERE last_import_ms > 0",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|err| format!("无法读取来源数量: {err}"))?;

        Ok(Stats {
            total_visits,
            total_sources,
            earliest_ms,
            latest_ms,
        })
    }

    pub fn clear(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM visits", [])
            .map_err(|err| format!("无法清空历史索引: {err}"))?;
        self.conn
            .execute("DELETE FROM sources", [])
            .map_err(|err| format!("无法清空来源记录: {err}"))?;
        Ok(())
    }

    pub fn search(&self, query: &HistoryQuery) -> Result<HistoryPage, String> {
        let mut clauses: Vec<&str> = vec!["1 = 1"];
        let mut params: Vec<Value> = Vec::new();

        if let Some(raw_query) = query.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            let pattern = format!("%{}%", escape_like(raw_query));
            clauses.push("(url LIKE ? ESCAPE '\\' OR title LIKE ? ESCAPE '\\')");
            params.push(Value::Text(pattern.clone()));
            params.push(Value::Text(pattern));
        }

        if let Some(browser) = query.browser.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            clauses.push("browser = ?");
            params.push(Value::Text(browser.to_string()));
        }

        if let Some(source_id) = query
            .source_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            clauses.push("source_id = ?");
            params.push(Value::Text(source_id.to_string()));
        }

        if let Some(start_ms) = query.start_ms {
            clauses.push("visit_time_ms >= ?");
            params.push(Value::Integer(start_ms));
        }

        if let Some(end_ms) = query.end_ms {
            clauses.push("visit_time_ms <= ?");
            params.push(Value::Integer(end_ms));
        }

        let where_sql = clauses.join(" AND ");
        let total: i64 = self
            .conn
            .query_row(
                &format!("SELECT COUNT(*) FROM visits WHERE {where_sql}"),
                params_from_iter(params.iter()),
                |row| row.get(0),
            )
            .map_err(|err| format!("搜索历史失败: {err}"))?;

        let limit = query.limit.unwrap_or(100).clamp(1, 500);
        let offset = query.offset.unwrap_or(0).max(0);
        let mut list_params = params;
        list_params.push(Value::Integer(limit));
        list_params.push(Value::Integer(offset));

        let list_sql = format!(
            "SELECT id, source_id, browser, profile, url, title, visit_time_ms \
             FROM visits WHERE {where_sql} \
             ORDER BY visit_time_ms DESC, id DESC LIMIT ? OFFSET ?"
        );

        let mut stmt = self
            .conn
            .prepare(&list_sql)
            .map_err(|err| format!("无法准备搜索查询: {err}"))?;
        let rows = stmt
            .query_map(params_from_iter(list_params.iter()), |row| {
                Ok(HistoryItem {
                    id: row.get(0)?,
                    source_id: row.get(1)?,
                    browser: row.get(2)?,
                    profile: row.get(3)?,
                    url: row.get(4)?,
                    title: row.get(5)?,
                    visit_time_ms: row.get(6)?,
                })
            })
            .map_err(|err| format!("搜索历史失败: {err}"))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| format!("读取历史记录失败: {err}"))?);
        }

        Ok(HistoryPage {
            items,
            total,
            limit,
            offset,
        })
    }
}

fn escape_like(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}
