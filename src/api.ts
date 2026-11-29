import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppStateDto,
  ChooseResult,
  ImportResult,
  RefreshResult,
  Receipt,
  ReportResult,
  SavedReceipt,
  Totals,
  UpdateInfo,
} from './types.js';

// Typed wrappers around the Rust Tauri commands (snake_case command names).
export const api = {
  getState: (): Promise<AppStateDto> => invoke('get_state'),
  setLanguage: (lang: string): Promise<AppStateDto> => invoke('set_language', { value: lang }),
  setTheme: (theme: string): Promise<AppStateDto> => invoke('set_theme', { value: theme }),
  setCheckUpdates: (on: boolean): Promise<AppStateDto> => invoke('set_check_updates', { on }),
  openRelease: (): Promise<void> => invoke('open_release'),

  chooseFolder: (): Promise<ChooseResult> => invoke('choose_folder'),
  openFolder: (): Promise<void> => invoke('open_folder'),

  listReceipts: (): Promise<RefreshResult> => invoke('list_receipts'),
  saveReceipt: (input: unknown, existingKey: string | null): Promise<SavedReceipt> =>
    invoke('save_receipt', { input, existingKey }),
  deleteReceipt: (key: string): Promise<{ ok: boolean }> => invoke('delete_receipt', { key }),
  importReceipts: (): Promise<ImportResult> => invoke('import_receipts'),
  previewTotals: (draft: unknown): Promise<Totals> => invoke('preview_totals', { draft }),

  listStores: () => invoke('list_stores'),
  upsertStore: (store: unknown) => invoke('upsert_store', { store }),
  deleteStore: (id: string) => invoke('delete_store', { id }),
  listCategories: () => invoke('list_categories'),
  upsertCategory: (cat: unknown) => invoke('upsert_category', { cat }),
  deleteCategory: (id: string) => invoke('delete_category', { id }),

  buildReport: (period: string, anchor: string, currency: string): Promise<ReportResult> =>
    invoke('build_report', { period, anchor, currency }),
  exportCsv: (
    period: string,
    anchor: string,
    currency: string,
    lang: string,
    headers: string[],
    name: string,
  ): Promise<{ ok?: boolean; canceled?: boolean }> =>
    invoke('export_csv', { period, anchor, currency, lang, headers, name }),
};

// Small invalidation events emitted by Rust.
export async function onDataChanged(cb: () => void): Promise<UnlistenFn> {
  return listen('data:changed', () => cb());
}
export async function onUpdateInfo(cb: (info: UpdateInfo | null) => void): Promise<UnlistenFn> {
  return listen<UpdateInfo | null>('update:info', (e) => cb(e.payload));
}

export type { Receipt };