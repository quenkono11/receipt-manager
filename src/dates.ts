// Presentation date helpers for the report picker (ported from renderer/reports.js).
// These are UI date math only; the authoritative report aggregation lives in Rust.
import type { Period } from './types.js';

const pad = (n: number): string => String(n).padStart(2, '0');
const toISO = (d: Date): string => `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`;
const fromISO = (s: string): Date => {
  const [y, m, d] = s.slice(0, 10).split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d));
};
export const addDays = (s: string, n: number): string => {
  const d = fromISO(s);
  d.setUTCDate(d.getUTCDate() + n);
  return toISO(d);
};
const monthStart = (y: number, m0: number): string => toISO(new Date(Date.UTC(y, m0, 1)));
const monthEnd = (y: number, m0: number): string => toISO(new Date(Date.UTC(y, m0 + 1, 0)));

// ISO 8601 week.
export function isoWeek(y: number, m: number, d: number): [number, number] {
  const date = new Date(Date.UTC(y, m - 1, d));
  const dayNum = date.getUTCDay() || 7;
  date.setUTCDate(date.getUTCDate() + 4 - dayNum);
  const yearStart = new Date(Date.UTC(date.getUTCFullYear(), 0, 1));
  return [date.getUTCFullYear(), Math.ceil(((date.getTime() - yearStart.getTime()) / 86400000 + 1) / 7)];
}
// Monday of the given ISO week (January 4th is always in week 1).
export function isoWeekStart(year: number, week: number): string {
  const jan4 = new Date(Date.UTC(year, 0, 4));
  const dow = (jan4.getUTCDay() + 6) % 7;
  jan4.setUTCDate(4 - dow + 7 * (week - 1));
  return toISO(jan4);
}

export function periodKey(dateStr: string, period: Period): string {
  const [y, m, d] = dateStr.slice(0, 10).split('-').map(Number);
  switch (period) {
    case 'day':
      return dateStr.slice(0, 10);
    case 'week': {
      const [wy, w] = isoWeek(y, m, d);
      return `${wy}-W${pad(w)}`;
    }
    case 'month':
      return dateStr.slice(0, 7);
    case 'quarter':
      return `${y}-Q${Math.ceil(m / 3)}`;
    default:
      return String(y);
  }
}

// First and last day (inclusive) of the period that contains `anchor`.
export function periodRange(period: Period, anchor: string): { from: string; to: string } {
  const [y, m] = anchor.slice(0, 10).split('-').map(Number);
  switch (period) {
    case 'day':
      return { from: anchor.slice(0, 10), to: anchor.slice(0, 10) };
    case 'week': {
      const from = addDays(anchor.slice(0, 10), -((fromISO(anchor).getUTCDay() + 6) % 7));
      return { from, to: addDays(from, 6) };
    }
    case 'month':
      return { from: monthStart(y, m - 1), to: monthEnd(y, m - 1) };
    case 'quarter': {
      const q0 = Math.floor((m - 1) / 3) * 3;
      return { from: monthStart(y, q0), to: monthEnd(y, q0 + 2) };
    }
    default:
      return { from: monthStart(y, 0), to: monthEnd(y, 11) };
  }
}

// A date inside the previous (delta -1) or next (delta +1) period.
export function shiftAnchor(period: Period, anchor: string, delta: number): string {
  const { from } = periodRange(period, anchor);
  const [y, m] = from.split('-').map(Number);
  switch (period) {
    case 'day':
      return addDays(from, delta);
    case 'week':
      return addDays(from, 7 * delta);
    case 'month':
      return monthStart(y, m - 1 + delta);
    case 'quarter':
      return monthStart(y, m - 1 + 3 * delta);
    default:
      return monthStart(y + delta, 0);
  }
}