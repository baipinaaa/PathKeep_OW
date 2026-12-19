/**
 * The shortcut that switches to the nth space: Ctrl+1…Ctrl+9 on Windows.
 *
 * Responsibilities: reading the key and writing its label. Not responsible
 * for: switching (`src/app/shell/current-space.ts`).
 */
/** How the shortcut for the nth space (1-based) is written. */
export function spaceKeyLabel(n: number) {
  return `Ctrl+${n}`
}

/** Which space (0-based) a key press asks for, or null when it is not this shortcut. */
export function spaceKeyIndex(event: KeyboardEvent): number | null {
  if (!event.ctrlKey || event.metaKey || event.altKey || event.shiftKey)
    return null
  const n = Number(event.key)
  return Number.isInteger(n) && n >= 1 && n <= 9 ? n - 1 : null
}
