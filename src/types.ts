// Shared DTOs mirroring the Rust command/event payloads (serde camelCase).
export interface Store {
  name: string;
  location: string;
}

export interface Item {
  name: string;
  category?: string;
  quantity: number;
  unitPriceMinor: number;
  discountPct: number;
  taxRatePct: number | null;
}

export interface Receipt {
  schemaVersion: number;
  id: string;
  key: string;
  store: Store;
  purchasedAt: string;
  currency: string;
  items: Item[];
  discountPct: number;
  taxIncluded: boolean;
  legacyTaxMinor?: number;
  taxMinor: number;
  totalMinor: number;
  notes: string;
  createdAt?: string;
  updatedAt?: string;
}

export interface TaxByRate {
  rate: number;
  base: number;
  tax: number;
}

export interface Totals {
  subtotal: number;
  itemDiscount: number;
  receiptDiscount: number;
  taxByRate: TaxByRate[];
  legacyTax: number;
  tax: number;
  total: number;
}

export interface Problem {
  file: string;
  message: string;
}

export interface RefreshResult {
  receipts: Receipt[];
  problems: Problem[];
  error?: string;
  migrated: number;
  writes: number;
}

export interface UpdateInfo {
  version: string;
  url: string;
}

export interface MigrationResult {
  status: 'migrated' | 'already_configured' | 'no_previous_configuration' | 'migration_failed';
  message?: string;
}

export interface AppStateDto {
  folder: string | null;
  language: string;
  folderOk: boolean;
  version: string;
  theme: string;
  checkUpdates: boolean;
  updateRepo: boolean;
  update: UpdateInfo | null;
  migration?: MigrationResult | null;
}

export interface ChooseResult {
  canceled?: boolean;
  error?: string;
  state?: AppStateDto;
}

export interface ImportResult {
  imported: number;
  updated: number;
  duplicates: number;
  invalid: number;
  canceled?: boolean;
}

export interface SavedReceipt {
  receipt: Receipt;
  error?: string;
}

export interface SavedStore {
  id: string;
  name: string;
  location: string;
}

export interface SavedCategory {
  id: string;
  name: string;
}

export interface CurrencyCount {
  code: string;
  count: number;
}

export interface Bucket {
  key: string;
  from: string;
  to: string;
  count: number;
  totalMinor: number;
}

export interface NamedTotal {
  name: string;
  count: number;
  totalMinor: number;
}

export interface ReportResult {
  range: { from: string; to: string };
  key: string;
  currencies: CurrencyCount[];
  currency: string;
  totals: { count: number; taxMinor: number; totalMinor: number };
  average: number;
  buckets: Bucket[];
  receipts: Receipt[];
  previous: {
    range: { from: string; to: string };
    count: number;
    totalMinor: number;
  };
  byStore: NamedTotal[];
  byCategory: NamedTotal[];
}

export type Period = 'day' | 'week' | 'month' | 'quarter' | 'year';