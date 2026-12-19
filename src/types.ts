export interface BrowserSource {
  id: string;
  browser: string;
  profile: string;
  dbPath: string;
  importedCount: number;
  lastImportMs: number | null;
}

export interface ImportSummary {
  sourcesScanned: number;
  sourcesImported: number;
  visitsAdded: number;
  errors: string[];
}

export interface HistoryQuery {
  query?: string;
  browser?: string;
  sourceId?: string;
  startMs?: number;
  endMs?: number;
  limit?: number;
  offset?: number;
}

export interface HistoryItem {
  id: number;
  sourceId: string;
  browser: string;
  profile: string;
  url: string;
  title: string;
  visitTimeMs: number;
}

export interface HistoryPage {
  items: HistoryItem[];
  total: number;
  limit: number;
  offset: number;
}

export interface Stats {
  totalVisits: number;
  totalSources: number;
  earliestMs: number | null;
  latestMs: number | null;
}
