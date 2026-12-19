import { format } from 'date-fns';
import { zhCN } from 'date-fns/locale';
import {
  Clock3,
  Download,
  History,
  Layers,
  Loader2,
  RefreshCw,
  Trash2,
} from 'lucide-react';
import { BrowserIcon } from '@/lib/browser-icons';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/cn';
import type { BrowserSource, Stats } from '@/types';

function formatMs(ms?: number | null): string {
  if (!ms) return '—';
  return format(new Date(ms), 'yyyy/MM/dd HH:mm', { locale: zhCN });
}

function StatCard({
  icon: Icon,
  label,
  value,
}: {
  icon: typeof History;
  label: string;
  value: string;
}) {
  return (
    <div className="rounded-xl border border-border/70 bg-card/60 p-4 shadow-card backdrop-blur-sm">
      <div className="flex items-center gap-2 text-[12px] text-muted-foreground">
        <Icon className="size-3.5" />
        {label}
      </div>
      <div className="mt-2 text-[22px] leading-none font-semibold tracking-tight tabular-nums">
        {value}
      </div>
    </div>
  );
}

export function SourcesView({
  sources,
  stats,
  importing,
  scanning,
  onImport,
  onRescan,
  onClear,
}: {
  sources: BrowserSource[];
  stats: Stats | null;
  importing: boolean;
  scanning: boolean;
  onImport: () => void;
  onRescan: () => void;
  onClear: () => void;
}) {
  const busy = importing || scanning;
  const hasIndex = (stats?.totalVisits ?? 0) > 0;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex flex-wrap items-start justify-between gap-4 border-b px-7 pt-6 pb-5">
        <div>
          <h1 className="text-[20px] leading-tight font-semibold tracking-tight">
            浏览器来源
          </h1>
          <p className="mt-1.5 max-w-[520px] text-[13px] leading-relaxed text-muted-foreground">
            发现本机 Chrome、Edge、Brave、Chromium、Vivaldi 与 Firefox 的历史数据库，并将记录导入本地索引。
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-9 gap-2 bg-card/70 px-3 text-[13px] shadow-card"
            onClick={onRescan}
            disabled={busy}
          >
            <RefreshCw
              className={cn('size-3.5', scanning && 'animate-spin')}
            />
            重新扫描
          </Button>
          <Button
            type="button"
            size="sm"
            className="h-9 gap-2 px-4 text-[13px]"
            onClick={onImport}
            disabled={busy}
          >
            {importing ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Download className="size-3.5" />
            )}
            {importing ? '正在读取…' : '读取浏览器历史'}
          </Button>
        </div>
      </header>

      <div className="min-h-0 flex-1 overflow-y-auto px-7 py-5 thin-scrollbar">
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          <StatCard
            icon={History}
            label="总访问记录"
            value={stats ? stats.totalVisits.toLocaleString('zh-CN') : '—'}
          />
          <StatCard
            icon={Layers}
            label="来源配置"
            value={String(sources.length)}
          />
          <StatCard
            icon={Clock3}
            label="最早记录"
            value={formatMs(stats?.earliestMs)}
          />
          <StatCard
            icon={Clock3}
            label="最新记录"
            value={formatMs(stats?.latestMs)}
          />
        </div>

        <div className="mt-7 flex items-center justify-between gap-2">
          <h2 className="text-[13px] font-semibold text-foreground/90">
            发现的本机浏览器
          </h2>
          <span className="text-xs text-muted-foreground">
            {sources.length > 0
              ? `共 ${sources.length} 个配置`
              : '尚未发现来源'}
          </span>
        </div>

        {sources.length > 0 ? (
          <div className="mt-3 flex flex-col gap-2.5">
            {sources.map((source) => (
              <div
                key={source.id}
                className="flex items-start gap-3.5 rounded-xl border border-border/70 bg-card/55 p-4 shadow-card backdrop-blur-sm"
              >
                <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-border/60 bg-background/60 shadow-card">
                  <BrowserIcon
                    browserName={source.browser}
                    className="size-5"
                  />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[14px] font-medium">
                      {source.browser}
                    </span>
                    <span className="rounded-full bg-muted px-2 py-0.5 text-[11px] text-muted-foreground">
                      {source.profile}
                    </span>
                  </div>
                  <p className="mt-1.5 font-mono text-[11.5px] leading-relaxed break-all text-muted-foreground">
                    {source.dbPath}
                  </p>
                </div>
                <div className="shrink-0 text-right text-xs text-muted-foreground">
                  <div className="font-medium text-foreground tabular-nums">
                    {source.importedCount.toLocaleString('zh-CN')} 条
                  </div>
                  <div className="mt-1 whitespace-nowrap">
                    {source.lastImportMs
                      ? format(new Date(source.lastImportMs), 'M月d日 HH:mm', {
                          locale: zhCN,
                        })
                      : '尚未导入'}
                  </div>
                </div>
              </div>
            ))}
          </div>
        ) : (
          <div className="mt-3 flex flex-col items-center justify-center rounded-xl border border-dashed border-border bg-card/35 px-6 py-12 text-center">
            <div className="mb-3 flex size-11 items-center justify-center rounded-full bg-muted text-muted-foreground">
              <Layers className="size-5" strokeWidth={1.75} />
            </div>
            <h3 className="text-[14px] font-medium">还没有发现浏览器历史</h3>
            <p className="mt-1.5 max-w-[420px] text-xs leading-relaxed text-muted-foreground">
              请确认本机已安装受支持的浏览器并产生过浏览记录，然后点击“读取浏览器历史”导入。
            </p>
            <Button
              type="button"
              size="sm"
              className="mt-4 h-9 gap-2 px-4 text-[13px]"
              onClick={onImport}
              disabled={busy}
            >
              {importing ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : (
                <Download className="size-3.5" />
              )}
              读取浏览器历史
            </Button>
          </div>
        )}

        <div className="mt-8 flex flex-wrap items-center justify-between gap-4 rounded-xl border border-border/70 bg-card/40 p-4">
          <div>
            <div className="flex items-center gap-2 text-[13px] font-medium">
              <Trash2 className="size-3.5 text-muted-foreground" />
              清空本地索引
            </div>
            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
              只删除 PathKeep Lite 保存的本地索引，不会修改或删除浏览器原始历史。
            </p>
          </div>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-9 gap-2 border-red/30 bg-card/50 px-3 text-[13px] text-red hover:bg-red/10 hover:text-red"
            onClick={onClear}
            disabled={!hasIndex}
          >
            <Trash2 className="size-3.5" />
            清空索引
          </Button>
        </div>
      </div>
    </div>
  );
}
