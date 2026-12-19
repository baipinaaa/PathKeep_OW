import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import {
  endOfDay,
  format,
  isSameYear,
  startOfDay,
  subDays,
} from 'date-fns';
import { zhCN } from 'date-fns/locale';
import {
  CheckCircle2,
  Download,
  Info,
  Loader2,
  SearchX,
  Trash2,
  TriangleAlert,
  X,
} from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as api from './api';
import type { BrowserSource, HistoryItem, Stats } from './types';
import { cn } from '@/lib/cn';
import { hasTauriGuestApi } from '@/lib/runtime';
import { BrowserIcon } from '@/lib/browser-icons';
import { backdropDragRegion } from '@/components/app/drag-region';
import { Favicon } from '@/components/app/favicon';
import { NavRail, type AppView } from '@/components/app/nav-rail';
import { WindowControls, WindowDrag } from '@/components/app/window-chrome';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { DetailPanel } from '@/features/history/detail-panel';
import { HistoryToolbar } from '@/features/history/history-toolbar';
import type { DateRangePreset } from '@/features/history/date-filter';
import { SourcesView } from '@/features/sources/sources-view';

const PAGE_SIZE = 80;

type NoticeTone = 'info' | 'success' | 'error';
interface Notice {
  tone: NoticeTone;
  message: string;
}

function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  return '未知错误';
}

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '') || url;
  } catch {
    return url;
  }
}

function rangeBounds(
  range: DateRangePreset,
  start?: Date,
  end?: Date,
): { startMs?: number; endMs?: number } {
  const now = new Date();
  const todayStart = startOfDay(now);
  const todayEnd = endOfDay(now);

  switch (range) {
    case 'all':
      return {};
    case 'today':
      return {
        startMs: todayStart.getTime(),
        endMs: todayEnd.getTime(),
      };
    case 'yesterday': {
      const yesterday = subDays(todayStart, 1);
      return {
        startMs: yesterday.getTime(),
        endMs: endOfDay(yesterday).getTime(),
      };
    }
    case '7d':
      return {
        startMs: startOfDay(subDays(now, 6)).getTime(),
        endMs: todayEnd.getTime(),
      };
    case '30d':
      return {
        startMs: startOfDay(subDays(now, 29)).getTime(),
        endMs: todayEnd.getTime(),
      };
    case '90d':
      return {
        startMs: startOfDay(subDays(now, 89)).getTime(),
        endMs: todayEnd.getTime(),
      };
    case 'custom': {
      if (!start) return {};
      return {
        startMs: startOfDay(start).getTime(),
        endMs: endOfDay(end ?? start).getTime(),
      };
    }
  }
}

const dateLabels: Record<DateRangePreset, string> = {
  all: '全部时间',
  today: '今天',
  yesterday: '昨天',
  '7d': '近 7 天',
  '30d': '近 30 天',
  '90d': '近 90 天',
  custom: '自定义时间',
};

function dayLabel(dayMs: number): string {
  const day = new Date(dayMs);
  const today = startOfDay(new Date()).getTime();
  const diff = Math.round((today - dayMs) / 86_400_000);
  if (diff === 0) return '今天';
  if (diff === 1) return '昨天';
  return format(
    day,
    isSameYear(day, new Date()) ? 'M月d日 EEEE' : 'yyyy年M月d日 EEEE',
    { locale: zhCN },
  );
}

interface DayGroup {
  day: number;
  label: string;
  items: HistoryItem[];
}

