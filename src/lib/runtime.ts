/** Runtime environment helpers. PathKeep Lite targets Windows Tauri windows. */

export function hasTauriGuestApi(): boolean {
  if (typeof window === 'undefined') return false;
  return (
    window.location.protocol === 'tauri:' ||
    '__TAURI_INTERNALS__' in window
  );
}

export function isMacOsHost(): boolean {
  return false;
}

export function windowFrame(): 'drawn' | 'browser' {
  return hasTauriGuestApi() ? 'drawn' : 'browser';
}

export function hasMacOverlayTitlebar(): boolean {
  return false;
}

export function drawsWindowControls(): boolean {
  return windowFrame() === 'drawn';
}

export function shortcutLabel(key: string): string {
  return `Ctrl+${key}`;
}
