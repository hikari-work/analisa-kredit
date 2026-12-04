import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  formatRupiah,
  parseRupiah,
  formatDate,
  formatDateTime,
  parseDateInput,
  maskDateDigits,
  titleCase,
  formatIsoDatesInText
} from '../src/lib/format.js';
import titlecase from '../src/lib/titlecase.js';

assert.equal(formatRupiah(550000000), '550,000,000');
assert.equal(formatRupiah(0), '0');
assert.equal(formatRupiah(null), '');
assert.equal(formatRupiah(-1250000), '-1,250,000');
assert.equal(parseRupiah('550,000,000'), 550000000);
assert.equal(parseRupiah('1,234'), 1234);
assert.equal(parseRupiah('-1,000'), -1000);
assert.equal(formatDate('2026-12-02'), '02/12/2026');
assert.equal(formatDateTime(new Date(2026, 11, 2, 10, 5)), '02/12/2026 10:05');
assert.equal(parseDateInput('02/12/2026'), '2026-12-02');
assert.equal(parseDateInput('2/12/2026'), '2026-12-02');
assert.equal(parseDateInput('2-12-2026'), '2026-12-02');
assert.equal(parseDateInput('2026-12-02'), '2026-12-02');
assert.equal(parseDateInput(''), '');
assert.equal(parseDateInput('31/02/2026'), null);
assert.equal(parseDateInput('2026-13-01'), null);
assert.equal(parseDateInput('02/12'), null);
assert.equal(parseDateInput('abc'), null);
assert.equal(maskDateDigits('0'), '0');
assert.equal(maskDateDigits('021'), '02/1');
assert.equal(maskDateDigits('0212'), '02/12');
assert.equal(maskDateDigits('02122026'), '02/12/2026');
assert.equal(maskDateDigits('02/12/2026'), '02/12/2026');
assert.equal(titleCase('budi santoso'), 'Budi Santoso');
assert.equal(titleCase("budi-santoso o'neil"), "Budi-Santoso O'Neil");
assert.equal(titleCase(''), '');
assert.equal(formatIsoDatesInText('Tanggal 2026-12-02 Atas Nama'), 'Tanggal 02/12/2026 Atas Nama');

const listeners = {};
const el = {
  value: 'budi santoso',
  selectionStart: 12,
  setSelectionRange(pos) {
    this.selectionStart = pos;
  },
  addEventListener(type, fn) {
    listeners[type] = fn;
  },
  removeEventListener() {},
  dispatchEvent() {}
};
titlecase.mounted(el);
listeners.input();
assert.equal(el.value, 'Budi Santoso');
assert.equal(el.selectionStart, 12);
listeners.input();
assert.equal(el.value, 'Budi Santoso');

// Every date field must go through DateInput, which shows DD/MM/YYYY.
const srcDir = fileURLToPath(new URL('../src', import.meta.url));
const nativeDateInputs = [];
(function walk(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(path);
    } else if (entry.name.endsWith('.vue')) {
      const rel = relative(srcDir, path).split('\\').join('/');
      if (rel === 'components/DateInput.vue') continue;
      if (/type=["']date["']/.test(readFileSync(path, 'utf8'))) nativeDateInputs.push(rel);
    }
  }
})(srcDir);
assert.deepEqual(nativeDateInputs, [], `native date inputs left: ${nativeDateInputs.join(', ')}`);

console.log('format helpers and titlecase directive: all assertions passed');