function VisitRow({
  item,
  selected,
  onSelect,
  onOpen,
}: {
  item: HistoryItem;
  selected: boolean;
  onSelect: () => void;
  onOpen: () => void;
}) {
  const domain = hostOf(item.url);
  const title = item.title || item.url;

  return (
    <button
      type="button"
      data-history-id={item.id}
      onClick={onSelect}
      onDoubleClick={onOpen}
      title={`${title}\n${item.url}`}
      className={cn(
        'flex h-11 w-full shrink-0 items-center gap-3 rounded-lg px-2.5 text-left transition-colors',
        selected ? 'bg-brand-soft' : 'hover:bg-muted',
      )}
    >
      <span className="w-14 shrink-0 text-right text-[11.5px] whitespace-nowrap text-muted-foreground tabular-nums">
        {format(new Date(item.visitTimeMs), 'HH:mm')}
      </span>
      <Favicon
        domain={domain}
        className="size-[22px] rounded-[6px] text-[11px]"
      />
      <span
        className={cn(
          'min-w-0 flex-1 truncate text-[13.5px]',
          selected && 'font-medium',
        )}
      >
        {title}
      </span>
      <span className="hidden max-w-[34%] shrink-0 truncate text-xs text-muted-foreground sm:block">
        {domain}
      </span>
      <BrowserIcon
        browserName={item.browser}
        className="size-3.5 shrink-0 opacity-80"
      />
    </button>
  );
}

function HistorySkeleton() {
  return (
    <div className="px-2.5 pt-6" aria-label="正在加载历史记录">
      <Skeleton className="h-4 w-24" />
      <div className="mt-4 flex flex-col gap-2">
        {Array.from({ length: 9 }).map((_, index) => (
          <div key={index} className="flex h-11 items-center gap-3">
            <Skeleton className="h-3 w-12 shrink-0" />
            <Skeleton className="size-[22px] shrink-0 rounded-md" />
            <Skeleton
              className={cn(
                'h-3.5',
                index % 3 === 0
                  ? 'w-2/3'
                  : index % 3 === 1
                    ? 'w-1/2'
                    : 'w-3/5',
              )}
            />
          </div>
        ))}
      </div>
    </div>
  );
}

function Toast({
  notice,
  onClose,
}: {
  notice: Notice;
  onClose: () => void;
}) {
  const Icon =
    notice.tone === 'success'
      ? CheckCircle2
      : notice.tone === 'error'
        ? TriangleAlert
        : Info;

  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed bottom-5 left-1/2 z-[70] flex max-w-[min(560px,calc(100vw-48px))] -translate-x-1/2 items-start gap-2.5 rounded-xl border bg-popover/95 px-4 py-3 text-[13px] shadow-float backdrop-blur-md animate-in fade-in-0 slide-in-from-bottom-2"
    >
      <Icon
        className={cn(
          'mt-0.5 size-4 shrink-0',
          notice.tone === 'success'
            ? 'text-green'
            : notice.tone === 'error'
              ? 'text-red'
              : 'text-muted-foreground',
        )}
      />
      <span className="leading-relaxed">{notice.message}</span>
      <button
        type="button"
        onClick={onClose}
        className="ml-1 flex size-5 shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
        aria-label="关闭提示"
      >
        <X className="size-3.5" />
      </button>
    </div>
  );
}

