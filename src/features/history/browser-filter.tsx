import { Check, ChevronDown, Globe } from 'lucide-react';
import { BrowserIcon } from '@/lib/browser-icons';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/cn';

export function BrowserFilter({
  browsers,
  value,
  onChange,
}: {
  browsers: string[];
  value: string | null;
  onChange: (value: string | null) => void;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className={cn(
            'h-[30px] gap-1.5 bg-card px-2.5 font-normal shadow-card',
            value && 'border-foreground/25 text-foreground',
          )}
        >
          {value ? (
            <BrowserIcon browserName={value} className="size-3.5" />
          ) : (
            <Globe className="size-3.5 text-muted-foreground" />
          )}
          <span>{value ?? '全部浏览器'}</span>
          <ChevronDown className="size-3.5 text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-[210px]">
        <DropdownMenuLabel className="px-2 py-1.5 text-[11px] font-medium text-muted-foreground">
          按浏览器筛选
        </DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={value ?? '__all__'}
          onValueChange={(next) => onChange(next === '__all__' ? null : next)}
        >
          <DropdownMenuRadioItem value="__all__" className="gap-2 text-[13px]">
            <Globe className="size-3.5 text-muted-foreground" />
            <span className="flex-1">全部浏览器</span>
          </DropdownMenuRadioItem>
          {browsers.length > 0 && <DropdownMenuSeparator />}
          {browsers.map((browser) => (
            <DropdownMenuRadioItem
              key={browser}
              value={browser}
              className="gap-2 text-[13px]"
            >
              <BrowserIcon browserName={browser} className="size-3.5" />
              <span className="flex-1">{browser}</span>
              {value === browser && <Check className="size-3.5" />}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
        {browsers.length === 0 && (
          <p className="px-2 pb-1.5 text-[12px] text-muted-foreground">
            尚未发现浏览器来源
          </p>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
