<script setup>
import { ref, computed, onMounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError } from '../../lib/toast.js';
import { navigate } from '../../lib/router.js';
import { formatRupiah, formatPercent, formatDate } from '../../lib/format.js';

const AUTHORITIES = { 10: 'Kepala Cabang', 20: 'Kepala Wilayah', 40: 'Direktur Bisnis', 50: 'Direktur Utama' };
const STATUS = {
  SUBMITTED: ['Diajukan', 'warn'],
  IN_REVIEW: ['Dalam Review', 'warn'],
  DECIDED: ['Diputus', 'ok'],
  COVENANT: ['Covenant', 'ok'],
  REJECTED: ['Ditolak', 'danger'],
  REALIZED: ['Realisasi', 'ok']
};

const items = ref([]);
const total = ref(0);
const page = ref(1);
const perPage = ref(25);
const summary = ref([]);
const criteria = ref('');
const office = ref('');
const q = ref('');
const loading = ref(true);
const forbidden = ref(false);

const pages = computed(() => Math.max(1, Math.ceil(total.value / perPage.value)));

function statusBadge(s) {
  return STATUS[s] || [s || '-', ''];
}

async function load(p = page.value) {
  loading.value = true;
  try {
    const data = await api.get(
      '/komite' + qs({ page: p, per_page: perPage.value, kriteria: criteria.value, kantor: office.value, q: q.value })
    );
    items.value = data.items;
    total.value = data.total;
    page.value = data.page;
    perPage.value = data.per_page;
    summary.value = data.ringkasan;
    forbidden.value = false;
  } catch (e) {
    if (e.status === 403) forbidden.value = true;
    else showError(e);
  } finally {
    loading.value = false;
  }
}

function applyFilters() {
  load(1);
}

onMounted(() => load(1));

function open(id) {
  navigate('/loan-committee/' + encodeURIComponent(id));
}
</script>

<template>
  <h1>Loan Committee</h1>

  <div v-if="forbidden" class="panel">
    <p>Akses ditolak. Modul Loan Committee tidak tersedia untuk peran Anda.</p>
  </div>
  <template v-else>
    <div class="grid cols-4" style="margin-bottom: 1rem">
      <div v-for="r in summary" :key="r.kewenangan" class="panel">
        <div class="muted">{{ AUTHORITIES[r.kewenangan] || r.kewenangan }}</div>
        <strong style="font-size: 1.1rem">{{ formatRupiah(r.total_plafon) || '0' }}</strong>
        <div class="muted">{{ r.jumlah }} pengajuan</div>
      </div>
    </div>

    <form class="panel row" style="margin-bottom: 1rem; flex-wrap: wrap" @submit.prevent="applyFilters">
      <div>
        <label for="kriteria">Kriteria</label>
        <select id="kriteria" v-model="criteria">
          <option value="">Semua</option>
          <option value="10">10 — Kepala Cabang</option>
          <option value="20">20 — Kepala Wilayah</option>
          <option value="40">40 — Direktur Bisnis</option>
          <option value="50">50 — Direktur Utama</option>
        </select>
      </div>
      <div>
        <label for="kantor">Kantor</label>
        <input id="kantor" v-model="office" placeholder="Kode kantor" />
      </div>
      <div style="flex: 1">
        <label for="q">Cari</label>
        <input id="q" v-model="q" placeholder="Nama debitur, ID kredit, CIF" />
      </div>
      <div style="align-self: end">
        <button class="primary" type="submit" :disabled="loading">Terapkan</button>
      </div>
    </form>

    <div class="panel" style="overflow-x: auto">
      <p v-if="loading" class="muted">Memuat…</p>
      <p v-else-if="items.length === 0" class="muted">Tidak ada pengajuan.</p>
      <table v-else class="table">
        <thead>
          <tr>
            <th>Aksi</th>
            <th>Status</th>
            <th>ID Kredit</th>
            <th>Debitur</th>
            <th>Kantor</th>
            <th>Tipe</th>
            <th>Ajuan</th>
            <th class="money">Plafon</th>
            <th>JW</th>
            <th class="money">Bunga</th>
            <th>RL / JT</th>
            <th>Kewenangan</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="it in items"
            :key="it.id_kredit"
            tabindex="0"
            style="cursor: pointer"
            @click="open(it.id_kredit)"
            @keydown.enter="open(it.id_kredit)"
          >
            <td>
              <button
                :class="{ primary: it.aksi === 'PROSES_LC' }"
                @click.stop="open(it.id_kredit)"
              >
                {{ it.aksi === 'PROSES_LC' ? 'Proses LC' : 'Arsip' }}
              </button>
            </td>
            <td>
              <span class="badge" :class="statusBadge(it.status)[1]">{{ statusBadge(it.status)[0] }}</span>
              <div class="chips">
                <span class="badge">Bisnis {{ it.status_catatan.bisnis }}</span>
                <span class="badge">Analis {{ it.status_catatan.analis }}</span>
                <span class="badge">Risiko {{ it.status_catatan.risiko }}</span>
                <span class="badge">Legal {{ it.status_catatan.legal }}</span>
                <span class="badge">Pemutus {{ it.status_catatan.pemutus }}</span>
              </div>
            </td>
            <td>
              {{ it.id_kredit }}
              <div class="muted">{{ it.id_debitur }}</div>
            </td>
            <td>
              {{ it.debitur }}
              <div v-if="it.alamat" class="muted">{{ it.alamat }}</div>
            </td>
            <td>{{ it.kode_kantor }}</td>
            <td>{{ it.tipe }}</td>
            <td>{{ formatDate(it.tanggal_ajuan) }}</td>
            <td class="money">{{ formatRupiah(it.plafon) }}</td>
            <td>{{ it.jangka_waktu }} bln</td>
            <td class="money">{{ formatPercent(it.suku_bunga) }}</td>
            <td>
              {{ formatDate(it.tanggal_rl) || '-' }}
              <div class="muted">{{ formatDate(it.tanggal_jt) || '-' }}</div>
            </td>
            <td>{{ AUTHORITIES[it.kewenangan] || it.kewenangan }}</td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="row" style="margin-top: 0.75rem">
      <span class="muted">Halaman {{ page }} dari {{ pages }} — {{ total }} pengajuan</span>
      <div class="spacer"></div>
      <button :disabled="loading || page <= 1" @click="load(page - 1)">Sebelumnya</button>
      <button :disabled="loading || page >= pages" @click="load(page + 1)">Berikutnya</button>
    </div>
  </template>
</template>

<style scoped>
.chips { display: flex; flex-wrap: wrap; gap: 0.2rem; margin-top: 0.25rem; }
</style>
