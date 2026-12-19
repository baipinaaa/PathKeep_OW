import { invoke } from '@tauri-apps/api/core';

import type {
  BrowserSource,
  HistoryPage,
  HistoryQuery,
  ImportSummary,
  Stats,
} from './types';

export function scanSources(): Promise<BrowserSource[]> {
  return invoke<BrowserSource[]>('scan_sources');
}

export function importBrowserHistory(): Promise<ImportSummary> {
  return invoke<ImportSummary>('import_browser_history');
}

export function searchHistory(request: HistoryQuery): Promise<HistoryPage> {
  return invoke<HistoryPage>('search_history', { request });
}

export function getStats(): Promise<Stats> {
  return invoke<Stats>('get_stats');
}

export function clearLocalIndex(): Promise<void> {
  return invoke<void>('clear_local_index');
}

export function openExternalUrl(url: string): Promise<void> {
  return invoke<void>('open_external_url', { url });
}
