<script setup>
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { navigate } from '../../lib/router.js';
import { can } from '../../lib/session.js';
import { showError } from '../../lib/toast.js';
import { formatRupiah, formatDate } from '../../lib/format.js';

const PER_PAGE = 25;
const STATUSES = [
  ['DRAFT', 'Draf'],
  ['DIAJUKAN', 'Diajukan'],
  ['PERSETUJUAN_KOMITE', 'Persetujuan Komite'],
  ['REALISASI', 'Realisasi'],
  ['DITOLAK', 'Ditolak'],
  ['BATAL', 'Batal']
];

function statusLabel(s) {
  const hit = STATUSES.find(([k]) => k === s);
  return hit ? hit[1] : s;
}
function statusClass(s) {
  if (s === 'REALISASI') return 'ok';
  if (s === 'DITOLAK' || s === 'BATAL') return 'danger';
  if (s === 'DIAJUKAN') return 'warn';
  return '';
}

const items = ref([]);
const total = ref(0);
const page = ref(1);
const loading = ref(false);
const filters = reactive({ q: '', status: '', kewenangan: '', kantor: '' });
const authorityOptions = ref([]);
const officeOptions = ref([]);
let qTimer = null;

async function load() {
  loading.value = true;
  try {
    const r = await api.get(
      '/permohonan' +
        qs({
          page: page.value,
          per_page: PER_PAGE,
          q: filters.q.trim(),
          status: filters.status,
          kewenangan: filters.kewenangan,
          kantor: filters.kantor
        })
    );
    items.value = r.items || [];
    total.value = r.total || 0;
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

onMounted(() => {
  load();
  api
    .get('/ref/kantor')
    .then((k) => (officeOptions.value = k.items || []))
    .catch(() => {});
  api
    .get('/ref/opsi/kewenangan')
    .then((o) => (authorityOptions.value = o.items || []))
    .catch(() => {});
});

onUnmounted(() => clearTimeout(qTimer));

function applyFilter() {
  page.value = 1;
  load();
}

function onQ(e) {
  filters.q = e.target.value;
  clearTimeout(qTimer);
  qTimer = setTimeout(applyFilter, 300);
}

const totalPages = computed(() => Math.max(1, Math.ceil(total.value / PER_PAGE)));
</script>

<template>
  <div class="row" style="margin-bottom: 0.8rem">
    <h1>PERMOHONAN KREDIT</h1>
    <div class="spacer"></div>
    <button v-if="can(['AO', 'KEPALA_CABANG'])" class="primary" @click="navigate('/permohonan/baru')">
      + Permohonan Baru
    </button>
  </div>

  <div class="panel" style="margin-bottom: 0.8rem">
    <div class="grid cols-4">
      <div class="field">
        <label for="f-q">No. Kredit</label>
        <input id="f-q" :value="filters.q" @input="onQ" placeholder="Cari No. Kredit" autocomplete="off" />
      </div>
      <div class="field">
        <label for="f-status">Status</label>
        <select id="f-status" v-model="filters.status" @change="applyFilter">
          <option value="">Semua</option>
          <option v-for="[code, label] in STATUSES" :key="code" :value="code">{{ label }}</option>
        </select>
      </div>
      <div class="field">
        <label for="f-kew">Kewenangan</label>
        <select id="f-kew" v-model="filters.kewenangan" @change="applyFilter">
          <option value="">Semua</option>
          <option v-for="o in authorityOptions" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="f-kantor">Kantor</label>
        <select id="f-kantor" v-model="filters.kantor" @change="applyFilter">
          <option value="">Semua</option>
          <option v-for="k in officeOptions" :key="k.kode" :value="k.kode">{{ k.kode }} - {{ k.nama }}</option>
        </select>
      </div>
    </div>
  </div>

  <div class="panel">
    <table class="table">
      <thead>
        <tr>
          <th>No. Kredit</th>
          <th>Debitur</th>
          <th>Tgl Ajuan</th>
          <th class="money">Plafon</th>
          <th>JW</th>
          <th>Status</th>
          <th>Aksi</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="row in items" :key="row.id_kredit">
          <td>{{ row.id_kredit }}</td>
          <td><a data-link :href="'/debitur/' + row.cif">{{ row.cif }}</a></td>
          <td>{{ formatDate(row.tanggal_ajuan) }}</td>
          <td class="money">{{ formatRupiah(row.plafon) }}</td>
          <td>{{ row.jangka_waktu }}</td>
          <td><span class="badge" :class="statusClass(row.status)">{{ statusLabel(row.status) }}</span></td>
          <td><a data-link :href="'/permohonan/' + row.id_kredit">Buka</a></td>
        </tr>
        <tr v-if="items.length === 0">
          <td colspan="7" class="muted">{{ loading ? 'Memuat…' : 'Tidak ada data.' }}</td>
        </tr>
      </tbody>
    </table>

    <div class="row" style="margin-top: 0.6rem">
      <span class="muted">Halaman {{ page }} dari {{ totalPages }} ({{ total }} data)</span>
      <div class="spacer"></div>
      <button :disabled="page <= 1 || loading" @click="page -= 1; load()">Sebelumnya</button>
      <button :disabled="page >= totalPages || loading" @click="page += 1; load()">Berikutnya</button>
    </div>
  </div>
</template>
