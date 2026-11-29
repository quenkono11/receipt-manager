import { api, onDataChanged, onUpdateInfo } from './api.js';
import {
  t,
  tp,
  setLang,
  getLang,
  locale,
} from './i18n.js';
import {
  esc,
  fmtMoney,
  fmtDate,
  fmtDateTime,
  parseMoney,
  parseQty,
  parsePercent,
  pctToInput,
  fmtPct,
  minorToInput,
  nowLocal,
  todayISO,
  digits,
  itemLineAfterItem,
} from './format.js';
import { periodRange, shiftAnchor, periodKey, isoWeekStart } from './dates.js';
import type {
  AppStateDto,
  Period,
  Receipt,
  ReportResult,
  SavedCategory,
  SavedStore,
  Totals,
  UpdateInfo,
} from './types.js';
import './style.css';

const $ = (sel: string, root: ParentNode = document): HTMLElement | null => root.querySelector<HTMLElement>(sel);
const $$ = (sel: string, root: ParentNode = document): HTMLElement[] => [...root.querySelectorAll<HTMLElement>(sel)];

interface Filters {
  q: string;
  from: string;
  to: string;
  store: string;
}
interface ReportState {
  period: Period;
  anchor: string;
  currency: string;
}

const S = {
  folder: null as string | null,
  folderOk: true,
  version: '',
  theme: 'system',
  checkUpdates: true,
  updateRepo: false,
  update: null as UpdateInfo | null,
  receipts: [] as Receipt[],
  problems: [] as { file: string; message: string }[],
  stores: [] as SavedStore[],
  categories: [] as SavedCategory[],
  view: 'list',
  backView: 'list',
  selectedKey: null as string | null,
  editing: null as Receipt | null,
  storeEdit: null as SavedStore | null,
  catEdit: null as SavedCategory | null,
  filters: { q: '', from: '', to: '', store: '' } as Filters,
  report: { period: 'month', anchor: todayISO(), currency: '' } as ReportState,
  reportData: null as ReportResult | null,
  detailTotals: null as Totals | null,
};

// ---------- state ----------
function applyState(st: AppStateDto): void {
  S.folder = st.folder;
  S.folderOk = st.folderOk;
  S.version = st.version || '';
  S.theme = st.theme || 'system';
  S.checkUpdates = st.checkUpdates !== false;
  S.updateRepo = !!st.updateRepo;
  S.update = st.update || null;
  setLang(st.language);
  document.title = t('app.title');
}
async function reload(): Promise<void> {
  if (!S.folder) {
    S.receipts = [];
    S.stores = [];
    S.categories = [];
    S.problems = [];
    return;
  }
  const r = await api.listReceipts();
  S.receipts = r.receipts || [];
  S.problems = r.problems || [];
  S.folderOk = !r.error;
  if (r.migrated) toast(tp('toast.migrated', r.migrated));
  S.stores = (await api.listStores()) as SavedStore[];
  S.categories = (await api.listCategories()) as SavedCategory[];
}
async function init(): Promise<void> {
  // Register listeners first, so an answer that arrives while the app is still loading is not missed.
  await onUpdateInfo((info) => {
    S.update = info || null;
    refreshUpdateNote();
  });
  applyState(await api.getState());
  await reload();
  render();
  // Files copied into the folder (or changed elsewhere) show up automatically.
  await onDataChanged(async () => {
    await reload();
    if (S.view === 'detail' && !S.receipts.some((r) => r.key === S.selectedKey)) S.view = S.backView;
    if (S.view === 'report') await refreshReport();
    if (S.view !== 'form' && S.view !== 'settings') render();
  });
}

let toastTimer: number | undefined;
function toast(message: string, isError = false): void {
  const el = $('#toast');
  if (!el) return;
  el.textContent = message;
  el.className = 'toast' + (isError ? ' error' : '');
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    el.hidden = true;
  }, 5000);
}
const go = (view: string): void => {
  S.view = view;
  render();
  window.scrollTo(0, 0);
};

// "Version x.y.z is available" next to the version number (sidebar and settings); opens the release page.
const updateNoteHtml = (): string =>
  S.update
    ? `<button type="button" class="link-btn" data-action="openRelease">${esc(t('update.available', { version: S.update.version }))}</button>`
    : '';
const refreshUpdateNote = (): void => $$('[data-update-slot]').forEach((el) => (el.innerHTML = updateNoteHtml()));
const langSelect = (): string => `<label class="field inline"><span>${t('settings.language')}</span>
  <select id="langSel"><option value="en"${getLang() === 'en' ? ' selected' : ''}>English</option>
  <option value="de"${getLang() === 'de' ? ' selected' : ''}>Deutsch</option></select></label>`;

// ---------- layout ----------
function render(): void {
  const app = $('#app');
  if (!app) return;
  if (!S.folder) {
    app.innerHTML = setupHtml();
    return;
  }
  const active = S.view === 'detail' ? S.backView : S.view === 'form' ? (S.editing ? 'list' : 'new') : S.view;
  const nav = [
    ['list', 'nav.list'],
    ['new', 'nav.new'],
    ['report', 'nav.report'],
    ['stores', 'nav.stores'],
    ['categories', 'nav.categories'],
    ['settings', 'nav.settings'],
  ]
    .map(
      ([v, k]) =>
        `<button class="nav-item${active === v ? ' active' : ''}" data-action="nav" data-view="${v}">${t(k)}</button>`,
    )
    .join('');
  const banner = S.folderOk
    ? ''
    : `<div class="banner error">${t('banner.folderMissing')}
    <button class="btn" data-action="chooseFolder">${t('banner.chooseFolder')}</button></div>`;
  app.innerHTML = `<div class="shell"><aside class="side"><div class="brand">${t('app.title')}</div><nav>${nav}</nav>${S.version ? `<div class="side-foot muted"><div>${t('side.version', { version: S.version })}</div><div data-update-slot>${updateNoteHtml()}</div></div>` : ''}</aside>
    <main class="main">${banner}${viewHtml()}</main></div>`;
  if (S.view === 'form') initForm();
}
function viewHtml(): string {
  switch (S.view) {
    case 'detail':
      return detailHtml();
    case 'form':
      return formHtml();
    case 'report':
      return reportHtml();
    case 'stores':
      return storesHtml();
    case 'categories':
      return categoriesHtml();
    case 'settings':
      return settingsHtml();
    default:
      return listHtml();
  }
}
function setupHtml(): string {
  return `<div class="setup"><div class="setup-card"><h1>${t('setup.title')}</h1><p>${t('setup.text')}</p>
    <div class="row"><button class="btn primary" data-action="chooseFolder">${t('setup.choose')}</button>${langSelect()}</div></div></div>`;
}

// ---------- receipts list ----------
const storeLabel = (r: Receipt): string =>
  esc(r.store && r.store.name) +
  (r.store && r.store.location ? ` <span class="muted">${esc(r.store.location)}</span>` : '');

