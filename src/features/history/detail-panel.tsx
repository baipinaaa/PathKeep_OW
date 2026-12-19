import type { ReactNode } from 'react';
import { format } from 'date-fns';
import { zhCN } from 'date-fns/locale';
import {
  Check,
  Clock3,
  Copy,
  Database,
  ExternalLink,
  Globe2,
  ShieldCheck,
  UserRound,
  X,
  type LucideIcon,
} from 'lucide-react';
import { BrowserIcon } from '@/lib/browser-icons';
import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { Favicon } from '@/components/app/favicon';
import { cn } from '@/lib/cn';
import type { HistoryItem } from '@/types';

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '') || url;
  } catch {
    return url;
  }
}

function Field({
  icon: Icon,
  label,
  children,
}: {
  icon: LucideIcon;
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-start gap-2.5">
      <Icon className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1">
        <div className="text-[11px] font-medium text-muted-foreground">
          {label}
        </div>
        <div className="mt-0.5 text-[13px] break-words text-foreground/90">
          {children}
        </div>
      </div>
    </div>
  );
}

export function DetailPanel({
  item,
  sourcePath,
  copied,
  onClose,
  onCopy,
  onOpen,
}: {
  item: HistoryItem;
  sourcePath: string;
  copied: boolean;
  onClose: () => void;
  onCopy: () => void;
  onOpen: () => void;
}) {
  const title = item.title || item.url;
  const domain = hostOf(item.url);

  return (
    <div className="flex h-full w-80 flex-col gap-[18px] overflow-y-auto p-6 thin-scrollbar">
      <div className="flex items-start gap-3">
        <Favicon
          domain={domain}
          className="size-9 rounded-[9px] text-[15px]"
        />
        <div className="min-w-0 flex-1">
          <h2 className="text-[15px] leading-snug font-semibold break-words">
            {title}
          </h2>
          <p className="mt-1 font-mono text-xs leading-relaxed break-all text-muted-foreground">
            {item.url}
          </p>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          className="-mt-1 -mr-1 size-7 shrink-0 text-muted-foreground"
          onClick={onClose}
          aria-label="关闭详情"
          title="关闭详情"
        >
          <X className="size-4" />
        </Button>
      </div>

      <div className="flex gap-2">
        <Button
          type="button"
          className="h-[34px] flex-1 gap-2 text-[13px]"
          onClick={onOpen}
        >
          <ExternalLink className="size-3.5" />
          在浏览器中打开
        </Button>
        <Button
          type="button"
          variant="outline"
          className={cn(
            'h-[34px] gap-1.5 bg-card/70 px-3 text-[13px]',
            copied && 'border-green/40 text-green',
          )}
          onClick={onCopy}
        >
          {copied ? (
            <Check className="size-3.5" />
          ) : (
            <Copy className="size-3.5" />
          )}
          {copied ? '已复制' : '复制网址'}
        </Button>
      </div>

      <Separator />

      <div className="flex flex-col gap-3.5">
        <Field icon={Clock3} label="访问时间">
          {format(new Date(item.visitTimeMs), 'yyyy年M月d日 HH:mm:ss', {
            locale: zhCN,
          })}
        </Field>
        <Field icon={Globe2} label="浏览器">
          <span className="inline-flex items-center gap-1.5">
            <BrowserIcon browserName={item.browser} className="size-3.5" />
            {item.browser}
          </span>
        </Field>
        <Field icon={UserRound} label="浏览器配置">
          {item.profile}
        </Field>
        <Field icon={Database} label="数据源">
          <span className="font-mono text-[11.5px] leading-relaxed break-all text-muted-foreground">
            {sourcePath || item.sourceId}
          </span>
        </Field>
      </div>

      <div className="mt-auto rounded-lg border border-border/70 bg-card/50 p-3 text-xs leading-relaxed text-muted-foreground">
        <div className="mb-1 flex items-center gap-1.5 font-medium text-foreground/80">
          <ShieldCheck className="size-3.5 text-green" />
          本地历史记录
        </div>
        这条记录仅来自本机浏览器历史索引，未访问或上传到任何网络服务。
      </div>
    </div>
  );
}
