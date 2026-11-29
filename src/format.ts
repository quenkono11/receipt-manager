import { locale } from './i18n.js';

export const esc = (s: unknown): string =>
  String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c] as string));

const pad = (n: number): string => String(n).padStart(2, '0');

export function nowLocal(): string {
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}
export const todayISO = (): string => nowLocal().slice(0, 10);

interface Parts {
  y: number;
  mo: number;
  d: number;
  h: number;
  mi: number;
}
function parts(s: string): Parts | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}))?/.exec(s || '');
  if (!m) return null;
  return { y: +m[1], mo: +m[2], d: +m[3], h: +(m[4] || 0), mi: +(m[5] || 0) };
}
export function fmtDate(s: string): string {
  const p = parts(s);
  if (!p) return String(s || '');
  return new Intl.DateTimeFormat(locale(), { dateStyle: 'medium' }).format(new Date(p.y, p.mo - 1, p.d));
}
export function fmtDateTime(s: string): string {
  const p = parts(s);
  if (!p) return String(s || '');
  return new Intl.DateTimeFormat(locale(), { dateStyle: 'medium', timeStyle: 'short' }).format(
    new Date(p.y, p.mo - 1, p.d, p.h, p.mi),
  );
}

// Number of minor units per major unit (cents per euro; JPY has none).
export function digits(cur: string): number {
  try {
    return new Intl.NumberFormat('en', { style: 'currency', currency: cur }).resolvedOptions().maximumFractionDigits ?? 2;
  } catch {
    return 2;
  }
}
export function fmtMoney(minor: number, cur: string): string {
  const value = (minor || 0) / 10 ** digits(cur);
  try {
    return new Intl.NumberFormat(locale(), { style: 'currency', currency: cur }).format(value);
  } catch {
    return `${value.toFixed(2)} ${cur}`;
  }
}
// Plain number for input fields, in the user's decimal style (12,50 / 12.50).
export function minorToInput(minor: number, cur: string): string {
  const d = digits(cur);
  return new Intl.NumberFormat(locale(), {
    minimumFractionDigits: d,
    maximumFractionDigits: d,
    useGrouping: false,
  }).format((minor || 0) / 10 ** d);
}

// "12,50", "12.50", "1.234,56", "1,234.56" -> minor units. Returns null if not a number.
export function parseMoney(str: unknown, cur: string): number | null {
  let s = String(str ?? '').replace(/[^\d.,-]/g, '');
  const neg = s.startsWith('-');
  s = s.replace(/-/g, '');
  if (!/\d/.test(s)) return null;
  const d = digits(cur);
  const lastComma = s.lastIndexOf(',');
  const lastDot = s.lastIndexOf('.');
  const last = Math.max(lastComma, lastDot);
  let intPart = s;
  let frac = '';
  if (last >= 0) {
    const sep = s[last];
    const after = s.slice(last + 1);
    const count = s.split(sep).length - 1;
    const bothKinds = lastComma >= 0 && lastDot >= 0;
    const isDecimal = bothKinds || (count === 1 && (after.length !== 3 || d === 3));
    if (isDecimal) {
      intPart = s.slice(0, last).replace(/[.,]/g, '');
      frac = after;
    } else {
      intPart = s.replace(/[.,]/g, '');
    }
  }
  const value = Number(`${intPart || '0'}.${frac || '0'}`);
  if (!Number.isFinite(value)) return null;
  const minor = Math.round(value * 10 ** d);
  return neg ? -minor : minor;
}
// Quantity like "2", "0,75" or "1.5"
export function parseQty(str: unknown): number {
  const n = Number(String(str ?? '').trim().replace(',', '.'));
  return Number.isFinite(n) ? n : NaN;
}

// "19", "7,5", "10 %" -> number between 0 and 100. Empty -> null, invalid -> NaN.
export function parsePercent(str: unknown): number | null {
  const s = String(str ?? '').replace('%', '').trim().replace(',', '.');
  if (s === '') return null;
  const n = Number(s);
  return Number.isFinite(n) && n >= 0 && n <= 100 ? n : NaN;
}
export function pctToInput(n: unknown): string {
  if (n === null || n === undefined || !Number.isFinite(Number(n))) return '';
  return new Intl.NumberFormat(locale(), { maximumFractionDigits: 2, useGrouping: false }).format(Number(n));
}
export const fmtPct = (n: number): string => new Intl.NumberFormat(locale(), { maximumFractionDigits: 2 }).format(n);

// Presentation-only: per-line item total for the form grid (NOT the authoritative receipt totals,
// which come from the Rust `preview_totals` command). Mirrors itemLine() in lib/receipts.js.
const rnd = (x: number): number => {
  const v = Number(x.toFixed(6));
  return v < 0 ? -Math.round(-v) : Math.round(v);
};
export function itemLineAfterItem(quantity: number, unitPriceMinor: number, discountPct: number): number {
  const gross = rnd((Number.isFinite(quantity) ? quantity : 0) * (Number.isFinite(unitPriceMinor) ? unitPriceMinor : 0));
  const clamped = Number.isFinite(discountPct) ? Math.min(100, Math.max(0, discountPct)) : 0;
  return rnd((gross * (100 - clamped)) / 100);
}