function filteredReceipts(): Receipt[] {
  const f = S.filters;
  const q = f.q.trim().toLowerCase();
  return S.receipts
    .filter((r) => {
      const d = r.purchasedAt.slice(0, 10);
      if (f.from && d < f.from) return false;
      if (f.to && d > f.to) return false;
      if (f.store && (r.store && r.store.name) !== f.store) return false;
      if (!q) return true;
      const hay = [
        r.id,
        r.store && r.store.name,
        r.store && r.store.location,
        r.notes,
        ...r.items.map((i) => i.name),
        ...r.items.map((i) => i.category),
      ]
        .join(' ')
        .toLowerCase();
      return hay.includes(q);
    })
    .sort((a, b) => (a.purchasedAt === b.purchasedAt ? (a.id < b.id ? 1 : -1) : a.purchasedAt < b.purchasedAt ? 1 : -1));
}
function listBodyHtml(): string {
  if (!S.receipts.length) return `<p class="empty">${t('list.empty')}</p>`;
  const rows = filteredReceipts();
  if (!rows.length) return `<p class="empty">${t('list.noMatch')}</p>`;
  // Stored totalMinor is the authoritative total computed by Rust at save time.
  const sums: Record<string, number> = {};
  rows.forEach((r) => {
    sums[r.currency] = (sums[r.currency] || 0) + r.totalMinor;
  });
  const sumText = Object.entries(sums)
    .map(([c, m]) => fmtMoney(m, c))
    .join(' · ');
  return `<table class="table clickable"><thead><tr><th>${t('col.date')}</th><th>${t('col.id')}</th><th>${t('col.store')}</th>
    <th class="num">${t('col.items')}</th><th class="num">${t('col.total')}</th></tr></thead><tbody>
    ${rows
      .map(
        (r) => `<tr data-action="open" data-key="${esc(r.key)}"><td>${fmtDate(r.purchasedAt)}</td><td class="mono">${esc(r.id)}</td>
      <td>${storeLabel(r)}</td><td class="num">${r.items.length}</td><td class="num">${fmtMoney(r.totalMinor, r.currency)}</td></tr>`,
      )
      .join('')}
    </tbody></table><p class="muted foot">${tp('list.count', rows.length)} · ${sumText}</p>`;
}
function listHtml(): string {
  const stores = [...new Set(S.receipts.map((r) => r.store && r.store.name).filter(Boolean))].sort((a, b) =>
    (a as string).localeCompare(b as string),
  );
  const problems = S.problems.length
    ? `<details class="banner warn"><summary>${tp('problems.title', S.problems.length)}</summary>
    <ul>${S.problems.map((p) => `<li><span class="mono">${esc(p.file)}</span>: ${esc(p.message)}</li>`).join('')}</ul></details>`
    : '';
  return `<header class="head"><h1>${t('list.title')}</h1><div class="row">
    <button class="btn" data-action="import">${t('list.import')}</button>
    <button class="btn primary" data-action="new">${t('nav.new')}</button></div></header>${problems}
    <div class="filters"><input type="search" data-filter="q" placeholder="${esc(t('list.search'))}" value="${esc(S.filters.q)}">
    <label class="field inline"><span>${t('filter.from')}</span><input type="date" data-filter="from" value="${esc(S.filters.from)}"></label>
    <label class="field inline"><span>${t('filter.to')}</span><input type="date" data-filter="to" value="${esc(S.filters.to)}"></label>
    <select data-filter="store"><option value="">${t('filter.allStores')}</option>
    ${stores.map((s) => `<option${S.filters.store === s ? ' selected' : ''}>${esc(s)}</option>`).join('')}</select></div>
    <div id="listBody">${listBodyHtml()}</div>`;
}

// ---------- receipt detail ----------
function slipSummaryHtml(r: Receipt, tot: Totals, cur: string): string {
  const row = (label: string, value: string, cls = ''): string =>
    `<tr class="${cls}"><td>${label}</td><td class="num">${value}</td></tr>`;
  const rows = [row(t('detail.subtotal'), fmtMoney(tot.subtotal, cur))];
  if (tot.itemDiscount) rows.push(row(t('form.itemDiscounts'), '−' + fmtMoney(tot.itemDiscount, cur)));
  if (tot.receiptDiscount)
    rows.push(row(t('form.receiptDiscountLine', { pct: fmtPct(r.discountPct) }), '−' + fmtMoney(tot.receiptDiscount, cur)));
  const taxRows = tot.taxByRate
    .filter((g) => g.rate > 0 || g.tax)
    .map((g) =>
      row(
        t(r.taxIncluded ? 'form.taxInclLine' : 'form.taxLine', { rate: fmtPct(g.rate) }),
        fmtMoney(g.tax, cur),
        r.taxIncluded ? 'incl' : '',
      ),
    );
  if (tot.legacyTax) taxRows.push(row(t('form.taxFixedLine'), fmtMoney(tot.legacyTax, cur), r.taxIncluded ? 'incl' : ''));
  if (!r.taxIncluded) rows.push(...taxRows);
  rows.push(row(t('detail.total'), fmtMoney(tot.total, cur), 'grand'));
  if (r.taxIncluded) rows.push(...taxRows);
  return rows.join('');
}
function detailHtml(): string {
  const r = S.receipts.find((x) => x.key === S.selectedKey);
  if (!r) return listHtml();
  const tot = S.detailTotals;
  const cur = r.currency;
  const items = r.items.length
    ? r.items
        .map((i) => {
          const afterItem = itemLineAfterItem(i.quantity, i.unitPriceMinor, i.discountPct);
          const tags: string[] = [];
          if (i.category) tags.push(i.category);
          if (i.quantity !== 1) tags.push(`${i.quantity} × ${fmtMoney(i.unitPriceMinor, cur)}`);
          if (i.discountPct) tags.push(t('detail.discount', { pct: fmtPct(i.discountPct) }));
          if (i.taxRatePct !== null && i.taxRatePct !== undefined) tags.push(t('detail.rateTag', { rate: fmtPct(i.taxRatePct) }));
          return `<tr><td>${esc(i.name)}${tags.length ? `<div class="muted">${esc(tags.join(' · '))}</div>` : ''}</td>
    <td class="num">${fmtMoney(afterItem, cur)}</td></tr>`;
        })
        .join('')
    : `<tr><td class="muted">${t('detail.noItems')}</td><td></td></tr>`;
  const summary = tot ? slipSummaryHtml(r, tot, cur) : '';
  return `<header class="head"><div class="row"><button class="btn" data-action="nav" data-view="${S.backView}">${t('common.back')}</button></div>
    <div class="row"><button class="btn" data-action="edit" data-key="${esc(r.key)}">${t('common.edit')}</button>
    <button class="btn danger" data-action="delete" data-key="${esc(r.key)}">${t('common.delete')}</button></div></header>
    <article class="slip"><div class="slip-head"><div class="slip-store">${esc(r.store.name)}</div>
    ${r.store.location ? `<div>${esc(r.store.location)}</div>` : ''}<div class="slip-meta">${fmtDateTime(r.purchasedAt)}</div>
    <div class="slip-meta mono">${esc(r.id)}</div></div>
    <table class="slip-items"><tbody>${items}</tbody></table>
    <table class="slip-sum"><tbody>${summary}</tbody></table>
    ${r.notes ? `<div class="slip-notes"><strong>${t('detail.notes')}</strong><br>${esc(r.notes).replace(/\n/g, '<br>')}</div>` : ''}</article>`;
}

