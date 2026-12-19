import { History, Layers, Monitor, Moon, Sun } from 'lucide-react';
import type { ThemePreference } from '@/lib/theme';
import { useTheme } from '@/lib/theme';
import { cn } from '@/lib/cn';
import { BrandMark } from './brand-mark';
import { backdropDragRegion } from './drag-region';

export type AppView = 'history' | 'sources';

const themeLabels: Record<ThemePreference, string> = {
  light: '浅色',
  dark: '深色',
  system: '跟随系统',
};

const nextTheme: Record<ThemePreference, ThemePreference> = {
  light: 'dark',
  dark: 'system',
  system: 'light',
};

function RailItem({
  active,
  label,
  icon: Icon,
  onClick,
}: {
  active: boolean;
  label: string;
  icon: typeof History;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={label}
      aria-label={label}
      aria-current={active ? 'page' : undefined}
      className={cn(
        'flex h-[54px] w-[60px] shrink-0 flex-col items-center justify-center gap-1 rounded-xl text-muted-foreground transition-colors hover:text-foreground',
        active ? 'bg-card text-foreground shadow-card' : 'hover:bg-muted',
      )}
    >
      <Icon className="size-5" strokeWidth={1.75} />
      <span className="text-[11px] leading-none font-medium">{label}</span>
    </button>
  );
}

export function NavRail({
  view,
  onChangeView,
}: {
  view: AppView;
  onChangeView: (view: AppView) => void;
}) {
  const { preference, setPreference } = useTheme();
  const dragProps = backdropDragRegion();
  const ThemeIcon =
    preference === 'light' ? Sun : preference === 'dark' ? Moon : Monitor;

  return (
    <nav className="flex w-[76px] shrink-0 flex-col items-center gap-1 pb-3">
      <div
        {...dragProps}
        className="flex h-11 w-full shrink-0 items-end justify-center pb-1.5"
      >
        <div className="pointer-events-none flex size-9 items-center justify-center rounded-xl border border-border/70 bg-card shadow-card">
          <BrandMark className="size-6" />
        </div>
      </div>

      <div
        {...dragProps}
        className="flex w-full flex-1 flex-col items-center gap-1 pt-1"
      >
        <RailItem
          active={view === 'history'}
          label="历史"
          icon={History}
          onClick={() => onChangeView('history')}
        />
        <RailItem
          active={view === 'sources'}
          label="来源"
          icon={Layers}
          onClick={() => onChangeView('sources')}
        />
      </div>

      <div {...dragProps} className="flex w-full flex-col items-center">
        <button
          type="button"
          onClick={() => setPreference(nextTheme[preference])}
          title={`主题：${themeLabels[preference]}（点击切换）`}
          aria-label={`主题：${themeLabels[preference]}，点击切换`}
          className="flex h-12 w-[60px] flex-col items-center justify-center gap-1 rounded-xl text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
        >
          <ThemeIcon className="size-4" strokeWidth={1.75} />
          <span className="text-[10px] leading-none">
            {themeLabels[preference]}
          </span>
        </button>
      </div>
    </nav>
  );
}