export default function App() {
  const [view, setView] = useState<AppView>('history');
  const [queryInput, setQueryInput] = useState('');
  const [query, setQuery] = useState('');
  const [browser, setBrowser] = useState<string | null>(null);
  const [range, setRange] = useState<DateRangePreset>('all');
  const [customStart, setCustomStart] = useState<Date | undefined>(undefined);
  const [customEnd, setCustomEnd] = useState<Date | undefined>(undefined);
  const [sources, setSources] = useState<BrowserSource[]>([]);
  const [stats, setStats] = useState<Stats | null>(null);
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [total, setTotal] = useState(0);
  const [selected, setSelected] = useState<HistoryItem | null>(null);
  const [initializing, setInitializing] = useState(true);
  const [scanning, setScanning] = useState(false);
  const [searching, setSearching] = useState(false);
  const [importing, setImporting] = useState(false);
  const [clearing, setClearing] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [refreshTick, setRefreshTick] = useState(0);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [copied, setCopied] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);

  const inputRef = useRef<HTMLInputElement>(null);
  const seqRef = useRef(0);
  const copiedTimer = useRef<number | undefined>(undefined);

  const bounds = useMemo(
    () => rangeBounds(range, customStart, customEnd),
    [range, customStart, customEnd],
  );

  const browsers = useMemo(
    () =>
      Array.from(new Set(sources.map((source) => source.browser))).sort(
        (left, right) => left.localeCompare(right, 'zh-CN'),
      ),
    [sources],
  );

  const hasFilters = Boolean(browser || range !== 'all');
  const pending = queryInput.trim() !== query.trim();

  useEffect(() => {
    if (!hasTauriGuestApi()) return;
    // 窗口默认隐藏，等 React 首次提交并绘制后再显示，避免启动时只看到透明边框。
    const timer = window.setTimeout(() => {
      const win = getCurrentWindow();
      void win
        .show()
        .then(() => win.setFocus())
        .catch(() => undefined);
    }, 80);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    let cancelled = false;
    const init = async () => {
      setScanning(true);
      try {
        const [nextSources, nextStats] = await Promise.all([
          api.scanSources(),
          api.getStats(),
        ]);
        if (cancelled) return;
        setSources(nextSources);
        setStats(nextStats);
      } catch (error) {
        if (!cancelled) {
          setNotice({
            tone: 'error',
            message: `初始化失败：${errorMessage(error)}`,
          });
        }
      } finally {
        if (!cancelled) {
          setInitializing(false);
          setScanning(false);
        }
      }
    };
    void init();
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const seq = ++seqRef.current;
    setSearching(true);
    setSelected(null);
    void api
      .searchHistory({
        query: query.trim() || undefined,
        browser: browser ?? undefined,
        startMs: bounds.startMs,
        endMs: bounds.endMs,
        limit: PAGE_SIZE,
        offset: 0,
      })
      .then((page) => {
        if (seq !== seqRef.current) return;
        setItems(page.items);
        setTotal(page.total);
      })
      .catch((error) => {
        if (seq !== seqRef.current) return;
        setItems([]);
        setTotal(0);
        setNotice({
          tone: 'error',
          message: `读取历史记录失败：${errorMessage(error)}`,
        });
      })
      .finally(() => {
        if (seq === seqRef.current) setSearching(false);
      });
  }, [query, browser, bounds.startMs, bounds.endMs, refreshTick]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 5000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  useEffect(() => {
    setCopied(false);
  }, [selected?.id]);

  useEffect(
    () => () => {
      if (copiedTimer.current) window.clearTimeout(copiedTimer.current);
    },
    [],
  );

  const openItem = useCallback(async (item: HistoryItem) => {
    try {
      await api.openExternalUrl(item.url);
    } catch (error) {
      setNotice({
        tone: 'error',
        message: `无法打开链接：${errorMessage(error)}`,
      });
    }
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setView('history');
        window.requestAnimationFrame(() => {
          inputRef.current?.focus();
          inputRef.current?.select();
        });
        return;
      }

      if (event.key === 'Escape') {
        if (confirmClear) {
          setConfirmClear(false);
          return;
        }
        if (selected) setSelected(null);
        return;
      }

      const target = event.target;
      const typing =
        target instanceof HTMLElement &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable);

      if (typing || view !== 'history') return;

      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        if (items.length === 0) return;
        event.preventDefault();
        const currentIndex = selected
          ? items.findIndex((item) => item.id === selected.id)
          : -1;
        let nextIndex: number;
        if (event.key === 'ArrowDown') {
          nextIndex = currentIndex < 0 ? 0 : Math.min(currentIndex + 1, items.length - 1);
        } else {
          nextIndex = currentIndex < 0 ? items.length - 1 : Math.max(currentIndex - 1, 0);
        }
        const next = items[nextIndex];
        setSelected(next);
        window.requestAnimationFrame(() => {
          document
            .querySelector<HTMLElement>(`[data-history-id="${next.id}"]`)
            ?.scrollIntoView({ block: 'nearest' });
        });
        return;
      }

      if (event.key === 'Enter' && selected) {
        event.preventDefault();
        void openItem(selected);
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [items, selected, view, confirmClear, openItem]);

  const groups = useMemo<DayGroup[]>(() => {
    const nextGroups: DayGroup[] = [];
    for (const item of items) {
      const day = startOfDay(new Date(item.visitTimeMs)).getTime();
      const last = nextGroups[nextGroups.length - 1];
      if (last && last.day === day) {
        last.items.push(item);
      } else {
        nextGroups.push({ day, label: dayLabel(day), items: [item] });
      }
    }
    return nextGroups;
  }, [items]);

  const selectedSource = selected
    ? sources.find((source) => source.id === selected.sourceId) ?? null
    : null;

  const submitSearch = () => {
    const next = queryInput.trim();
    if (next === query) setRefreshTick((tick) => tick + 1);
    else setQuery(next);
  };

  const clearSearch = () => {
    setQueryInput('');
    setQuery('');
    inputRef.current?.focus();
  };

  const clearFilters = () => {
    setBrowser(null);
    setRange('all');
    setCustomStart(undefined);
    setCustomEnd(undefined);
  };

  const rescanSources = async () => {
    if (scanning || importing) return;
    setScanning(true);
    try {
      const [nextSources, nextStats] = await Promise.all([
        api.scanSources(),
        api.getStats(),
      ]);
      setSources(nextSources);
      setStats(nextStats);
      setNotice({
        tone: 'success',
        message: `已重新扫描到 ${nextSources.length} 个浏览器配置`,
      });
    } catch (error) {
      setNotice({
        tone: 'error',
        message: `重新扫描失败：${errorMessage(error)}`,
      });
    } finally {
      setScanning(false);
    }
  };

  const handleImport = async () => {
    if (importing || scanning) return;
    setImporting(true);
    try {
      const summary = await api.importBrowserHistory();
      const [nextSources, nextStats] = await Promise.all([
        api.scanSources(),
        api.getStats(),
      ]);
      setSources(nextSources);
      setStats(nextStats);
      if (
        browser &&
        !nextSources.some((source) => source.browser === browser)
      ) {
        setBrowser(null);
      }
      setSelected(null);
      setRefreshTick((tick) => tick + 1);
      const errorSuffix =
        summary.errors.length > 0
          ? `，另有 ${summary.errors.length} 个来源读取失败`
          : '';
      setNotice({
        tone: summary.errors.length > 0 ? 'error' : 'success',
        message: `已扫描 ${summary.sourcesScanned} 个来源，导入 ${summary.visitsAdded.toLocaleString('zh-CN')} 条访问记录${errorSuffix}`,
      });
    } catch (error) {
      setNotice({
        tone: 'error',
        message: `读取浏览器历史失败：${errorMessage(error)}`,
      });
    } finally {
      setImporting(false);
    }
  };

  const handleConfirmClear = async () => {
    if (clearing) return;
    setClearing(true);
    try {
      await api.clearLocalIndex();
      const [nextSources, nextStats] = await Promise.all([
        api.scanSources(),
        api.getStats(),
      ]);
      setSources(nextSources);
      setStats(nextStats);
      setItems([]);
      setTotal(0);
      setSelected(null);
      setConfirmClear(false);
      setRefreshTick((tick) => tick + 1);
      setNotice({
        tone: 'success',
        message: '已清空本地索引，浏览器原始历史未受影响',
      });
    } catch (error) {
      setNotice({
        tone: 'error',
        message: `清空索引失败：${errorMessage(error)}`,
      });
    } finally {
      setClearing(false);
    }
  };

  const handleLoadMore = async () => {
    if (loadingMore || searching || items.length >= total) return;
    const seq = seqRef.current;
    setLoadingMore(true);
    try {
      const page = await api.searchHistory({
        query: query.trim() || undefined,
        browser: browser ?? undefined,
        startMs: bounds.startMs,
        endMs: bounds.endMs,
        limit: PAGE_SIZE,
        offset: items.length,
      });
      if (seq !== seqRef.current) return;
      setItems((previous) => [...previous, ...page.items]);
      setTotal(page.total);
    } catch (error) {
      if (seq === seqRef.current) {
        setNotice({
          tone: 'error',
          message: `加载更多失败：${errorMessage(error)}`,
        });
      }
    } finally {
      if (seq === seqRef.current) setLoadingMore(false);
    }
  };

  const handleCopy = async () => {
    if (!selected) return;
    try {
      await navigator.clipboard.writeText(selected.url);
      setCopied(true);
      if (copiedTimer.current) window.clearTimeout(copiedTimer.current);
      copiedTimer.current = window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setNotice({
        tone: 'error',
        message: '复制失败，请手动选择网址复制',
      });
    }
  };

  const dragProps = backdropDragRegion();
  const filterSummary = `${browser ?? '全部浏览器'} · ${dateLabels[range]}${
    query ? ` · “${query}”` : ''
  }`;

  return (
    <div
      {...dragProps}
      className="relative flex h-full bg-window backdrop-blur-[40px] backdrop-saturate-[1.4] transition-colors duration-300"
    >
      <WindowControls />
      <WindowDrag />
      <NavRail view={view} onChangeView={setView} />

      <main className="mt-8 mr-2.5 mb-2.5 flex min-w-0 flex-1 flex-col overflow-hidden rounded-xl border bg-panel shadow-card backdrop-blur-2xl">
        {view === 'sources' ? (
          <SourcesView
            sources={sources}
            stats={stats}
            importing={importing}
            scanning={scanning}
            onImport={() => void handleImport()}
            onRescan={() => void rescanSources()}
            onClear={() => setConfirmClear(true)}
          />
        ) : (
          <div className="flex min-h-0 flex-1 flex-col">
            <HistoryToolbar
              queryInput={queryInput}
              onQueryInputChange={setQueryInput}
              onSubmit={submitSearch}
              onClearSearch={clearSearch}
              pending={pending}
              searching={searching}
              inputRef={inputRef}
              range={range}
              customStart={customStart}
              customEnd={customEnd}
              onDateChange={(nextRange, start, end) => {
                setRange(nextRange);
                setCustomStart(start);
                setCustomEnd(end);
              }}
              browsers={browsers}
              browser={browser}
              onBrowserChange={setBrowser}
              hasFilters={hasFilters}
              onClearFilters={clearFilters}
            />

            <div className="flex min-h-0 flex-1">
              <section className="flex min-w-0 flex-1 flex-col">
                <div className="flex min-h-[38px] items-center justify-between gap-2 px-7 pt-3.5 pb-1.5 text-[13px] text-muted-foreground">
                  <div className="flex shrink-0 items-center gap-2">
                    <span>历史记录</span>
                    <span className="rounded-full bg-muted px-2 py-0.5 text-[11px] font-medium tabular-nums">
                      {total.toLocaleString('zh-CN')} 条
                    </span>
                  </div>
                  <span className="truncate text-xs text-muted-foreground/80">
                    {filterSummary}
                  </span>
                </div>

                <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-3 thin-scrollbar">
                  {initializing || (searching && items.length === 0) ? (
                    <HistorySkeleton />
                  ) : items.length === 0 ? (
                    <div className="flex min-h-[300px] flex-col items-center justify-center px-6 py-12 text-center">
                      <div className="mb-3 flex size-11 items-center justify-center rounded-full bg-muted text-muted-foreground">
                        <SearchX className="size-5" strokeWidth={1.75} />
                      </div>
                      <h3 className="text-[14px] font-medium">
                        {hasFilters || query
                          ? '没有找到匹配的历史记录'
                          : '还没有导入历史记录'}
                      </h3>
                      <p className="mt-1.5 max-w-[380px] text-xs leading-relaxed text-muted-foreground">
                        {hasFilters || query
                          ? '试试更换搜索关键词，或者清除时间与浏览器筛选。'
                          : '读取本机 Chrome、Edge、Firefox 等浏览器的历史记录，建立只保存在本地的搜索索引。'}
                      </p>
                      {hasFilters || query ? (
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="mt-4 h-9 bg-card/70 px-3 text-[13px]"
                          onClick={() => {
                            clearFilters();
                            clearSearch();
                          }}
                        >
                          清除筛选与搜索
                        </Button>
                      ) : (
                        <Button
                          type="button"
                          size="sm"
                          className="mt-4 h-9 gap-2 px-4 text-[13px]"
                          onClick={() => void handleImport()}
                          disabled={importing}
                        >
                          {importing ? (
                            <Loader2 className="size-3.5 animate-spin" />
                          ) : (
                            <Download className="size-3.5" />
                          )}
                          读取浏览器历史
                        </Button>
                      )}
                    </div>
                  ) : (
                    <>
                      {groups.map((group) => (
                        <div key={group.day} className="pb-1">
                          <div className="flex h-9 items-end gap-2.5 px-2.5 pt-2 pb-2">
                            <h3 className="text-[14px] font-semibold tracking-tight">
                              {group.label}
                            </h3>
                            <span className="pb-0.5 text-[11.5px] text-muted-foreground">
                              {group.items.length} 条
                            </span>
                          </div>
                          <div className="flex flex-col gap-0.5">
                            {group.items.map((item) => (
                              <VisitRow
                                key={item.id}
                                item={item}
                                selected={selected?.id === item.id}
                                onSelect={() => setSelected(item)}
                                onOpen={() => void openItem(item)}
                              />
                            ))}
                          </div>
                        </div>
                      ))}

                      <div className="flex items-center justify-center gap-3 px-2.5 py-4 text-xs text-muted-foreground">
                        {items.length < total ? (
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="h-8 gap-2 bg-card/60 px-4 text-[12.5px] font-normal"
                            onClick={() => void handleLoadMore()}
                            disabled={loadingMore || searching}
                          >
                            {loadingMore && (
                              <Loader2 className="size-3.5 animate-spin" />
                            )}
                            加载更多（还有 {(total - items.length).toLocaleString('zh-CN')} 条）
                          </Button>
                        ) : (
                          <span>已显示全部 {total.toLocaleString('zh-CN')} 条记录</span>
                        )}
                      </div>
                    </>
                  )}
                </div>
              </section>

              <aside
                inert={!selected}
                aria-hidden={!selected}
                className={cn(
                  'shrink-0 overflow-hidden transition-[width] duration-200 ease-out motion-reduce:transition-none',
                  selected ? 'w-80' : 'w-0',
                )}
              >
                {selected && (
                  <div className="h-full w-80 border-l">
                    <DetailPanel
                      item={selected}
                      sourcePath={selectedSource?.dbPath ?? selected.sourceId}
                      copied={copied}
                      onClose={() => setSelected(null)}
                      onCopy={() => void handleCopy()}
                      onOpen={() => void openItem(selected)}
                    />
                  </div>
                )}
              </aside>
            </div>
          </div>
        )}
      </main>

      {notice && (
        <Toast notice={notice} onClose={() => setNotice(null)} />
      )}

      {confirmClear && (
        <div
          className="fixed inset-0 z-[80] flex items-center justify-center bg-black/30 p-6 backdrop-blur-[2px]"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) setConfirmClear(false);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="clear-index-title"
            className="w-full max-w-[400px] rounded-2xl border bg-popover p-5 shadow-float animate-in fade-in-0 zoom-in-95"
          >
            <div className="flex items-start gap-3">
              <div className="flex size-9 shrink-0 items-center justify-center rounded-full bg-red/10 text-red">
                <Trash2 className="size-4" />
              </div>
              <div className="min-w-0 flex-1">
                <h2
                  id="clear-index-title"
                  className="text-[15px] font-semibold"
                >
                  清空本地索引？
                </h2>
                <p className="mt-1.5 text-[13px] leading-relaxed text-muted-foreground">
                  这会删除 PathKeep Lite 的本地索引数据，但不会修改或删除浏览器原始历史。清空后需要重新读取浏览器历史。
                </p>
              </div>
            </div>
            <div className="mt-5 flex justify-end gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 px-3 text-[13px]"
                onClick={() => setConfirmClear(false)}
                disabled={clearing}
              >
                取消
              </Button>
              <Button
                type="button"
                variant="destructive"
                size="sm"
                className="h-9 gap-2 px-3 text-[13px]"
                onClick={() => void handleConfirmClear()}
                disabled={clearing}
              >
                {clearing && <Loader2 className="size-3.5 animate-spin" />}
                清空索引
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