// ---------- receipt form ----------
const TAX_RATES = [0, 7, 19];
const lastRate = (): number => {
  const v = localStorage.getItem('lastTaxRate');
  return v === null ? 19 : Number(v);
};
const emptyItem = (rate: number | null, category = ''): Record<string, unknown> => ({
  name: '',
  category,
  quantity: 1,
  unitPriceMinor: 0,
  discountPct: 0,
  taxRatePct: rate,
});

function itemRowHtml(item: Record<string, unknown>, cur: string): string {
  const dec = locale().startsWith('de') ? ',' : '.';
  const cat = (item.category as string) || '';
  const catOpts = S.categories
    .map((c) => `<option value="${esc(c.name)}"${c.name === cat ? ' selected' : ''}>${esc(c.name)}</option>`)
    .join('');
  const newSelected = cat && !S.categories.some((c) => c.name === cat);
  return `<tr class="item-row"><td><input class="i-name" type="text" value="${esc(item.name as string)}" aria-label="${t('form.itemName')}"></td>
    <td class="i-cat-cell"><select class="i-cat" autocomplete="off" aria-label="${t('form.category')}">
      <option value="">${t('form.chooseCategory')}</option>${catOpts}
      <option value="__new__"${newSelected ? ' selected' : ''}>${t('form.newCategory')}</option></select>
    <div class="i-cat-newblk"${newSelected ? '' : ' hidden'}>
      <input class="i-cat-new" type="text" autocomplete="off" value="${esc(cat)}" aria-label="${t('form.category')}">
      <label class="check"><input type="checkbox" checked> ${t('form.saveCategory')}</label>
    </div></td>
    <td><input class="i-qty num" type="text" inputmode="decimal" value="${esc(String(item.quantity ?? 1).replace('.', dec))}" aria-label="${t('form.qty')}"></td>
    <td><input class="i-price num" type="text" inputmode="decimal" value="${item.unitPriceMinor ? esc(minorToInput(item.unitPriceMinor as number, cur)) : ''}" aria-label="${t('form.unitPrice')}"></td>
    <td><input class="i-disc num" type="text" inputmode="decimal" value="${item.discountPct ? esc(pctToInput(item.discountPct)) : ''}" placeholder="0" aria-label="${t('form.discount')}"></td>
    <td><input class="i-tax num" type="text" inputmode="decimal" autocomplete="off" value="${esc(pctToInput(item.taxRatePct))}" aria-label="${t('form.taxRate')}"></td>
    <td class="num i-line"></td>
    <td><button class="icon-btn" data-action="removeRow" title="${t('form.removeItem')}" aria-label="${t('form.removeItem')}">×</button></td></tr>`;
}
function formHtml(): string {
  const r = S.editing;
  const cur = r ? r.currency : localStorage.getItem('lastCurrency') || 'EUR';
  const match = r && S.stores.find((s) => s.name === r.store.name && (s.location || '') === (r.store.location || ''));
  const selNew = (r && !match) || (!r && !S.stores.length);
  const storeOpts = S.stores
    .map(
      (s) =>
        `<option value="${esc(s.id)}"${match && match.id === s.id ? ' selected' : ''}>${esc(s.name)}${s.location ? ' — ' + esc(s.location) : ''}</option>`,
    )
    .join('');
  const items = r && r.items.length ? r.items : [emptyItem(lastRate())];
  const legacy =
    r && r.legacyTaxMinor
      ? `<div class="legacy"><label class="field narrow"><span>${t('form.legacyTax')}</span>
    <input id="legacyTax" type="text" inputmode="decimal" class="num" value="${esc(minorToInput(r.legacyTaxMinor, cur))}"></label>
    <p class="muted">${t('form.legacyTaxHelp')}</p></div>`
      : '';
  return `<header class="head"><h1>${r ? t('form.titleEdit', { id: r.id }) : t('form.titleNew')}</h1>
    <div class="row"><button class="btn" data-action="cancelForm">${t('common.cancel')}</button>
    <button class="btn primary" data-action="saveForm">${t('form.save')}</button></div></header>
    <p class="muted">${t('form.idNote')}</p>
    <div id="receiptForm" class="form">
      <div class="grid2"><label class="field"><span>${t('form.store')}</span><select id="storeSel">
        ${selNew ? '' : `<option value="">${t('form.chooseStore')}</option>`}${storeOpts}
        <option value="__new__"${selNew ? ' selected' : ''}>${t('form.newStore')}</option></select></label>
      <label class="field"><span>${t('form.datetime')}</span><input id="dt" type="datetime-local" value="${esc(r ? r.purchasedAt.slice(0, 16) : nowLocal())}"></label></div>
      <div id="newStore" class="grid2"${selNew ? '' : ' hidden'}>
        <label class="field"><span>${t('form.storeName')}</span><input id="newStoreName" type="text" value="${esc(selNew && r ? r.store.name : '')}"></label>
        <label class="field"><span>${t('form.storeLocation')}</span><input id="newStoreLoc" type="text" value="${esc(selNew && r ? r.store.location : '')}"></label>
        <label class="check"><input id="saveStore" type="checkbox" checked> ${t('form.saveStore')}</label></div>
      <label class="field narrow"><span>${t('form.currency')}</span><input id="cur" type="text" maxlength="3" list="curList" value="${esc(cur)}">
        <datalist id="curList">${['EUR', 'USD', 'GBP', 'CHF', 'JPY', 'CAD', 'AUD', 'SEK', 'NOK', 'DKK', 'PLN', 'CZK'].map((c) => `<option value="${c}">`).join('')}</datalist></label>
      <div id="comboMenu" class="combo-menu" hidden></div>
      <h2>${t('form.items')}</h2>
      <table id="items" class="table items"><thead><tr><th>${t('form.itemName')}</th><th>${t('form.category')}</th><th class="num">${t('form.qty')}</th>
        <th class="num">${t('form.unitPrice')}</th><th class="num">${t('form.discount')}</th><th class="num">${t('form.taxRate')}</th>
        <th class="num">${t('form.lineTotal')}</th><th></th></tr></thead>
        <tbody>${items.map((i) => itemRowHtml(i as Record<string, unknown>, cur)).join('')}</tbody></table>
      <button class="btn" data-action="addRow">${t('form.addItem')}</button>
      <div class="grid2 tax-row"><label class="field narrow"><span>${t('form.receiptDiscount')}</span><input id="discPct" type="text" inputmode="decimal" class="num" placeholder="0" value="${r && r.discountPct ? esc(pctToInput(r.discountPct)) : ''}"></label>
        <label class="check"><input id="taxIncl" type="checkbox"${!r || r.taxIncluded ? ' checked' : ''}> ${t('form.taxIncluded')}</label></div>
      ${legacy}
      <dl class="sums" id="sums"></dl>
      <label class="field"><span>${t('form.notes')}</span><textarea id="notes" rows="3">${esc(r ? r.notes : '')}</textarea></label>
    </div>`;
}
function initForm(): void {
  updateTotals();
}

