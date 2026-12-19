import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState } from 'react';
import { cn } from '@/lib/cn';
import { drawsWindowControls, hasTauriGuestApi } from '@/lib/runtime';
import { WINDOW_DRAG_MARK } from './drag-region';

export function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  const visible = drawsWindowControls() && hasTauriGuestApi();

  useEffect(() => {
    if (!visible) return;
    const win = getCurrentWindow();
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const sync = () => {
      void win
        .isMaximized()
        .then((value) => {
          if (!disposed) setMaximized(value);
        })
        .catch(() => undefined);
    };
    sync();
    void win
      .onResized(sync)
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [visible]);

  if (!visible) return null;

  const buttonClass =
    'flex h-8 w-11 items-center justify-center text-foreground/80 transition-colors hover:bg-foreground/10';

  return (
    <div className="fixed top-0 right-0 z-[60] flex">
      <button
        type="button"
        aria-label="最小化"
        title="最小化"
        className={buttonClass}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => void getCurrentWindow().minimize().catch(() => undefined)}
      >
        <svg viewBox="0 0 10 10" className="size-[10px]" aria-hidden>
          <path d="M0 5h10" stroke="currentColor" strokeWidth="1" />
        </svg>
      </button>
      <button
        type="button"
        aria-label={maximized ? '还原' : '最大化'}
        title={maximized ? '还原' : '最大化'}
        className={buttonClass}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() =>
          void getCurrentWindow()
            .toggleMaximize()
            .catch(() => undefined)
        }
      >
        {maximized ? (
          <svg viewBox="0 0 10 10" className="size-[10px]" aria-hidden>
            <path
              d="M2.5 0.5h7v7M0.5 2.5h7v7h-7z"
              fill="none"
              stroke="currentColor"
              strokeWidth="1"
            />
          </svg>
        ) : (
          <svg viewBox="0 0 10 10" className="size-[10px]" aria-hidden>
            <rect
              x="0.5"
              y="0.5"
              width="9"
              height="9"
              fill="none"
              stroke="currentColor"
              strokeWidth="1"
            />
          </svg>
        )}
      </button>
      <button
        type="button"
        aria-label="关闭"
        title="关闭"
        className={cn(buttonClass, 'hover:bg-red hover:text-white')}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => void getCurrentWindow().close().catch(() => undefined)}
      >
        <svg viewBox="0 0 10 10" className="size-[10px]" aria-hidden>
          <path
            d="M0.5 0.5l9 9M9.5 0.5l-9 9"
            stroke="currentColor"
            strokeWidth="1"
          />
        </svg>
      </button>
    </div>
  );
}

const DRAG_AFTER = 4;

export function WindowDrag() {
  useEffect(() => {
    if (!drawsWindowControls() || !hasTauriGuestApi()) return;
    const target = document;
    let pressedAt: { x: number; y: number } | null = null;

    const marked = (event: MouseEvent) =>
      event.target instanceof HTMLElement &&
      event.target.hasAttribute(WINDOW_DRAG_MARK);

    const down = (event: MouseEvent) => {
      pressedAt = null;
      if (event.button !== 0 || !marked(event)) return;
      event.preventDefault();
      if (event.detail === 2) {
        void getCurrentWindow()
          .toggleMaximize()
          .catch(() => undefined);
        return;
      }
      if (event.detail === 1) pressedAt = { x: event.screenX, y: event.screenY };
    };

    const move = (event: MouseEvent) => {
      if (!pressedAt) return;
      if ((event.buttons & 1) === 0) {
        pressedAt = null;
        return;
      }
      const moved = Math.hypot(
        event.screenX - pressedAt.x,
        event.screenY - pressedAt.y,
      );
      if (moved <= DRAG_AFTER) return;
      pressedAt = null;
      void getCurrentWindow()
        .startDragging()
        .catch(() => undefined);
    };

    const up = () => {
      pressedAt = null;
    };

    target.addEventListener('mousedown', down);
    target.addEventListener('mousemove', move);
    target.addEventListener('mouseup', up);
    return () => {
      target.removeEventListener('mousedown', down);
      target.removeEventListener('mousemove', move);
      target.removeEventListener('mouseup', up);
    };
  }, []);

  return null;
}
