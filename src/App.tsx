import { useEffect, useMemo, useRef, useState } from 'react';

import * as api from './api';
import type { BrowserSource, HistoryItem, Stats } from './types';

const PAGE_SIZE = 80;
const DAY_MS = 86_400_000;

type RangeKey = 'all' | 'today' | '7d' | '30d' | '90d' | 'custom';
type NoticeTone = 'info' | 'success' | 'error';

interface Notice {
  tone: NoticeTone;
  text: string;
}

const RANGE_OPTIONS: ReadonlyArray<{ key: RangeKey; label: string }> = [
  { key: 'all', label: '全部时间' },
  { key: 'today', label: '今天' },
  { key: '7d', label: '近 7 天' },
  { key: '30d', label: '近 30 天' },
  { key: '90d', label: '近 90 天' },
  { key: 'custom', label: '自定义' },
];

const BROWSER_OPTIONS = ['Chrome', 'Edge', 'Firefox', 'Brave', 'Chromium', 'Vivaldi'];

const dateTimeFormatter = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hour12: false,
});

const dateFormatter = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
});

function errorMessage(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message;
  return '发生未知错误';
}

function formatNumber(value: number): string {
  return value.toLocaleString('zh-CN');
}

function formatDateTime(ms: number | null | undefined): string {
  if (ms == null) return '—';
  return dateTimeFormatter.format(new Date(ms));
}

function formatDate(ms: number | null | undefined): string {
  if (ms == null) return '—';
  return dateFormatter.format(new Date(ms));
}

function splitUrl(url: string): { host: string; path: string } {
  try {
    const parsed = new URL(url);
    return {
      host: parsed.host || parsed.protocol,
      path: `${parsed.pathname}${parsed.search}`,
    };
  } catch {
    return { host: url, path: '' };
  }
}

