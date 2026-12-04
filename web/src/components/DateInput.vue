<script setup>
import { ref, watch } from 'vue';
import { formatDate, maskDateDigits, parseDateInput } from '../lib/format.js';

const value = defineModel();
const props = defineProps({
  id: { type: String, default: '' },
  min: { type: String, default: '' },
  max: { type: String, default: '' },
  disabled: Boolean,
  required: Boolean
});

const input = ref(null);
const native = ref(null);
const text = ref(formatDate(value.value));
const separatorEntry = ref(false);
const canPick = typeof HTMLInputElement !== 'undefined' && 'showPicker' in HTMLInputElement.prototype;

watch(value, (v) => {
  if (document.activeElement === input.value) return;
  separatorEntry.value = false;
  text.value = formatDate(v);
  input.value?.setCustomValidity('');
});

function setValidity(iso) {
  const el = input.value;
  if (!el) return;
  let msg = '';
  if (iso === null) msg = 'Tanggal harus lengkap dan valid (DD/MM/YYYY).';
  else if (iso !== '' && props.min && iso < props.min) msg = `Tanggal tidak boleh sebelum ${formatDate(props.min)}.`;
  else if (iso !== '' && props.max && iso > props.max) msg = `Tanggal tidak boleh setelah ${formatDate(props.max)}.`;
  el.setCustomValidity(msg);
}

function onInput(e) {
  const el = e.target;
  const raw = el.value;
  const caret = el.selectionStart ?? raw.length;
  const digitsBefore = (raw.slice(0, caret).match(/\d/g) || []).length;
  if (/[/.-]/.test(e.data || '')) separatorEntry.value = true;
  const iso = parseDateInput(raw);

  let shown;
  if (iso !== null) {
    separatorEntry.value = false;
    value.value = iso;
    shown = iso === '' ? '' : formatDate(iso);
  } else if (separatorEntry.value) {
    value.value = '';
    shown = raw.replace(/[^\d/.-]/g, '').slice(0, 10);
  } else {
    value.value = '';
    shown = maskDateDigits(raw);
  }

  text.value = shown;
  setValidity(iso);
  if (el.value !== shown) {
    el.value = shown;
    let pos = 0;
    let seen = 0;
    while (pos < shown.length && seen < digitsBefore) {
      if (/\d/.test(shown[pos])) seen += 1;
      pos += 1;
    }
    if (typeof el.setSelectionRange === 'function') el.setSelectionRange(pos, pos);
  }
}

function onBlur() {
  const iso = parseDateInput(text.value);
  separatorEntry.value = false;
  if (iso === null) {
    if ((text.value.match(/\d/g) || []).length >= 8) {
      setValidity(null);
      return;
    }
    text.value = formatDate(value.value);
  } else {
    text.value = formatDate(iso);
    if (value.value !== iso) value.value = iso;
  }
  setValidity(parseDateInput(text.value));
}

function openPicker() {
  const el = native.value;
  if (!el) return;
  el.value = value.value || '';
  try {
    el.showPicker();
  } catch {
  }
}

function onNative(e) {
  const iso = parseDateInput(e.target.value);
  if (iso === null) return;
  separatorEntry.value = false;
  value.value = iso;
  text.value = formatDate(iso);
  setValidity(iso);
}
</script>

<template>
  <span class="date-input">
    <input
      ref="input"
      :id="id"
      type="text"
      inputmode="numeric"
      autocomplete="off"
      placeholder="DD/MM/YYYY"
      maxlength="10"
      :value="text"
      :disabled="disabled"
      :required="required"
      @input="onInput"
      @blur="onBlur"
      @keydown.enter="$event.target.blur()"
    />
    <button
      v-if="canPick"
      type="button"
      class="date-pick"
      :disabled="disabled"
      aria-label="Buka kalender"
      title="Buka kalender"
      @click="openPicker"
    >
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <rect x="3" y="4" width="18" height="18" rx="2" />
        <path d="M16 2v4M8 2v4M3 10h18" />
      </svg>
    </button>
    <input
      ref="native"
      class="date-native"
      type="date"
      tabindex="-1"
      aria-hidden="true"
      :min="min || undefined"
      :max="max || undefined"
      :value="value || ''"
      @input="onNative"
      @change="onNative"
    />
  </span>
</template>

<style scoped>
.date-input {
  position: relative;
  display: flex;
  gap: 0.35rem;
}
.date-input > input[type='text'] {
  flex: 1;
  min-width: 0;
}
.date-pick {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0 0.5rem;
  color: var(--muted);
}
.date-native {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  border: 0;
  opacity: 0;
  pointer-events: none;
}
</style>
