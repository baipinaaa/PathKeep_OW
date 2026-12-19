use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, Transaction};

use crate::models::{DiscoveredSource, ImportSummary};
use crate::store::Store;

const WEBKIT_EPOCH_OFFSET_MS: i64 = 11_644_473_600_000;

struct Snapshot {
    dir: PathBuf,
    db_path: PathBuf,
}

impl Snapshot {
    fn create(original: &Path, temp_root: &Path) -> Result<Self, String> {
        let file_name = original
            .file_name()
            .ok_or_else(|| format!("无效的历史数据库路径: {}", original.display()))?;
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = temp_root.join(format!("{}-{unique}", process::id()));
        fs::create_dir_all(&dir).map_err(|err| format!("无法创建临时目录: {err}"))?;

        let db_path = dir.join(file_name);
        if let Err(err) = fs::copy(original, &db_path) {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!("无法复制历史数据库: {err}"));
        }

        for suffix in ["-wal", "-journal"] {
            let mut source_name: OsString = original.as_os_str().to_os_string();
            source_name.push(suffix);
            let source_path = PathBuf::from(source_name);
            if source_path.is_file() {
                let mut target_name: OsString = db_path.as_os_str().to_os_string();
                target_name.push(suffix);
                if let Err(err) = fs::copy(&source_path, PathBuf::from(target_name)) {
                    let _ = fs::remove_dir_all(&dir);
                    return Err(format!("无法复制历史数据库日志: {err}"));
                }
            }
        }

        Ok(Self { dir, db_path })
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub fn import_all(store: &mut Store, sources: &[DiscoveredSource], temp_root: &Path) -> ImportSummary {
    let mut summary = ImportSummary {
        sources_scanned: sources.len(),
        sources_imported: 0,
        visits_added: 0,
        errors: Vec::new(),
    };

    if sources.is_empty() {
        return summary;
    }

    if let Err(err) = fs::create_dir_all(temp_root) {
        summary
            .errors
            .push(format!("无法创建导入临时目录 {}: {err}", temp_root.display()));
        return summary;
    }

    for source in sources {
        match import_one(store, source, temp_root) {
            Ok(added) => {
                summary.sources_imported += 1;
                summary.visits_added += added;
            }
            Err(err) => {
                summary
                    .errors
                    .push(format!("{} / {}：{err}", source.browser, source.profile));
            }
        }
    }

    summary
}

fn import_one(store: &mut Store, source: &DiscoveredSource, temp_root: &Path) -> Result<i64, String> {
    let snapshot = Snapshot::create(Path::new(&source.db_path), temp_root)?;
    let browser_conn = Connection::open(&snapshot.db_path)
        .map_err(|err| format!("无法打开历史数据库副本: {err}"))?;

    let tx = store
        .conn
        .transaction()
        .map_err(|err| format!("无法开始本地写入事务: {err}"))?;

    let is_firefox = source
        .db_path
        .to_ascii_lowercase()
        .ends_with("places.sqlite");
    let added = if is_firefox {
        import_firefox(&browser_conn, &tx, source)?
    } else {
        import_chromium(&browser_conn, &tx, source)?
    };

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);
    tx.execute(
        "INSERT INTO sources (id, browser, profile, db_path, last_import_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
             browser = excluded.browser,
             profile = excluded.profile,
             db_path = excluded.db_path,
             last_import_ms = excluded.last_import_ms",
        params![
            source.id.as_str(),
            source.browser.as_str(),
            source.profile.as_str(),
            source.db_path.as_str(),
            now_ms
        ],
    )
    .map_err(|err| format!("无法更新来源导入记录: {err}"))?;

    tx.commit()
        .map_err(|err| format!("无法提交本地写入事务: {err}"))?;

    Ok(added)
}

fn insert_visit(
    insert: &mut rusqlite::Statement<'_>,
    source: &DiscoveredSource,
    url: &str,
    title: &str,
    visit_time_ms: i64,
) -> Result<usize, String> {
    insert
        .execute(params![
            source.id.as_str(),
            source.browser.as_str(),
            source.profile.as_str(),
            url,
            title,
            visit_time_ms
        ])
        .map_err(|err| format!("写入本地历史记录失败: {err}"))
}

