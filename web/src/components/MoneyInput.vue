<script setup>
import { ref, watch } from 'vue';
import { formatRupiah, parseRupiah } from '../lib/format.js';

const value = defineModel();
const props = defineProps({
  id: { type: String, default: '' },
  placeholder: { type: String, default: '' },
  disabled: Boolean,
  required: Boolean
});

const text = ref(value.value === null || value.value === undefined ? '' : formatRupiah(value.value));

watch(value, (v) => {
  const shown = v === null || v === undefined ? '' : formatRupiah(v);
  if (parseRupiah(text.value) !== v) text.value = shown;
});

function onInput(e) {
  const el = e.target;
  const raw = el.value;
  const caret = el.selectionStart ?? raw.length;
  const digitsBefore = (raw.slice(0, caret).match(/\d/g) || []).length;

  if (raw.trim() === '-') {
    value.value = null;
    text.value = '-';
    if (el.value !== '-') el.value = '-';
    if (typeof el.setSelectionRange === 'function') el.setSelectionRange(1, 1);
    return;
  }

  value.value = parseRupiah(raw);
  const shown = value.value === null || value.value === undefined ? '' : formatRupiah(value.value);
  text.value = shown;
  if (el.value !== shown) el.value = shown;

  let pos = 0;
  let seen = 0;
  while (pos < shown.length && seen < digitsBefore) {
    if (/\d/.test(shown[pos])) seen += 1;
    pos += 1;
  }
  if (typeof el.setSelectionRange === 'function') el.setSelectionRange(pos, pos);
}

function onBlur() {
  text.value = value.value === null || value.value === undefined ? '' : formatRupiah(value.value);
}
</script>

<template>
  <input
    :id="id"
    :placeholder="placeholder"
    :disabled="disabled"
    :required="required"
    inputmode="numeric"
    autocomplete="off"
    :value="text"
    @input="onInput"
    @blur="onBlur"
  />
</template>
