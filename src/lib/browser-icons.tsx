import braveIconUrl from '../assets/browser-icons/brave.svg';
import chromeIconUrl from '../assets/browser-icons/chrome.png';
import chromiumIconUrl from '../assets/browser-icons/chromium.png';
import edgeIconUrl from '../assets/browser-icons/edge.png';
import firefoxIconUrl from '../assets/browser-icons/firefox.svg';
import vivaldiIconUrl from '../assets/browser-icons/vivaldi.png';
import { Globe } from 'lucide-react';
import { cn } from '@/lib/cn';

const icons = {
  brave: braveIconUrl,
  chrome: chromeIconUrl,
  chromium: chromiumIconUrl,
  edge: edgeIconUrl,
  firefox: firefoxIconUrl,
  vivaldi: vivaldiIconUrl,
} as const;

type IconKey = keyof typeof icons;

function iconKey(browserName: string): IconKey | null {
  const name = browserName.toLowerCase();
  if (name.includes('edge')) return 'edge';
  if (name.includes('vivaldi')) return 'vivaldi';
  if (name.includes('brave')) return 'brave';
  if (name.includes('chromium')) return 'chromium';
  if (name.includes('chrome')) return 'chrome';
  if (name.includes('firefox')) return 'firefox';
  return null;
}

export function BrowserIcon({
  browserName,
  className,
  title,
}: {
  browserName: string;
  className?: string;
  title?: string;
}) {
  const key = iconKey(browserName);
  if (!key) {
    return (
      <Globe
        aria-hidden={title ? undefined : true}
        aria-label={title}
        className={cn('size-3.5 shrink-0', className)}
      />
    );
  }

  return (
    <img
      src={icons[key]}
      alt={title ?? ''}
      aria-hidden={title ? undefined : true}
      title={title}
      draggable={false}
      className={cn('size-3.5 shrink-0 select-none object-contain', className)}
    />
  );
}
