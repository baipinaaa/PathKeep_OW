import { useState } from 'react';
import { format, isSameDay, isSameYear } from 'date-fns';
import { zhCN } from 'date-fns/locale';
import type { DateRange } from 'react-day-picker';
import {
  Calendar as CalendarIcon,
  Check,
  ChevronDown,
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Calendar } from '@/components/ui/calendar';
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover';
import { Separator } from '@/components/ui/separator';
import { cn } from '@/lib/cn';

export type DateRangePreset =
  | 'all'
  | 'today'
  | 'yesterday'
  | '7d'
  | '30d'
  | '90d'
  | 'custom';

const presets: { value: DateRangePreset; label: string }[] = [
  { value: 'all', label: '全部时间' },
  { value: 'today', label: '今天' },
  { value: 'yesterday', label: '昨天' },
  { value: '7d', label: '近 7 天' },
  { value: '30d', label: '近 30 天' },
  { value: '90d', label: '近 90 天' },
];

function formatDay(date: Date): string {
  return format(date, isSameYear(date, new Date()) ? 'M月d日' : 'yyyy年M月d日', {
    locale: zhCN,
  });
}

function presetLabel(range: DateRangePreset, start?: Date, end?: Date): string {
  if (range === 'custom') {
    if (!start) return '自定义时间';
    if (end && !isSameDay(start, end)) {
      return `${formatDay(start)} – ${formatDay(end)}`;
    }
    return formatDay(start);
  }
  return presets.find((preset) => preset.value === range)?.label ?? '全部时间';
}

export function DateFilter({
  range,
  customStart,
  customEnd,
  onChange,
}: {
  range: DateRangePreset;
  customStart?: Date;
  customEnd?: Date;
  onChange: (range: DateRangePreset, start?: Date, end?: Date) => void;
}) {
  const [open, setOpen] = useState(false);
  const [showCustom, setShowCustom] = useState(false);
  const [draft, setDraft] = useState<DateRange | undefined>(undefined);

  const handleOpenChange = (nextOpen: boolean) => {
    setOpen(nextOpen);
    if (nextOpen) {
      setShowCustom(range === 'custom');
      setDraft(
        customStart
          ? { from: customStart, to: customEnd ?? customStart }
          : undefined,
      );
    }
  };

  const startCustom = () => {
    setShowCustom(true);
    setDraft(
      customStart ? { from: customStart, to: customEnd ?? customStart } : undefined,
    );
  };

  const applyCustom = () => {
    if (!draft?.from) return;
    const end = draft.to ?? draft.from;
    onChange('custom', draft.from, end);
    setOpen(false);
  };

  const label = presetLabel(range, customStart, customEnd);

  return (
    <Popover open={open} onOpenChange={handleOpenChange}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className={cn(
            'h-[30px] gap-1.5 bg-card px-2.5 font-normal shadow-card',
            range !== 'all' && 'border-foreground/25 text-foreground',
          )}
        >
          <CalendarIcon className="size-3.5 text-muted-foreground" />
          <span>{label}</span>
          <ChevronDown className="size-3.5 text-muted-foreground" />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-auto p-1">
        {!showCustom ? (
          <div className="flex w-[200px] flex-col">
            {presets.map((preset) => (
              <button
                key={preset.value}
                type="button"
                onClick={() => {
                  onChange(preset.value);
                  setOpen(false);
                }}
                className={cn(
                  'flex h-8 items-center gap-2 rounded-md px-2 text-left text-[13px] transition-colors hover:bg-muted',
                  range === preset.value && 'font-medium text-foreground',
                )}
              >
                <span className="flex-1">{preset.label}</span>
                {range === preset.value && <Check className="size-4" />}
              </button>
            ))}
            <Separator className="my-1" />
            <button
              type="button"
              onClick={startCustom}
              className={cn(
                'flex h-8 items-center gap-2 rounded-md px-2 text-left text-[13px] transition-colors hover:bg-muted',
                range === 'custom' && 'font-medium text-foreground',
              )}
            >
              <CalendarIcon className="size-4 text-muted-foreground" />
              <span className="flex-1">自定义时间</span>
              {range === 'custom' && <Check className="size-4" />}
            </button>
          </div>
        ) : (
          <div className="flex flex-col">
            <Calendar
              mode="range"
              selected={draft}
              onSelect={(next) => setDraft(next)}
              numberOfMonths={1}
              locale={zhCN}
              disabled={{ after: new Date() }}
            />
            <Separator />
            <div className="flex items-center justify-between gap-2 px-1 pt-1.5 pb-1">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-8 px-2.5 text-[13px] font-normal"
                onClick={() => setShowCustom(false)}
              >
                返回
              </Button>
              <Button
                type="button"
                size="sm"
                className="h-8 px-3 text-[13px]"
                disabled={!draft?.from}
                onClick={applyCustom}
              >
                应用
              </Button>
            </div>
          </div>
        )}
      </PopoverContent>
    </Popover>
  );
}
