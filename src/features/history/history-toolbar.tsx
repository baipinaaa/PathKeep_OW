import type { RefObject } from 'react';
import {
  CornerDownLeft,
  Loader2,
  Search,
  X,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { BrowserFilter } from './browser-filter';
import { DateFilter, type DateRangePreset } from './date-filter';
import { cn } from '@/lib/cn';
import { shortcutLabel } from '@/lib/runtime';

export function HistoryToolbar({
  queryInput,
  onQueryInputChange,
  onSubmit,
  onClearSearch,
  pending,
  searching,
  inputRef,
  range,
  customStart,
  customEnd,
  onDateChange,
  browsers,
  browser,
  onBrowserChange,
  hasFilters,
  onClearFilters,
}: {
  queryInput: string;
  onQueryInputChange: (value: string) => void;
  onSubmit: () => void;
  onClearSearch: () => void;
  pending: boolean;
  searching: boolean;
  inputRef: RefObject<HTMLInputElement | null>;
  range: DateRangePreset;
  customStart?: Date;
  customEnd?: Date;
  onDateChange: (range: DateRangePreset, start?: Date, end?: Date) => void;
  browsers: string[];
  browser: string | null;
  onBrowserChange: (value: string | null) => void;
  hasFilters: boolean;
  onClearFilters: () => void;
}) {
  return (
    <div className="flex flex-col gap-3 border-b px-7 pt-5 pb-3.5">
      <form
        className="flex flex-wrap items-center gap-2.5"
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit();
        }}
      >
        <div className="relative flex min-w-[260px] flex-1 items-center">
          <Search className="pointer-events-none absolute left-3 size-4 text-muted-foreground" />
          <Input
            ref={inputRef}
            type="search"
            value={queryInput}
            onChange={(event) => onQueryInputChange(event.target.value)}
            placeholder="搜索标题或网址，例如 github、bilibili..."
            aria-label="搜索历史记录"
            className="h-10 rounded-[10px] border-transparent bg-card pr-[196px] pl-[38px] text-[13.5px] shadow-card transition-shadow placeholder:text-muted-foreground/80 focus-visible:border-border focus-visible:ring-2 focus-visible:ring-ring/40 [&::-webkit-search-cancel-button]:hidden"
          />
          <div className="absolute right-2.5 flex items-center gap-1.5">
            {queryInput.length > 0 && (
              <button
                type="button"
                onClick={onClearSearch}
                aria-label="清除搜索"
                title="清除搜索"
                className="flex size-[22px] items-center justify-center rounded-full bg-muted text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
              >
                <X className="size-3" />
              </button>
            )}
            <Button
              type="submit"
              variant="ghost"
              size="sm"
              className={cn(
                'h-7 gap-1.5 rounded-md px-2 text-xs font-medium',
                pending
                  ? 'bg-primary text-primary-foreground hover:bg-primary/90'
                  : 'text-muted-foreground hover:text-foreground',
              )}
              title="搜索（Enter）"
            >
              {searching ? (
                <Loader2 className="size-3.5 animate-spin" />
              ) : (
                <CornerDownLeft className="size-3.5" />
              )}
              搜索
            </Button>
            <kbd className="hidden h-6 items-center rounded-md border border-border bg-background/60 px-1.5 font-mono text-[10px] text-muted-foreground sm:flex">
              {shortcutLabel('K')}
            </kbd>
          </div>
        </div>
      </form>

      <div className="flex flex-wrap items-center gap-2">
        <DateFilter
          range={range}
          customStart={customStart}
          customEnd={customEnd}
          onChange={onDateChange}
        />
        <BrowserFilter
          browsers={browsers}
          value={browser}
          onChange={onBrowserChange}
        />
        {hasFilters && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-[30px] gap-1 px-2 text-[13px] font-normal text-muted-foreground"
            onClick={onClearFilters}
          >
            <X className="size-3.5" />
            清除筛选
          </Button>
        )}
        <span className="ml-auto hidden text-[11.5px] text-muted-foreground/80 lg:inline">
          输入关键词后按 Enter 搜索
        </span>
      </div>
    </div>
  );
}