interface ReadFormResult {
  cur: string;
  parseCur: string;
  error: string | null;
  draft: {
    items: Record<string, unknown>[];
    discountPct: number;
    taxIncluded: boolean;
    legacyTaxMinor: number;
  };
}

// Reads the form. `error` is the translation key of the first problem (used when saving);
// for the live preview invalid fields simply count as empty.
function readForm(): ReadFormResult {
  const curEl = $('#cur') as HTMLInputElement | null;
  const cur = (curEl?.value || '').trim().toUpperCase();
  const parseCur = /^[A-Z]{3}$/.test(cur) ? cur : 'EUR';
  let error: string | null = null;
  const items: Record<string, unknown>[] = [];
  for (const row of $$('#items .item-row')) {
    const name = ($('.i-name', row) as HTMLInputElement).value.trim();
    const priceStr = ($('.i-price', row) as HTMLInputElement).value.trim();
    if (!name && !priceStr) continue;
    const price = priceStr ? parseMoney(priceStr, parseCur) : 0;
    const qty = parseQty(($('.i-qty', row) as HTMLInputElement).value.trim() || '1');
    const disc = parsePercent(($('.i-disc', row) as HTMLInputElement).value);
    const rate = parsePercent(($('.i-tax', row) as HTMLInputElement).value);
    if (price === null) error = error || 'err.price';
    if (!(qty > 0)) error = error || 'err.qty';
    if (Number.isNaN(disc as number) || Number.isNaN(rate as number)) error = error || 'err.percent';
    const catSel = $('.i-cat', row) as HTMLSelectElement;
    let category = catSel.value === '__new__' ? ($('.i-cat-new', row) as HTMLInputElement).value.trim() : catSel.value;
    category = canonicalCategory(category);
    const catSave = catSel.value === '__new__' ? ($('.i-cat-newblk .check input', row) as HTMLInputElement).checked : false;
    items.push({
      name,
      category,
      quantity: qty > 0 ? qty : 0,
      unitPriceMinor: price === null ? 0 : price,
      discountPct: Number.isNaN(disc as number) || disc === null ? 0 : disc,
      taxRatePct: Number.isNaN(rate as number) ? null : rate,
      _newCategory: catSave ? canonicalCategory(category) : null,
    });
  }
  const discPct = parsePercent(($('#discPct') as HTMLInputElement).value);
  if (Number.isNaN(discPct as number)) error = error || 'err.percent';
  let legacy = 0;
  const legacyEl = $('#legacyTax') as HTMLInputElement | null;
  if (legacyEl) {
    const l = legacyEl.value.trim() ? parseMoney(legacyEl.value, parseCur) : 0;
    if (l === null) error = error || 'err.price';
    else legacy = l;
  }
  const taxIncl = ($('#taxIncl') as HTMLInputElement).checked;
  return {
    cur,
    parseCur,
    error,
    draft: {
      items,
      discountPct: Number.isNaN(discPct as number) || discPct === null ? 0 : discPct,
      taxIncluded: taxIncl,
      legacyTaxMinor: legacy,
    },
  };
}

// Async preview totals from Rust, with a generation token to discard stale responses.
let previewGen = 0;
async function updateTotals(): Promise<void> {
  if (!$('#receiptForm')) return;
  const { cur, parseCur, draft } = readForm();
  const gen = ++previewGen;
  const valid = /^[A-Z]{3}$/.test(cur);
  const money = (m: number): string =>
    valid ? fmtMoney(m, cur) : (m / 10 ** digits(parseCur)).toFixed(digits(parseCur));
  $$('#items .item-row').forEach((row) => {
    const priceStr = ($('.i-price', row) as HTMLInputElement).value.trim();
    const q = parseQty(($('.i-qty', row) as HTMLInputElement).value.trim() || '1');
    const p = priceStr ? parseMoney(priceStr, parseCur) : null;
    const d = parsePercent(($('.i-disc', row) as HTMLInputElement).value);
    const line = $('.i-line', row);
    if (line)
      line.textContent =
        priceStr && p !== null && q > 0
          ? money(itemLineAfterItem(q, p, Number.isNaN(d as number) ? 0 : (d as number)))
          : '';
  });
  let tot: Totals;
  try {
    tot = await api.previewTotals(draft);
  } catch {
    return;
  }
  if (gen !== previewGen) return; // a newer keystroke superseded this result
  renderSums(tot, cur, parseCur, money, draft);
}

function renderSums(
  tot: Totals,
  _cur: string,
  _parseCur: string,
  money: (m: number) => string,
  draft: ReadFormResult['draft'],
): void {
  const line = (label: string, value: string, cls = ''): string => `<dt class="${cls}">${label}</dt><dd class="${cls}">${value}</dd>`;
  const out = [line(t('form.subtotal'), money(tot.subtotal))];
  if (tot.itemDiscount) out.push(line(t('form.itemDiscounts'), '−' + money(tot.itemDiscount)));
  if (tot.receiptDiscount)
    out.push(line(t('form.receiptDiscountLine', { pct: fmtPct(draft.discountPct) }), '−' + money(tot.receiptDiscount)));
  const taxLines = tot.taxByRate
    .filter((g) => g.rate > 0 || g.tax)
    .map((g) => line(t(draft.taxIncluded ? 'form.taxInclLine' : 'form.taxLine', { rate: fmtPct(g.rate) }), money(g.tax)));
  if (tot.legacyTax) taxLines.push(line(t('form.taxFixedLine'), money(tot.legacyTax)));
  if (!draft.taxIncluded) out.push(...taxLines);
  out.push(line(t('form.total'), money(tot.total), 'grand'));
  if (draft.taxIncluded) out.push(...taxLines);
  const sums = $('#sums');
  if (sums) sums.innerHTML = out.join('');
}

