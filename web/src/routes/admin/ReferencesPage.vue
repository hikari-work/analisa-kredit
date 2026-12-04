<script setup>
import { ref, computed, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { isAdmin } from '../../lib/session.js';
import Region from '../../components/Region.vue';

const props = defineProps({ source: { type: String, default: '' } });

const BOOT = {
  agunan: 'jenis_agunan',
  laporan: 'laporan',
  kantor: 'kantor',
  ljk: 'ljk',
  sektor: 'sektor_ekonomi'
};

const TITLES = {
  wilayah: 'Referensi Wilayah',
  agunan: 'Referensi Jenis Agunan',
  laporan: 'Referensi Laporan',
  kantor: 'Referensi Kantor',
  ljk: 'Referensi LJK',
  sektor: 'Referensi Sektor Ekonomi'
};

const REPORT_KINDS = { 1: 'Analisa', 2: 'Legalitas', 9: 'Ujicoba' };

const isOption = computed(() => props.source.startsWith('opsi:'));
const domain = computed(() => (isOption.value ? props.source.slice(5) : ''));
const kind = computed(() => (isOption.value ? 'opsi' : props.source));
const title = computed(() => (isOption.value ? `Referensi Opsi — ${domain.value}` : TITLES[kind.value] || 'Referensi'));
const extra = computed(() => (kind.value === 'agunan' ? 'Kelompok' : kind.value === 'laporan' ? 'Jenis' : null));

const rows = ref([]);
const loading = ref(true);
const error = ref('');
const q = ref('');
let seq = 0;

const provinceCode = ref(null);
const regencyCode = ref(null);
const districtCode = ref(null);
const villageCode = ref(null);
const villageRows = ref([]);
const villageBusy = ref(false);

const regionQuery = ref('');
const regionHits = ref([]);
const regionBusy = ref(false);

const visible = computed(() => {
  const term = q.value.trim().toLowerCase();
  if (!term) return rows.value;
  return rows.value.filter(
    (r) =>
      String(r.kode ?? '').toLowerCase().includes(term) ||
      String(r.nama ?? '').toLowerCase().includes(term)
  );
});

async function load(source, my) {
  rows.value = [];
  error.value = '';
  loading.value = source !== 'wilayah';
  try {
    let r;
    if (source.startsWith('opsi:')) {
      r = await api.get('/ref/opsi/' + encodeURIComponent(source.slice(5)));
    } else if (BOOT[source]) {
      r = await api.get('/ref/bootstrap');
    } else {
      error.value = 'Sumber referensi tidak dikenal.';
      return;
    }
    if (my !== seq) return;
    rows.value = source.startsWith('opsi:') ? r.items || [] : r[BOOT[source]] || [];
  } catch (e) {
    if (my !== seq) return;
    error.value = e.message || 'Gagal memuat referensi.';
    showError(e);
  } finally {
    if (my === seq) loading.value = false;
  }
}

watch(
  () => props.source,
  (source) => {
    const my = ++seq;
    q.value = '';
    load(source, my);
  },
  { immediate: true }
);

watch(districtCode, (district, _old, onCleanup) => {
  if (kind.value !== 'wilayah') return;
  if (!district) {
    villageRows.value = [];
    return;
  }
  let alive = true;
  onCleanup(() => {
    alive = false;
  });
  villageBusy.value = true;
  api
    .get('/ref/wilayah/desa' + qs({ kecamatan: district, limit: 50 }))
    .then((r) => {
      if (alive) villageRows.value = r.items || [];
    })
    .catch((e) => {
      if (alive) showError(e);
    })
    .finally(() => {
      if (alive) villageBusy.value = false;
    });
  return () => {
    alive = false;
  };
});

async function searchRegion(e) {
  e.preventDefault();
  const term = regionQuery.value.trim();
  if (term.length < 3) {
    showToast('Minimal 3 karakter untuk mencari wilayah.', 'error');
    return;
  }
  regionBusy.value = true;
  try {
    const r = await api.get('/ref/wilayah/search' + qs({ q: term }));
    regionHits.value = r.items || [];
  } catch (err) {
    showError(err);
    regionHits.value = [];
  } finally {
    regionBusy.value = false;
  }
}
</script>

<template>
  <h1>{{ title }}</h1>
  <p v-if="isAdmin()" class="muted">
    Data referensi dikelola lewat migrasi/seed. Backend belum menyediakan endpoint tulis
    referensi, jadi layar ini hanya untuk membaca.
  </p>
  <p v-else class="muted">Mode baca-saja untuk peran AUDITOR.</p>

  <template v-if="kind === 'wilayah'">
    <div class="panel">
      <Region
        v-model:province-code="provinceCode"
        v-model:regency-code="regencyCode"
        v-model:district-code="districtCode"
        v-model:village-code="villageCode"
        idPrefix="ref-wil"
      />
    </div>

    <div class="panel" style="margin-top: 1rem; overflow-x: auto">
      <div class="row" style="margin-bottom: 0.5rem">
        <h2>Desa / Kelurahan</h2>
        <div class="spacer"></div>
        <span v-if="districtCode" class="muted">Kode induk {{ districtCode }}</span>
      </div>
      <p v-if="!districtCode" class="muted">Pilih kecamatan untuk menampilkan daftar desa.</p>
      <p v-else-if="villageBusy" class="muted">Memuat…</p>
      <p v-else-if="villageRows.length === 0" class="muted">Belum ada data.</p>
      <table v-else class="table">
        <thead>
          <tr><th>Kode</th><th>Nama</th><th>Kecamatan (kode induk)</th></tr>
        </thead>
        <tbody>
          <tr v-for="d in villageRows" :key="d.kode"><td>{{ d.kode }}</td><td>{{ d.nama }}</td><td>{{ districtCode }}</td></tr>
        </tbody>
      </table>
    </div>

    <div class="panel" style="margin-top: 1rem; overflow-x: auto">
      <form class="row" style="margin-bottom: 0.5rem" @submit="searchRegion">
        <div style="flex: 1; max-width: 360px">
          <label for="cari-wilayah">Cari wilayah</label>
          <input id="cari-wilayah" v-model="regionQuery" placeholder="Nama desa/kecamatan (min. 3 huruf)" />
        </div>
        <div style="align-self: end">
          <button class="primary" type="submit" :disabled="regionBusy">{{ regionBusy ? 'Mencari…' : 'Cari' }}</button>
        </div>
      </form>
      <table v-if="regionHits.length" class="table">
        <thead><tr><th>Kode</th><th>Nama</th><th>Jenis</th></tr></thead>
        <tbody>
          <tr v-for="h in regionHits" :key="`${h.jenis}-${h.kode}`"><td>{{ h.kode }}</td><td>{{ h.nama }}</td><td>{{ h.jenis }}</td></tr>
        </tbody>
      </table>
    </div>
  </template>

  <div v-else class="panel" style="overflow-x: auto">
    <p v-if="error" class="muted">{{ error }}</p>
    <p v-else-if="loading" class="muted">Memuat…</p>
    <template v-else>
      <div class="row" style="margin-bottom: 0.6rem">
        <input aria-label="Cari referensi" placeholder="Cari kode atau nama…" v-model="q" style="max-width: 320px" />
        <span class="muted">{{ visible.length }} baris</span>
      </div>
      <p v-if="visible.length === 0" class="muted">Belum ada data.</p>
      <table v-else class="table">
        <thead>
          <tr>
            <th>Kode</th>
            <th>Nama</th>
            <th v-if="extra">{{ extra }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in visible" :key="r.kode">
            <td>{{ r.kode }}</td>
            <td>{{ r.nama }}</td>
            <td v-if="extra">
              <template v-if="extra === 'Jenis'">{{ REPORT_KINDS[r.jenis] ?? r.jenis }}</template>
              <template v-else>{{ r.kelompok }}</template>
            </td>
          </tr>
        </tbody>
      </table>
    </template>
  </div>
</template>