function startOfToday(now: number): number {
  const date = new Date(now);
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

function parseLocalStart(value: string): number | undefined {
  if (!value) return undefined;
  const date = new Date(`${value}T00:00:00`);
  return Number.isNaN(date.getTime()) ? undefined : date.getTime();
}

function parseLocalEnd(value: string): number | undefined {
  if (!value) return undefined;
  const date = new Date(`${value}T23:59:59.999`);
  return Number.isNaN(date.getTime()) ? undefined : date.getTime();
}

function computeTimeRange(
  range: RangeKey,
  customStart: string,
  customEnd: string,
): { startMs?: number; endMs?: number } {
  if (range === 'all') return {};
  if (range === 'custom') {
    return {
      startMs: parseLocalStart(customStart),
      endMs: parseLocalEnd(customEnd),
    };
  }
  const now = Date.now();
  if (range === 'today') return { startMs: startOfToday(now) };
  if (range === '7d') return { startMs: now - 7 * DAY_MS };
  if (range === '30d') return { startMs: now - 30 * DAY_MS };
  return { startMs: now - 90 * DAY_MS };
}

interface IconProps {
  size?: number;
}

function SearchIcon({ size = 18 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </svg>
  );
}

function RefreshIcon({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M21 12a9 9 0 0 1-15.5 6.2L3 16" />
      <path d="M3 21v-5h5" />
      <path d="M3 12a9 9 0 0 1 15.5-6.2L21 8" />
      <path d="M21 3v5h-5" />
    </svg>
  );
}

function DatabaseIcon({ size = 20 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <ellipse cx="12" cy="5" rx="8" ry="3" />
      <path d="M4 5v6c0 1.7 3.6 3 8 3s8-1.3 8-3V5" />
      <path d="M4 11v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6" />
    </svg>
  );
}

function TrashIcon({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 6h18" />
      <path d="M8 6V4h8v2" />
      <path d="M19 6l-1 14H6L5 6" />
      <path d="M10 11v6" />
      <path d="M14 11v6" />
    </svg>
  );
}

function CopyIcon({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <rect x="9" y="9" width="11" height="11" rx="2" />
      <path d="M5 15V5a2 2 0 0 1 2-2h8" />
    </svg>
  );
}

function ClockIcon({ size = 18 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </svg>
  );
}

export default function App() {
  const [query, setQuery] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [browserFilter, setBrowserFilter] = useState('all');
  const [range, setRange] = useState<RangeKey>('all');
  const [customStart, setCustomStart] = useState('');
  const [customEnd, setCustomEnd] = useState('');

  const [sources, setSources] = useState<BrowserSource[]>([]);
  const [stats, setStats] = useState<Stats | null>(null);
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [total, setTotal] = useState(0);
  const [selected, setSelected] = useState<HistoryItem | null>(null);

  const [initializing, setInitializing] = useState(true);
  const [searching, setSearching] = useState(false);
  const [importing, setImporting] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [copied, setCopied] = useState(false);
  const [reloadKey, setReloadKey] = useState(0);

  const requestSeq = useRef(0);

  useEffect(() => {
    let disposed = false;
    async function initialize() {
      try {
        const [sourceList, currentStats] = await Promise.all([api.scanSources(), api.getStats()]);
        if (!disposed) {
          setSources(sourceList);
          setStats(currentStats);
        }
      } catch (err) {
        if (!disposed) {
          setNotice({ tone: 'error', text: `初始化失败：${errorMessage(err)}` });
        }
      } finally {
        if (!disposed) setInitializing(false);
      }
    }
    void initialize();
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(query), 220);
    return () => window.clearTimeout(timer);
  }, [query]);

  useEffect(() => {
    if (initializing) return;
    const seq = ++requestSeq.current;
    const timeRange = computeTimeRange(range, customStart, customEnd);
    setSearching(true);

    api
      .searchHistory({
        query: debouncedQuery,
        browser: browserFilter === 'all' ? undefined : browserFilter,
        startMs: timeRange.startMs,
        endMs: timeRange.endMs,
        limit: PAGE_SIZE,
        offset: 0,
      })
      .then((page) => {
        if (seq !== requestSeq.current) return;
        setItems(page.items);
        setTotal(page.total);
        setSelected((current) =>
          current && page.items.some((item) => item.id === current.id) ? current : null,
        );
      })
      .catch((err) => {
        if (seq === requestSeq.current) {
          setNotice({ tone: 'error', text: `搜索失败：${errorMessage(err)}` });
        }
      })
      .finally(() => {
        if (seq === requestSeq.current) setSearching(false);
      });
  }, [initializing, debouncedQuery, browserFilter, range, customStart, customEnd, reloadKey]);

  useEffect(() => {
    setCopied(false);
  }, [selected?.id]);

  const browserOptions = useMemo(() => {
    const extra = Array.from(new Set(sources.map((source) => source.browser))).filter(
      (browser) => !BROWSER_OPTIONS.includes(browser),
    );
    return [...BROWSER_OPTIONS, ...extra];
  }, [sources]);

  async function loadMore() {
    if (searching || loadingMore || items.length >= total) return;
    const seq = requestSeq.current;
    const timeRange = computeTimeRange(range, customStart, customEnd);
    setLoadingMore(true);
    try {
      const page = await api.searchHistory({
        query: debouncedQuery,
        browser: browserFilter === 'all' ? undefined : browserFilter,
        startMs: timeRange.startMs,
        endMs: timeRange.endMs,
        limit: PAGE_SIZE,
        offset: items.length,
      });
      if (seq !== requestSeq.current) return;
      setItems((previous) => [...previous, ...page.items]);
      setTotal(page.total);
    } catch (err) {
      if (seq === requestSeq.current) {
        setNotice({ tone: 'error', text: `加载更多失败：${errorMessage(err)}` });
      }
    } finally {
      setLoadingMore(false);
    }
  }

  async function handleImport() {
    if (importing) return;
    setImporting(true);
    setNotice({ tone: 'info', text: '正在读取浏览器历史，请稍候…' });
    try {
      const summary = await api.importBrowserHistory();
      const [sourceList, currentStats] = await Promise.all([api.scanSources(), api.getStats()]);
      setSources(sourceList);
      setStats(currentStats);
      setSelected(null);
      setReloadKey((value) => value + 1);

      if (summary.sourcesScanned === 0) {
        setNotice({
          tone: 'info',
          text: '没有发现可读取的 Chrome、Edge、Firefox 等浏览器历史配置。请先在本机浏览器中产生过历史记录。',
        });
      } else {
        const errorNote =
          summary.errors.length > 0
            ? `；${summary.errors.length} 个配置读取失败（${summary.errors.slice(0, 2).join('；')}${summary.errors.length > 2 ? ' 等' : ''}）`
            : '';
        setNotice({
          tone: summary.errors.length > 0 ? 'info' : 'success',
          text: `已处理 ${summary.sourcesImported}/${summary.sourcesScanned} 个配置，新增 ${formatNumber(summary.visitsAdded)} 条访问记录${errorNote}。`,
        });
      }
    } catch (err) {
      setNotice({ tone: 'error', text: `读取浏览器历史失败：${errorMessage(err)}` });
    } finally {
      setImporting(false);
    }
  }

  async function handleClear() {
    const confirmed = window.confirm(
      '确定清空 PathKeep Lite 的本地索引吗？\n这不会删除浏览器里的原始历史记录。',
    );
    if (!confirmed) return;
    try {
      await api.clearLocalIndex();
      const [sourceList, currentStats] = await Promise.all([api.scanSources(), api.getStats()]);
      setSources(sourceList);
      setStats(currentStats);
      setSelected(null);
      setReloadKey((value) => value + 1);
      setNotice({ tone: 'success', text: '本地索引已清空，浏览器原始历史未受影响。' });
    } catch (err) {
      setNotice({ tone: 'error', text: `清空索引失败：${errorMessage(err)}` });
    }
  }

  async function handleCopy() {
    if (!selected) return;
    try {
      await navigator.clipboard.writeText(selected.url);
      setCopied(true);
    } catch {
      setNotice({ tone: 'error', text: '复制失败，请手动选择并复制网址。' });
    }
  }

  const hasIndex = stats !== null && stats.totalVisits > 0;
  const isBusy = initializing || (searching && items.length === 0);
  const rangeLabel = RANGE_OPTIONS.find((option) => option.key === range)?.label ?? '全部时间';

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">
            <DatabaseIcon size={22} />
          </div>
          <div>
            <h1>
              PathKeep <span>Lite</span>
            </h1>
            <p>本地浏览器历史搜索</p>
          </div>
        </div>

        <section className="stat-card" aria-label="本地索引统计">
          <div className="stat-grid">
            <div>
              <span className="stat-label">已索引访问</span>
              <strong>{formatNumber(stats?.totalVisits ?? 0)}</strong>
            </div>
            <div>
              <span className="stat-label">来源配置</span>
              <strong>{formatNumber(stats?.totalSources ?? 0)}</strong>
            </div>
          </div>
          <div className="stat-range">
            <ClockIcon size={13} />
            <span>
              {stats?.earliestMs ? `${formatDate(stats.earliestMs)} — ${formatDate(stats.latestMs)}` : '暂无历史范围'}
            </span>
          </div>
        </section>

        <button type="button" className="primary-btn" onClick={handleImport} disabled={importing}>
          <RefreshIcon size={16} />
          <span>{importing ? '正在读取…' : '读取浏览器历史'}</span>
        </button>

        <div className="sidebar-heading">
          <span>浏览器配置</span>
          <span className="count-pill">{sources.length}</span>
        </div>

        <div className="source-list">
          {sources.length === 0 ? (
            <p className="source-empty">未发现 Chrome、Edge、Firefox 等浏览器的历史数据库。</p>
          ) : (
            sources.map((source) => (
              <div
                className="source-row"
                key={source.id}
                title={`${source.dbPath}\n${source.lastImportMs ? `上次导入：${formatDateTime(source.lastImportMs)}` : '尚未导入'}`}
              >
                <span className={`source-dot ${source.importedCount > 0 ? 'ready' : ''}`} />
                <div className="source-info">
                  <strong>{source.browser}</strong>
                  <span>{source.profile}</span>
                </div>
                <span className="source-count">
                  {source.importedCount > 0 ? formatNumber(source.importedCount) : '—'}
                </span>
              </div>
            ))
          )}
        </div>

        <div className="sidebar-footer">
          <button
            type="button"
            className="ghost-danger-btn"
            onClick={handleClear}
            disabled={importing || !hasIndex}
          >
            <TrashIcon size={14} />
            <span>清空本地索引</span>
          </button>
          <p>数据只保存在本机，不会上传网络，也不会修改浏览器的原始记录。</p>
        </div>
      </aside>

      <main className="main-panel">
        <div className="search-box">
          <SearchIcon size={19} />
          <input
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="搜索标题或网址，例如 github、bilibili…"
            aria-label="搜索历史记录"
            autoFocus
          />
          {query ? (
            <button type="button" className="clear-search" onClick={() => setQuery('')} aria-label="清空搜索词">
              ×
            </button>
          ) : null}
        </div>

        <div className="filters-row">
          <label className="filter-select">
            <span>浏览器</span>
            <select value={browserFilter} onChange={(event) => setBrowserFilter(event.target.value)}>
              <option value="all">全部浏览器</option>
              {browserOptions.map((browser) => (
                <option key={browser} value={browser}>
                  {browser}
                </option>
              ))}
            </select>
          </label>

          <div className="range-chips" role="group" aria-label="时间范围">
            {RANGE_OPTIONS.map((option) => (
              <button
                type="button"
                key={option.key}
                className={range === option.key ? 'active' : ''}
                onClick={() => setRange(option.key)}
              >
                {option.label}
              </button>
            ))}
          </div>

          {range === 'custom' ? (
            <div className="custom-dates">
              <input
                type="date"
                aria-label="开始日期"
                value={customStart}
                onChange={(event) => setCustomStart(event.target.value)}
              />
              <span>至</span>
              <input
                type="date"
                aria-label="结束日期"
                value={customEnd}
                onChange={(event) => setCustomEnd(event.target.value)}
              />
            </div>
          ) : null}
        </div>

        {notice ? (
          <div className={`notice ${notice.tone}`} role="status">
            <span>{notice.text}</span>
            <button type="button" onClick={() => setNotice(null)} aria-label="关闭提示">
              ×
            </button>
          </div>
        ) : null}

        <div className="results-heading">
          <div>
            <strong>历史记录</strong>
            <span className="result-total">{formatNumber(total)} 条</span>
          </div>
          <span className="results-context">
            {browserFilter === 'all' ? '全部浏览器' : browserFilter} · {rangeLabel}
            {debouncedQuery.trim() ? ` · “${debouncedQuery.trim()}”` : ''}
          </span>
        </div>

        <div className="results-scroll">
          {isBusy ? (
            <div className="state-box">
              <div className="spinner" />
              <h3>{initializing ? '正在准备本地索引…' : '正在搜索…'}</h3>
              <p>所有查询都在本机完成。</p>
            </div>
          ) : items.length === 0 ? (
            <div className="state-box">
              <div className="state-icon">
                <SearchIcon size={26} />
              </div>
              <h3>{hasIndex ? '没有找到匹配的历史记录' : '还没有本地历史索引'}</h3>
              <p>
                {hasIndex
                  ? '试试更换关键词、浏览器或时间范围。'
                  : '点击左侧「读取浏览器历史」，把本机 Chrome、Edge、Firefox 等浏览器的历史记录导入本地索引。'}
              </p>
              {!hasIndex && sources.length === 0 ? (
                <p className="state-warning">当前没有发现可读取的浏览器历史配置。</p>
              ) : null}
            </div>
          ) : (
            <>
              <div className={`results-list ${searching ? 'is-searching' : ''}`}>
                {items.map((item) => {
                  const urlParts = splitUrl(item.url);
                  const active = selected?.id === item.id;
                  return (
                    <button
                      type="button"
                      key={item.id}
                      className={`result-card ${active ? 'active' : ''}`}
                      onClick={() => setSelected(item)}
                    >
                      <div className="result-avatar">{item.browser.slice(0, 1)}</div>
                      <div className="result-body">
                        <div className="result-title">{item.title || '（无标题）'}</div>
                        <div className="result-url">
                          <span className="result-host">{urlParts.host}</span>
                          <span className="result-path">{urlParts.path}</span>
                        </div>
                        <div className="result-meta">
                          <span className="browser-tag">{item.browser}</span>
                          <span className="profile-name">{item.profile}</span>
                          <span>·</span>
                          <span>{formatDateTime(item.visitTimeMs)}</span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
              {items.length < total ? (
                <div className="load-more-wrap">
                  <button type="button" className="load-more-btn" onClick={loadMore} disabled={loadingMore || searching}>
                    {loadingMore ? '正在加载…' : `加载更多（还有 ${formatNumber(total - items.length)} 条）`}
                  </button>
                </div>
              ) : (
                <div className="list-end">已显示全部 {formatNumber(total)} 条记录</div>
              )}
            </>
          )}
        </div>
      </main>

      <aside className="detail-panel">
        {selected ? (
          <>
            <div className="detail-heading">
              <span className="eyebrow">URL 详情</span>
              <button type="button" className="close-detail" onClick={() => setSelected(null)} aria-label="关闭详情">
                ×
              </button>
            </div>
            <h2 className="detail-title">{selected.title || '（无标题）'}</h2>
            <button type="button" className="copy-btn" onClick={handleCopy}>
              <CopyIcon size={15} />
              <span>{copied ? '已复制网址' : '复制完整网址'}</span>
            </button>
            <div className="detail-block">
              <span className="detail-label">完整网址</span>
              <p className="detail-url">{selected.url}</p>
            </div>
            <dl className="detail-list">
              <div>
                <dt>访问时间</dt>
                <dd>{formatDateTime(selected.visitTimeMs)}</dd>
              </div>
              <div>
                <dt>浏览器</dt>
                <dd>{selected.browser}</dd>
              </div>
              <div>
                <dt>浏览器配置</dt>
                <dd>{selected.profile}</dd>
              </div>
              <div>
                <dt>数据源</dt>
                <dd className="detail-source">{selected.sourceId}</dd>
              </div>
            </dl>
            <p className="detail-hint">这条记录仅来自本机索引，未访问或上传到任何网络服务。</p>
          </>
        ) : (
          <div className="detail-empty">
            <div className="detail-empty-icon">
              <ClockIcon size={26} />
            </div>
            <h3>选择一条记录</h3>
            <p>点击任意搜索结果，这里会显示标题、完整网址、访问时间和来源配置。</p>
          </div>
        )}
      </aside>
    </div>
  );
}