async function saveForm(): Promise<void> {
  const { cur, error, draft } = readForm();
  if (!/^[A-Z]{3}$/.test(cur)) return toast(t('err.currency'), true);
  const dt = ($('#dt') as HTMLInputElement).value;
  if (!dt) return toast(t('err.date'), true);

  let store: { name: string; location: string };
  let newStore: { name: string; location: string } | null = null;
  const sel = ($('#storeSel') as HTMLSelectElement).value;
  if (sel === '__new__') {
    const name = ($('#newStoreName') as HTMLInputElement).value.trim();
    if (!name) return toast(t('err.store'), true);
    store = { name, location: ($('#newStoreLoc') as HTMLInputElement).value.trim() };
    if (($('#saveStore') as HTMLInputElement).checked) newStore = store;
  } else if (sel) {
    const s = S.stores.find((x) => x.id === sel);
    if (!s) return toast(t('err.store'), true);
    store = { name: s.name, location: s.location || '' };
  } else return toast(t('err.store'), true);

  if (error) return toast(t(error), true);
  if (!draft.items.length) return toast(t('err.noItems'), true);

  // A new category typed in an item row must have a name before the receipt is saved.
  const newCats = [...new Set(draft.items.map((i) => i._newCategory).filter(Boolean))] as string[];
  for (const c of newCats) if (!c) return toast(t('err.category'), true);

  const input = { store, purchasedAt: dt, currency: cur, notes: ($('#notes') as HTMLTextAreaElement).value, ...draft };
  const res = await api.saveReceipt(input, S.editing ? S.editing.key : null);
  if (res.error) return toast(t('err.save', { message: res.error }), true);
  if (newStore) await api.upsertStore(newStore);
  for (const c of newCats) await api.upsertCategory({ name: c });
  localStorage.setItem('lastCurrency', cur);
  const lastTax = [...draft.items].reverse().find((i) => i.taxRatePct !== null);
  if (lastTax) localStorage.setItem('lastTaxRate', String(lastTax.taxRatePct));
  await reload();
  S.selectedKey = res.receipt.key;
  S.editing = null;
  await openDetail(res.receipt.key);
  toast(t('toast.saved', { id: res.receipt.id }));
}

// ---------- overview ----------
const PERIODS: Period[] = ['day', 'week', 'month', 'quarter', 'year'];
const DRILL: Record<string, Period> = { week: 'day', month: 'day', quarter: 'month', year: 'month' };
const dateOf = (iso: string): Date => {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(y, m - 1, d);
};

