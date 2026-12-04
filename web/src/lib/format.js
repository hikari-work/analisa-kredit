// Wire = JSON numbers. These helpers exist only for display and for parsing
// what the user typed into the masked money input.

const MONEY = new Intl.NumberFormat('en-US', { maximumFractionDigits: 2 });

export function formatRupiah(n) {
  if (n === null || n === undefined || n === '') return '';
  const v = Number(n);
  if (!Number.isFinite(v)) return '';
  return MONEY.format(v);
}

export function parseRupiah(s) {
  if (s === null || s === undefined || s === '') return null;
  const cleaned = String(s).replace(/[^0-9-]/g, '');
  if (cleaned === '' || cleaned === '-') return null;
  const v = Number(cleaned);
  return Number.isFinite(v) ? v : null;
}

const pad = (n) => String(n).padStart(2, '0');

function toDate(value) {
  if (value instanceof Date) return value;
  const s = String(value);
  const dateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (dateOnly) {
    return new Date(Number(dateOnly[1]), Number(dateOnly[2]) - 1, Number(dateOnly[3]));
  }
  return new Date(s);
}

export function formatDate(s) {
  if (!s) return '';
  const d = toDate(s);
  if (Number.isNaN(d.getTime())) return String(s);
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()}`;
}

export function parseDateInput(text) {
  const s = String(text ?? '').trim();
  if (s === '') return '';
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(s);
  const dayFirst = /^(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})$/.exec(s);
  let year;
  let month;
  let day;
  if (iso) {
    [, year, month, day] = iso;
  } else if (dayFirst) {
    [, day, month, year] = dayFirst;
  } else {
    return null;
  }
  const y = Number(year);
  const m = Number(month);
  const d = Number(day);
  const date = new Date(y, m - 1, d);
  if (date.getFullYear() !== y || date.getMonth() !== m - 1 || date.getDate() !== d) return null;
  return `${year}-${pad(m)}-${pad(d)}`;
}

export function maskDateDigits(raw) {
  const digits = String(raw).replace(/\D/g, '').slice(0, 8);
  if (digits.length <= 2) return digits;
  if (digits.length <= 4) return `${digits.slice(0, 2)}/${digits.slice(2)}`;
  return `${digits.slice(0, 2)}/${digits.slice(2, 4)}/${digits.slice(4)}`;
}

export function formatDateTime(s) {
  if (!s) return '';
  const d = toDate(s);
  if (Number.isNaN(d.getTime())) return String(s);
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function todayJakarta() {
  const now = new Date(Date.now() + 7 * 3600 * 1000);
  return now.toISOString().slice(0, 10);
}

export function formatPercent(n) {
  if (n === null || n === undefined || n === '') return '';
  return `${Number(n).toLocaleString('id-ID', { maximumFractionDigits: 4 })}%`;
}

export function titleCase(s) {
  if (s === null || s === undefined) return s;
  return String(s).replace(/(^|[\s\-'’./])(\p{L})/gu, (_, sep, ch) => sep + ch.toUpperCase());
}

export function formatIsoDatesInText(s) {
  if (s === null || s === undefined) return s;
  return String(s).replace(/\b(\d{4})-(\d{2})-(\d{2})\b/g, (_, y, m, d) => `${d}/${m}/${y}`);
}
