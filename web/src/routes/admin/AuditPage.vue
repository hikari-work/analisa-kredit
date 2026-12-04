<script setup>
import { ref, reactive, computed, onMounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError } from '../../lib/toast.js';
import { formatDateTime } from '../../lib/format.js';
import DateInput from '../../components/DateInput.vue';

const EMPTY = { entitas: '', entitas_id: '', aktor: '', dari: '', sampai: '' };

const filters = reactive({ ...EMPTY });
const items = ref([]);
const loading = ref(true);
const forbidden = ref(false);
const open = reactive({});
let seq = 0;

const openCount = computed(() => Object.values(open).filter(Boolean).length);

async function load() {
  const my = ++seq;
  loading.value = true;
  forbidden.value = false;
  for (const k of Object.keys(open)) delete open[k];
  try {
    const r = await api.get('/audit' + qs(filters));
    if (my !== seq) return;
    items.value = r.items || [];
  } catch (e) {
    if (my !== seq) return;
    items.value = [];
    if (e.status === 403) forbidden.value = true;
    else showError(e);
  } finally {
    if (my === seq) loading.value = false;
  }
}

function apply(e) {
  e.preventDefault();
  load();
}

function reset() {
  Object.assign(filters, EMPTY);
  load();
}

function toggle(id) {
  open[id] = !open[id];
}

onMounted(() => load());
</script>

<template>
  <h1>Audit Log</h1>

  <div v-if="forbidden" class="panel">
    <p>Akses ditolak. Hanya ADMIN dan AUDITOR yang dapat melihat audit log.</p>
  </div>
  <template v-else>
    <form class="panel" style="margin-bottom: 1rem" @submit="apply">
      <div class="grid cols-3">
        <div class="field">
          <label for="f-entitas">Entitas</label>
          <input id="f-entitas" v-model="filters.entitas" placeholder="mis. debitur" />
        </div>
        <div class="field">
          <label for="f-entitas-id">Entitas ID</label>
          <input id="f-entitas-id" v-model="filters.entitas_id" placeholder="mis. CIF / UUID" />
        </div>
        <div class="field">
          <label for="f-aktor">Aktor</label>
          <input id="f-aktor" v-model="filters.aktor" placeholder="Username" />
        </div>
        <div class="field">
          <label for="f-dari">Dari tanggal</label>
          <DateInput id="f-dari" v-model="filters.dari" />
        </div>
        <div class="field">
          <label for="f-sampai">Sampai tanggal</label>
          <DateInput id="f-sampai" v-model="filters.sampai" />
        </div>
        <div class="field" style="align-self: end">
          <div class="row">
            <button class="primary" type="submit" :disabled="loading">Terapkan</button>
            <button type="button" :disabled="loading" @click="reset">Reset</button>
          </div>
        </div>
      </div>
      <p class="muted" style="margin: 0">
        Maksimal 200 baris terbaru. Filter entitas, entitas ID, dan aktor cocok persis.
      </p>
    </form>

    <div class="panel" style="overflow-x: auto">
      <p v-if="loading" class="muted">Memuat…</p>
      <p v-else-if="items.length === 0" class="muted">Belum ada data.</p>
      <template v-else>
        <div class="row" style="margin-bottom: 0.6rem">
          <span class="muted">{{ items.length }} baris</span>
          <div class="spacer"></div>
          <span v-if="openCount" class="muted">{{ openCount }} detail terbuka</span>
        </div>
        <table class="table">
          <thead>
            <tr>
              <th>ID</th>
              <th>Waktu</th>
              <th>Aktor</th>
              <th>Aksi</th>
              <th>Entitas</th>
              <th>Entitas ID</th>
              <th>Perubahan</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="it in items" :key="it.id">
              <tr>
                <td>{{ it.id }}</td>
                <td>{{ formatDateTime(it.created_at) }}</td>
                <td>{{ it.aktor }}</td>
                <td><span class="badge">{{ it.aksi }}</span></td>
                <td>{{ it.entitas }}</td>
                <td>{{ it.entitas_id ?? '-' }}</td>
                <td>
                  <button
                    type="button"
                    :aria-expanded="!!open[it.id]"
                    :disabled="!it.perubahan"
                    @click="toggle(it.id)"
                  >
                    {{ open[it.id] ? 'Tutup' : 'Lihat' }}
                  </button>
                </td>
              </tr>
              <tr v-if="open[it.id]">
                <td colspan="7">
                  <pre class="perubahan">{{
                    it.perubahan ? JSON.stringify(it.perubahan, null, 2) : 'Tidak ada detail perubahan.'
                  }}</pre>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
      </template>
    </div>
  </template>
</template>

<style scoped>
.perubahan {
  margin: 0;
  padding: 0.6rem;
  background: #f0f3f7;
  border-radius: var(--radius);
  font-size: 0.8rem;
  white-space: pre-wrap;
  word-break: break-word;
  max-height: 360px;
  overflow: auto;
}
</style>