function periodTitle(period: Period, range: { from: string; to: string }): string {
  const [y, m] = range.from.split('-').map(Number);
  switch (period) {
    case 'day':
      return new Intl.DateTimeFormat(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(
        dateOf(range.from),
      );
    case 'week': {
      const [wy, w] = periodKey(range.from, 'week').split('-W');
      return t('rep.weekLabel', { w: Number(w), y: wy });
    }
    case 'month':
      return new Intl.DateTimeFormat(locale(), { month: 'long', year: 'numeric' }).format(new Date(y, m - 1, 1));
    case 'quarter':
      return `Q${Math.ceil(m / 3)} ${y}`;
    default:
      return String(y);
  }
}
const bucketLabel = (period: Period, b: { key: string; from: string }): string =>
  period === 'week'
    ? new Intl.DateTimeFormat(locale(), { weekday: 'short' }).format(dateOf(b.key))
    : period === 'month'
      ? String(Number(b.key.slice(8)))
      : new Intl.DateTimeFormat(locale(), { month: 'short' }).format(dateOf(b.from));
const bucketTitle = (period: Period, b: { key: string; from: string }): string =>
  period === 'week' || period === 'month'
    ? fmtDate(b.key)
    : new Intl.DateTimeFormat(locale(), { month: 'long', year: 'numeric' }).format(dateOf(b.from));
const fmtChange = (x: number): string =>
  new Intl.NumberFormat(locale(), { style: 'percent', maximumFractionDigits: 0, signDisplay: 'exceptZero' }).format(x);

function yearSelect(field: string, y: number): string {
  const now = new Date().getFullYear();
  const years = S.receipts.map((r) => Number(r.purchasedAt.slice(0, 4)));
  const lo = Math.min(y, now, ...years);
  const hi = Math.max(y, now, ...years);
  let opts = '';
  for (let v = lo; v <= hi; v++) opts += `<option${v === y ? ' selected' : ''}>${v}</option>`;
  return `<select data-rep="${field}" aria-label="${t('rep.year')}">${opts}</select>`;
}
function pickerHtml(period: Period, range: { from: string; to: string }): string {
  const [y, m] = range.from.split('-').map(Number);
  switch (period) {
    case 'day':
      return `<input type="date" data-rep="anchor" value="${range.from}">`;
    case 'week':
      return `<input type="week" data-rep="week" value="${periodKey(range.from, 'week')}">`;
    case 'month':
      return `<input type="month" data-rep="month" value="${range.from.slice(0, 7)}">`;
    case 'quarter':
      return `<select data-rep="quarter" aria-label="${t('rep.quarter')}">${[1, 2, 3, 4]
        .map((q) => `<option value="${q}"${q === Math.ceil(m / 3) ? ' selected' : ''}>Q${q}</option>`)
        .join('')}</select>${yearSelect('qyear', y)}`;
    default:
      return yearSelect('year', y);
  }
}

async function refreshReport(): Promise<void> {
  const R = S.report;
  S.reportData = await api.buildReport(R.period, R.anchor, R.currency);
}

// A control of the overview changed: turn its value into a date inside the chosen period.
async function setReport(field: string, v: string): Promise<void> {
  const R = S.report;
  const [y, m] = periodRange(R.period, R.anchor).from.split('-').map(Number);
  const p2 = (n: number): string => String(n).padStart(2, '0');
  if (field === 'currency') R.currency = v;
  else if (field === 'anchor') {
    if (v) R.anchor = v;
  } else if (field === 'week') {
    const mm = /^(\d{4})-W(\d{2})$/.exec(v);
    if (mm) R.anchor = isoWeekStart(Number(mm[1]), Number(mm[2]));
  } else if (field === 'month') {
    if (/^\d{4}-\d{2}$/.test(v)) R.anchor = `${v}-01`;
  } else if (field === 'quarter') R.anchor = `${y}-${p2((Number(v) - 1) * 3 + 1)}-01`;
  else if (field === 'qyear') R.anchor = `${v}-${p2(m)}-01`;
  else if (field === 'year') R.anchor = `${v}-01-01`;
  await refreshReport();
  render();
}

function reportHtml(): string {
  const R = S.reportData;
  const p = S.report.period;
  if (!R) return `<header class="head"><h1>${t('rep.title')}</h1></header><p class="empty">${t('rep.noData')}</p>`;
  const cur = R.currency;
  const seg = PERIODS.map(
    (x) =>
      `<button type="button" class="seg-btn${x === p ? ' on' : ''}" data-action="repPeriod" data-period="${x}" aria-pressed="${x === p}">${t('rep.' + x)}</button>`,
  ).join('');
  const sub =
    p === 'week' || p === 'quarter'
      ? ` <span class="muted">${esc(fmtDate(R.range.from))} – ${esc(fmtDate(R.range.to))}</span>`
      : '';
  const controls = `<div class="period-bar"><div class="seg" role="group">${seg}</div>
    <div class="row"><button class="btn" data-action="repPrev" title="${t('rep.prev')}" aria-label="${t('rep.prev')}">◀</button>${pickerHtml(p, R.range)}
    <button class="btn" data-action="repNext" title="${t('rep.next')}" aria-label="${t('rep.next')}">▶</button>
    <button class="btn" data-action="repToday">${t('rep.today.' + p)}</button></div>
    ${R.currencies.length ? `<label class="field inline"><span>${t('rep.currency')}</span><select data-rep="currency">${R.currencies.map((c) => `<option${c.code === cur ? ' selected' : ''}>${esc(c.code)}</option>`).join('')}</select></label>` : ''}</div>
    <h2 class="period-title">${esc(periodTitle(p, R.range))}${sub}</h2>`;
  const head = `<header class="head"><h1>${t('rep.title')}</h1><div class="row">${R.receipts.length ? `<button class="btn" data-action="exportCsv">${t('rep.export')}</button>` : ''}</div></header>`;
  if (!R.receipts.length) return `${head}${controls}<p class="empty">${t('rep.noData')}</p>`;

  const stat = (label: string, value: string | number, extra = ''): string =>
    `<div class="stat"><div class="stat-label">${label}</div><div class="stat-value">${value}</div>${extra}</div>`;
  const vsPrev =
    R.previous.totalMinor > 0
      ? `<div class="stat-sub muted">${esc(
          t('rep.vsPrev', {
            change: fmtChange((R.totals.totalMinor - R.previous.totalMinor) / R.previous.totalMinor),
            period: periodTitle(p, R.previous.range),
          }),
        )}</div>`
      : '';
  const share = (v: number, whole: number): string => (whole > 0 ? `${Math.round((v / whole) * 100)} %` : '');

  let chart = '';
  if (R.buckets.length) {
    const max = Math.max(...R.buckets.map((b) => b.totalMinor), 1);
    chart = `<h2>${t(p === 'quarter' || p === 'year' ? 'rep.byMonth' : 'rep.byDay')}</h2><div class="cols" style="--n:${R.buckets.length}">${R.buckets
      .map((b) => {
        const tip = `${bucketTitle(p, b)}: ${fmtMoney(b.totalMinor, cur)}${b.count ? ` · ${tp('list.count', b.count)}` : ''}`;
        return `<button type="button" class="col" data-action="repDrill" data-period="${DRILL[p]}" data-anchor="${b.from}" title="${esc(tip)}">
        <span class="col-area"><span class="col-bar${b.totalMinor > 0 ? '' : ' zero'}" style="height:${Math.max(0, (b.totalMinor / max) * 100).toFixed(1)}%"></span></span>
        <span class="col-label">${esc(bucketLabel(p, b))}</span></button>`;
      })
      .join('')}</div>`;
  }

  const catSum = R.byCategory.reduce((s, c) => s + c.totalMinor, 0);
  const byCategory = R.byCategory.length
    ? `<h2>${t('rep.byCategory')}</h2>
    <table class="table"><thead><tr><th>${t('form.category')}</th><th class="num">${t('rep.share')}</th><th class="num">${t('col.total')}</th></tr></thead><tbody>
    ${R.byCategory
      .map(
        (c) =>
          `<tr><td>${c.name ? esc(c.name) : `<span class="muted">${t('rep.uncategorized')}</span>`}</td><td class="num">${share(c.totalMinor, catSum)}</td><td class="num">${fmtMoney(c.totalMinor, cur)}</td></tr>`,
      )
      .join('')}</tbody></table>
    <p class="muted foot">${t('rep.categoryNote')}</p>`
    : '';

  return `${head}${controls}
    <div class="stats">${stat(t('rep.spent'), fmtMoney(R.totals.totalMinor, cur), vsPrev)}${stat(t('rep.tax'), fmtMoney(R.totals.taxMinor, cur))}
    ${stat(t('rep.receipts'), R.totals.count)}${stat(t('rep.average'), fmtMoney(R.average, cur))}</div>
    ${R.currencies.length > 1 ? `<p class="muted">${t('rep.otherCurrencies')}</p>` : ''}
    ${chart}
    <h2>${t('rep.byStore')}</h2>
    <table class="table"><thead><tr><th>${t('col.store')}</th><th class="num">${t('rep.receipts')}</th><th class="num">${t('rep.share')}</th><th class="num">${t('col.total')}</th></tr></thead><tbody>
    ${R.byStore
      .map(
        (s) =>
          `<tr><td>${esc(s.name)}</td><td class="num">${s.count}</td><td class="num">${share(s.totalMinor, R.totals.totalMinor)}</td><td class="num">${fmtMoney(s.totalMinor, cur)}</td></tr>`,
      )
      .join('')}</tbody></table>
    ${byCategory}
    <h2>${t('rep.list')}</h2>
    <table class="table clickable"><thead><tr><th>${t('col.date')}</th><th>${t('col.id')}</th><th>${t('col.store')}</th><th class="num">${t('col.total')}</th></tr></thead><tbody>
    ${R.receipts
      .map(
        (r) =>
          `<tr data-action="open" data-key="${esc(r.key)}"><td>${fmtDateTime(r.purchasedAt)}</td><td class="mono">${esc(r.id)}</td><td>${storeLabel(r)}</td><td class="num">${fmtMoney(r.totalMinor, cur)}</td></tr>`,
      )
      .join('')}</tbody></table>`;
}

// ---------- stores ----------
function storesHtml(): string {
  const e = S.storeEdit;
  const rows = S.stores.length
    ? `<table class="table"><thead><tr><th>${t('stores.name')}</th><th>${t('stores.location')}</th><th></th></tr></thead><tbody>
    ${S.stores
      .map(
        (s) => `<tr><td>${esc(s.name)}</td><td>${esc(s.location || '')}</td><td class="num"><button class="btn small" data-action="storeEdit" data-id="${esc(s.id)}">${t('common.edit')}</button>
    <button class="btn small danger" data-action="storeDelete" data-id="${esc(s.id)}">${t('common.delete')}</button></td></tr>`,
      )
      .join('')}</tbody></table>`
    : `<p class="empty">${t('stores.empty')}</p>`;
  return `<header class="head"><h1>${t('stores.title')}</h1></header><p class="muted">${t('stores.intro')}</p>
    <div class="form card"><h2>${e ? t('stores.editTitle') : t('stores.add')}</h2><div class="grid2">
    <label class="field"><span>${t('stores.name')}</span><input id="stName" type="text" value="${esc(e ? e.name : '')}"></label>
    <label class="field"><span>${t('stores.location')}</span><input id="stLoc" type="text" value="${esc(e ? e.location : '')}"></label></div>
    <div class="row"><button class="btn primary" data-action="storeSave">${t('common.save')}</button>
    ${e ? `<button class="btn" data-action="storeCancel">${t('common.cancel')}</button>` : ''}</div></div>${rows}`;
}

// ---------- categories ----------
function categoriesHtml(): string {
  const e = S.catEdit;
  const rows = S.categories.length
    ? `<table class="table"><thead><tr><th>${t('categories.name')}</th><th></th></tr></thead><tbody>
    ${S.categories
      .map(
        (c) => `<tr><td>${esc(c.name)}</td><td class="num"><button class="btn small" data-action="catEdit" data-id="${esc(c.id)}">${t('common.edit')}</button>
    <button class="btn small danger" data-action="catDelete" data-id="${esc(c.id)}">${t('common.delete')}</button></td></tr>`,
      )
      .join('')}</tbody></table>`
    : `<p class="empty">${t('categories.empty')}</p>`;
  return `<header class="head"><h1>${t('categories.title')}</h1></header><p class="muted">${t('categories.intro')}</p>
    <div class="form card"><h2>${e ? t('categories.editTitle') : t('categories.add')}</h2>
    <label class="field"><span>${t('categories.name')}</span><input id="catName" type="text" value="${esc(e ? e.name : '')}"></label>
    <div class="row"><button class="btn primary" data-action="catSave">${t('common.save')}</button>
    ${e ? `<button class="btn" data-action="catCancel">${t('common.cancel')}</button>` : ''}</div></div>${rows}`;
}

// ---------- settings ----------
function settingsHtml(): string {
  return `<header class="head"><h1>${t('settings.title')}</h1></header>
    <section class="card"><h2>${t('settings.folder')}</h2><p class="path mono">${esc(S.folder)}</p><p class="muted">${t('settings.folderHelp')}</p>
    <div class="row"><button class="btn primary" data-action="chooseFolder">${t('settings.change')}</button>
    <button class="btn" data-action="openFolder">${t('settings.open')}</button>
    <button class="btn" data-action="import">${t('list.import')}</button></div></section>
    <section class="card"><h2>${t('settings.language')}</h2>${langSelect()}</section>
    <section class="card"><h2>${t('settings.appearance')}</h2><label class="field inline"><span>${t('settings.theme')}</span>
      <select id="themeSel">${['system', 'light', 'dark'].map((v) => `<option value="${v}"${S.theme === v ? ' selected' : ''}>${t('theme.' + v)}</option>`).join('')}</select></label></section>
    ${S.updateRepo ? `<section class="card"><h2>${t('settings.updates')}</h2>
      <label class="check"><input id="updSwitch" type="checkbox"${S.checkUpdates ? ' checked' : ''}> ${t('settings.checkUpdates')}</label>
      <p class="muted">${t('settings.updatesHelp')}</p></section>` : ''}
    <section class="card"><h2>${t('settings.version')}</h2><p><span class="mono">${esc(S.version)}</span> <span data-update-slot>${updateNoteHtml()}</span></p></section>`;
}

// ---------- categories combo ----------
const categoryOptions = (): string[] => S.categories.map((c) => c.name);
// "groceries" typed by hand becomes "Groceries" when that spelling already exists, so categories do not split by case.
const canonicalCategory = (typed: unknown): string => {
  const c = String(typed || '').trim();
  return categoryOptions().find((x) => x.toLowerCase() === c.toLowerCase()) || c;
};

// ---------- tax-rate and category menus ----------
const combo = {
  target: null as HTMLInputElement | null,
  picking: false,
  entries(): { value: string; label: string }[] {
    return TAX_RATES.map((r) => ({ value: pctToInput(r), label: `${fmtPct(r)} %` }));
  },
  open(input: HTMLInputElement, filter = ''): void {
    const m = $('#comboMenu');
    if (!m) return;
    const all = this.entries();
    const typed = filter.trim();
    const f = typed.toLowerCase();
    const list = all.filter((e) => !f || e.label.toLowerCase().includes(f));
    const html = list.map((e) => `<button type="button" data-action="pickOption" data-value="${esc(e.value)}">${esc(e.label)}</button>`).join('');
    if (!html) {
      this.close();
      return;
    }
    this.target = input;
    m.innerHTML = html;
    const b = input.getBoundingClientRect();
    m.style.left = `${b.left}px`;
    m.style.top = `${b.bottom + 2}px`;
    m.style.minWidth = `${b.width}px`;
    m.hidden = false;
  },
  close(): void {
    const m = $('#comboMenu');
    if (m) m.hidden = true;
    this.target = null;
  },
};
const isCombo = (el: Element | null): boolean => !!(el && el.classList && el.classList.contains('i-tax'));

// ---------- detail loader ----------
async function openDetail(key: string): Promise<void> {
  S.selectedKey = key;
  S.view = 'detail';
  const r = S.receipts.find((x) => x.key === key);
  S.detailTotals = r ? await api.previewTotals(r) : null;
  render();
  window.scrollTo(0, 0);
}

interface ActionDataset {
  [k: string]: string;
}

const actions: Record<string, (d: ActionDataset, el: HTMLElement) => void | Promise<void>> = {
  nav: (d) => {
    S.editing = null;
    S.storeEdit = null;
    S.catEdit = null;
    const view = d.view === 'new' ? 'form' : d.view;
    if (view === 'report') {
      S.view = 'report';
      void refreshReport().then(render);
    } else go(view);
  },
  new: () => {
    S.editing = null;
    go('form');
  },
  open: (d) => {
    S.backView = S.view === 'report' ? 'report' : 'list';
    void openDetail(d.key);
  },
  edit: (d) => {
    S.editing = S.receipts.find((r) => r.key === d.key) || null;
    go('form');
  },
  cancelForm: () => {
    const back = S.editing ? 'detail' : 'list';
    if (S.editing) S.selectedKey = S.editing.key;
    S.editing = null;
    if (back === 'detail' && S.editing === null && S.selectedKey) {
      void openDetail(S.selectedKey);
    } else go(back);
  },
  saveForm: () => saveForm(),
  addRow: () => {
    // A new row starts with the tax rate and category of the row above.
    const prev = $$('#items .i-tax').pop() as HTMLInputElement | undefined;
    const prevCat = $$('#items .i-cat').pop() as HTMLSelectElement | undefined;
    const rate = prev ? parsePercent(prev.value) : lastRate();
    const tbody = $('#items tbody');
    if (!tbody) return;
    const cur = ($('#cur') as HTMLInputElement).value.trim().toUpperCase() || 'EUR';
    tbody.insertAdjacentHTML(
      'beforeend',
      itemRowHtml(emptyItem(Number.isNaN(rate as number) ? null : (rate as number), prevCat ? prevCat.value : ''), cur),
    );
    const names = $$('#items .i-name');
    (names.pop() as HTMLInputElement | undefined)?.focus();
    updateTotals();
  },
  pickOption: (d) => {
    const input = combo.target;
    if (!input) return;
    input.value = d.value;
    combo.close();
    combo.picking = true;
    input.dispatchEvent(new Event('input', { bubbles: true })); // updates the totals
    combo.picking = false;
  },
  removeRow: (_d, el) => {
    if ($$('#items .item-row').length > 1) (el.closest('tr') as HTMLElement)?.remove();
    else
      el.closest('tr')?.querySelectorAll('input').forEach((i) => {
        (i as HTMLInputElement).value = '';
      });
    updateTotals();
  },
  delete: async (d) => {
    const r = S.receipts.find((x) => x.key === d.key);
    if (!r || !confirm(t('detail.confirmDelete', { id: r.id }))) return;
    const res = await api.deleteReceipt(d.key);
    if ('error' in res && (res as { error?: string }).error) return toast((res as { error?: string }).error as string, true);
    await reload();
    go(S.backView);
    toast(t('toast.deleted', { id: r.id }));
  },
  import: async () => {
    const res = await api.importReceipts();
    if (res.canceled) return;
    await reload();
    render();
    toast(t('toast.import', res as unknown as Record<string, string | number>));
  },
  chooseFolder: async () => {
    const res = await api.chooseFolder();
    if (res.canceled) return;
    if (res.error) return toast(t('err.folder'), true);
    if (res.state) applyState(res.state);
    await reload();
    if (S.view === 'form') S.view = 'list';
    render();
  },
  openFolder: () => {
    void api.openFolder();
  },
  exportCsv: async () => {
    const R = S.reportData;
    if (!R) return;
    const headers = [t('csv.id'), t('csv.date'), t('csv.store'), t('csv.location'), t('csv.tax'), t('csv.total'), t('csv.currency')];
    const res = await api.exportCsv(
      S.report.period,
      S.report.anchor,
      R.currency,
      getLang(),
      headers,
      t('rep.csvName', { key: R.key }),
    );
    if (res.ok) toast(t('toast.csv'));
  },
  repPeriod: async (d) => {
    S.report.period = d.period as Period;
    await refreshReport();
    render();
  },
  repPrev: async () => {
    S.report.anchor = shiftAnchor(S.report.period, S.report.anchor, -1);
    await refreshReport();
    render();
  },
  repNext: async () => {
    S.report.anchor = shiftAnchor(S.report.period, S.report.anchor, 1);
    await refreshReport();
    render();
  },
  repToday: async () => {
    S.report.anchor = todayISO();
    await refreshReport();
    render();
  },
  repDrill: async (d) => {
    S.report.period = d.period as Period;
    S.report.anchor = d.anchor;
    await refreshReport();
    render();
  },
  openRelease: () => {
    void api.openRelease();
  },
  storeSave: async () => {
    const name = ($('#stName') as HTMLInputElement).value.trim();
    if (!name) return toast(t('err.store'), true);
    S.stores = (await api.upsertStore({
      id: S.storeEdit ? S.storeEdit.id : undefined,
      name,
      location: ($('#stLoc') as HTMLInputElement).value.trim(),
    })) as SavedStore[];
    S.storeEdit = null;
    render();
  },
  storeEdit: (d) => {
    S.storeEdit = S.stores.find((s) => s.id === d.id) || null;
    render();
  },
  storeCancel: () => {
    S.storeEdit = null;
    render();
  },
  storeDelete: async (d) => {
    const s = S.stores.find((x) => x.id === d.id);
    if (!s || !confirm(t('stores.confirmDelete', { name: s.name }))) return;
    S.stores = (await api.deleteStore(d.id)) as SavedStore[];
    S.storeEdit = null;
    render();
  },
  catSave: async () => {
    const name = ($('#catName') as HTMLInputElement).value.trim();
    if (!name) return toast(t('err.category'), true);
    S.categories = (await api.upsertCategory({ id: S.catEdit ? S.catEdit.id : undefined, name })) as SavedCategory[];
    S.catEdit = null;
    render();
  },
  catEdit: (d) => {
    S.catEdit = S.categories.find((c) => c.id === d.id) || null;
    render();
  },
  catCancel: () => {
    S.catEdit = null;
    render();
  },
  catDelete: async (d) => {
    const c = S.categories.find((x) => x.id === d.id);
    if (!c || !confirm(t('categories.confirmDelete', { name: c.name }))) return;
    S.categories = (await api.deleteCategory(d.id)) as SavedCategory[];
    S.catEdit = null;
    render();
  },
};

document.addEventListener('click', async (e) => {
  const target = e.target as Element;
  if (isCombo(target)) combo.open(target as HTMLInputElement);
  const el = target.closest('[data-action]') as HTMLElement | null;
  if (!el) return;
  const fn = actions[el.dataset.action || ''];
  if (fn) await fn(el.dataset as ActionDataset, el);
});
document.addEventListener('input', (e) => {
  const el = e.target as HTMLElement;
  if (el.dataset && el.dataset.filter) {
    S.filters[el.dataset.filter as keyof Filters] = (el as HTMLInputElement).value;
    const body = $('#listBody');
    if (body) body.innerHTML = listBodyHtml();
  }
  // Typing in a tax rate hides the menu (a click shows it again).
  if (isCombo(el) && !combo.picking) combo.close();
  // Choosing "+ New category…" shows the free-text field next to the select.
  if (el.classList && el.classList.contains('i-cat')) {
    const row = el.closest('.item-row');
    const blk = row && row.querySelector('.i-cat-newblk');
    if (blk) (blk as HTMLElement).hidden = (el as HTMLSelectElement).value !== '__new__';
  }
  if (el.closest && el.closest('#receiptForm')) updateTotals();
});
document.addEventListener('focusin', (e) => {
  const t2 = e.target as HTMLElement;
  if (t2.classList && t2.classList.contains('i-disc')) (t2 as HTMLInputElement).select();
  if (isCombo(t2)) {
    (t2 as HTMLInputElement).select();
    combo.open(t2 as HTMLInputElement);
  }
});
document.addEventListener('focusout', (e) => {
  if (isCombo(e.target as Element)) combo.close();
});
// Pressing a menu entry must not take the focus away from the field, or the menu would close before the click.
document.addEventListener('mousedown', (e) => {
  const t2 = e.target as Element;
  if (t2.closest && t2.closest('#comboMenu')) e.preventDefault();
});
document.addEventListener('keydown', (e) => {
  if ((e as KeyboardEvent).key === 'Escape') combo.close();
});
// The page scrolling moves the field away from the menu, so the menu closes. Scrolling inside the menu itself must not.
window.addEventListener(
  'scroll',
  (e) => {
    const t2 = e.target as Element;
    if (t2 && t2.closest && t2.closest('#comboMenu')) return;
    combo.close();
  },
  true,
);
window.addEventListener('resize', () => combo.close());
document.addEventListener('change', async (e) => {
  const el = e.target as HTMLElement;
  if (el.id === 'langSel') {
    applyState(await api.setLanguage((el as HTMLSelectElement).value));
    render();
  } else if (el.id === 'themeSel') applyState(await api.setTheme((el as HTMLSelectElement).value));
  else if (el.id === 'updSwitch') {
    applyState(await api.setCheckUpdates((el as HTMLInputElement).checked));
    refreshUpdateNote();
  } else if (el.id === 'storeSel') {
    const blk = $('#newStore');
    if (blk) blk.hidden = (el as HTMLSelectElement).value !== '__new__';
  } else if (el.classList && el.classList.contains('i-cat')) {
    const row = el.closest('.item-row');
    const blk = row && row.querySelector('.i-cat-newblk');
    if (blk) (blk as HTMLElement).hidden = (el as HTMLSelectElement).value !== '__new__';
  } else if (el.dataset && el.dataset.rep) void setReport(el.dataset.rep, (el as HTMLInputElement).value);
});

init();