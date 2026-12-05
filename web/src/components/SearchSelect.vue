<script setup>
import { ref, computed, onUnmounted } from 'vue';
import { showError } from '../lib/toast.js';

const props = defineProps({
  id: { type: String, default: 'search' },
  label: { type: String, default: '' },
  placeholder: { type: String, default: '' },
  minChars: { type: Number, default: 2 },
  search: { type: Function, required: true },
  onSelect: { type: Function, default: undefined },
  onInput: { type: Function, default: undefined }
});

const q = ref('');
const items = ref([]);
const open = ref(false);
const loading = ref(false);
const active = ref(-1);
let seq = 0;
let timer = null;

const listId = computed(() => `${props.id}-list`);

onUnmounted(() => clearTimeout(timer));

function onInput(e) {
  q.value = e.target.value;
  props.onInput?.(q.value);
  clearTimeout(timer);
  seq += 1;
  items.value = [];
  active.value = -1;
  open.value = true;
  const term = q.value.trim();
  if (term.length < props.minChars) {
    loading.value = false;
    return;
  }
  loading.value = true;
  timer = setTimeout(() => run(term), 250);
}

async function run(term) {
  const my = ++seq;
  try {
    const rows = await props.search(term);
    if (my !== seq) return;
    items.value = rows || [];
  } catch (err) {
    if (my === seq) {
      showError(err);
      items.value = [];
    }
  } finally {
    if (my === seq) loading.value = false;
  }
}

function pick(item) {
  q.value = item.text || '';
  items.value = [];
  active.value = -1;
  open.value = false;
  props.onSelect?.(item);
}

function onKey(e) {
  if (e.key === 'Escape') {
    open.value = false;
    return;
  }
  if (!open.value || items.value.length === 0) return;
  if (e.key === 'ArrowDown') {
    e.preventDefault();
    active.value = (active.value + 1) % items.value.length;
  } else if (e.key === 'ArrowUp') {
    e.preventDefault();
    active.value = (active.value - 1 + items.value.length) % items.value.length;
  } else if (e.key === 'Enter') {
    e.preventDefault();
    if (active.value >= 0) pick(items.value[active.value]);
  }
}

function onFocusOut(e) {
  if (!e.currentTarget.contains(e.relatedTarget)) open.value = false;
}
</script>

<template>
  <div class="ss" @focusout="onFocusOut">
    <label v-if="label" :for="id">{{ label }}</label>
    <input
      :id="id"
      type="search"
      role="combobox"
      autocomplete="off"
      aria-autocomplete="list"
      :aria-expanded="open"
      :aria-controls="listId"
      :aria-activedescendant="active >= 0 ? `${id}-opt-${active}` : undefined"
      :placeholder="placeholder"
      :value="q"
      @input="onInput"
      @keydown="onKey"
    />
    <ul v-if="open" class="menu" :id="listId" role="listbox" :aria-label="label || placeholder || 'Hasil pencarian'">
      <li v-if="loading" class="hint">Mencari…</li>
      <li v-else-if="q.trim().length < minChars" class="hint">Ketik minimal {{ minChars }} karakter.</li>
      <li v-else-if="items.length === 0" class="hint">Tidak ada hasil</li>
      <template v-else>
        <li
          v-for="(item, i) in items"
          :id="`${id}-opt-${i}`"
          :key="item.id"
          role="option"
          :aria-selected="i === active"
          :class="{ active: i === active }"
          @mousedown="(e) => { e.preventDefault(); pick(item); }"
        >
          <strong>{{ item.text }}</strong>
          <small v-if="item.detail" class="muted">{{ item.detail }}</small>
        </li>
      </template>
    </ul>
  </div>
</template>

<style scoped>
.ss { position: relative; }
.menu {
  position: absolute;
  z-index: 20;
  left: 0;
  right: 0;
  margin: 0.2rem 0 0;
  padding: 0.2rem 0;
  list-style: none;
  background: #fff;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.12);
  max-height: 320px;
  overflow-y: auto;
}
.menu li { padding: 0.35rem 0.6rem; cursor: pointer; }
.menu li.active, .menu li:hover { background: #eef4fb; }
.menu small { display: block; }
.hint { color: var(--muted); cursor: default; }
</style>