fn import_chromium(
    browser_conn: &Connection,
    tx: &Transaction<'_>,
    source: &DiscoveredSource,
) -> Result<i64, String> {
    let mut insert = tx
        .prepare(
            "INSERT OR IGNORE INTO visits
             (source_id, browser, profile, url, title, visit_time_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(|err| format!("无法准备历史写入语句: {err}"))?;

    let mut stmt = browser_conn
        .prepare(
            "SELECT u.url, COALESCE(u.title, ''), v.visit_time
             FROM visits v
             JOIN urls u ON u.id = v.url
             WHERE u.url IS NOT NULL AND u.url <> ''
             ORDER BY v.visit_time DESC",
        )
        .map_err(|err| format!("无法读取 Chromium 历史: {err}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|err| format!("无法查询 Chromium 历史: {err}"))?;

    let mut added = 0i64;
    while let Some(row) = rows
        .next()
        .map_err(|err| format!("读取 Chromium 历史行失败: {err}"))?
    {
        let url: Option<String> = row
            .get(0)
            .map_err(|err| format!("读取 Chromium 历史 URL 失败: {err}"))?;
        let Some(url) = url.filter(|value| !value.is_empty()) else {
            continue;
        };
        let title: Option<String> = row
            .get(1)
            .map_err(|err| format!("读取 Chromium 历史标题失败: {err}"))?;
        let raw_time: Option<i64> = row
            .get(2)
            .map_err(|err| format!("读取 Chromium 访问时间失败: {err}"))?;
        let Some(raw_time) = raw_time else {
            continue;
        };
        let Some(visit_time_ms) = chromium_to_unix_ms(raw_time) else {
            continue;
        };

        added += insert_visit(
            &mut insert,
            source,
            &url,
            title.as_deref().unwrap_or(""),
            visit_time_ms,
        )? as i64;
    }

    Ok(added)
}

fn import_firefox(
    browser_conn: &Connection,
    tx: &Transaction<'_>,
    source: &DiscoveredSource,
) -> Result<i64, String> {
    let mut insert = tx
        .prepare(
            "INSERT OR IGNORE INTO visits
             (source_id, browser, profile, url, title, visit_time_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(|err| format!("无法准备历史写入语句: {err}"))?;

    let mut stmt = browser_conn
        .prepare(
            "SELECT p.url, COALESCE(p.title, ''), h.visit_date
             FROM moz_historyvisits h
             JOIN moz_places p ON p.id = h.place_id
             WHERE p.url IS NOT NULL AND p.url <> ''
               AND p.url NOT LIKE 'place:%'
               AND COALESCE(p.hidden, 0) = 0
             ORDER BY h.visit_date DESC",
        )
        .map_err(|err| format!("无法读取 Firefox 历史: {err}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|err| format!("无法查询 Firefox 历史: {err}"))?;

    let mut added = 0i64;
    while let Some(row) = rows
        .next()
        .map_err(|err| format!("读取 Firefox 历史行失败: {err}"))?
    {
        let url: Option<String> = row
            .get(0)
            .map_err(|err| format!("读取 Firefox 历史 URL 失败: {err}"))?;
        let Some(url) = url.filter(|value| !value.is_empty()) else {
            continue;
        };
        let title: Option<String> = row
            .get(1)
            .map_err(|err| format!("读取 Firefox 历史标题失败: {err}"))?;
        let raw_time: Option<i64> = row
            .get(2)
            .map_err(|err| format!("读取 Firefox 访问时间失败: {err}"))?;
        let Some(raw_time) = raw_time else {
            continue;
        };
        let Some(visit_time_ms) = unix_us_to_ms(raw_time) else {
            continue;
        };

        added += insert_visit(
            &mut insert,
            source,
            &url,
            title.as_deref().unwrap_or(""),
            visit_time_ms,
        )? as i64;
    }

    Ok(added)
}

fn chromium_to_unix_ms(value: i64) -> Option<i64> {
    if value <= 0 {
        return None;
    }
    let unix_ms = value / 1000 - WEBKIT_EPOCH_OFFSET_MS;
    if unix_ms > 0 {
        Some(unix_ms)
    } else {
        None
    }
}

fn unix_us_to_ms(value: i64) -> Option<i64> {
    if value <= 0 {
        None
    } else {
        Some(value / 1000)
    }
}
