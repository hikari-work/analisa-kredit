<script setup>
import { ref, reactive, computed, watch, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { session } from '../../lib/session.js';
import MoneyInput from '../../components/MoneyInput.vue';
import DateInput from '../../components/DateInput.vue';

const props = defineProps({ creditId: { type: String, default: '' } });

const CLASSIFICATIONS = [
  ['kategori_debitur', 'Kategori Debitur'],
  ['jenis_kredit', 'Jenis Kredit'],
  ['sifat_kredit', 'Sifat Kredit'],
  ['jenis_penggunaan', 'Jenis Penggunaan'],
  ['orientasi_penggunaan', 'Orientasi Penggunaan'],
  ['jenis_suku_bunga', 'Jenis Suku Bunga'],
  ['jenis_laporan_agunan', 'Jenis Laporan Agunan'],
  ['skim_akad_kredit', 'Skim/Akad Kredit'],
  ['kredit_program', 'Kredit Program'],
  ['golongan_penjamin', 'Golongan Penjamin'],
  ['bmpk', 'Status BMPK'],
  ['golongan_nasabah', 'Golongan Debitur/Nasabah']
];

const canSave = computed(() => session.user?.role === 'ANALIS');

const refs = ref({});
const form = reactive(emptyForm());
const exists = ref(false);
const loading = ref(true);
const busy = ref(false);
const errs = ref({});

const sectorOptions = ref([]);
const sectorQuery = ref('');
const sectorName = ref('');
const projectLocationOptions = ref([]);
const projectLocationQuery = ref('');
const projectLocationName = ref('');
let sectorTimer = null;
let projectLocationTimer = null;

const sectorList = computed(() => {
  const k = form.sektor_ekonomi;
  if (!k || sectorOptions.value.some((o) => o.kode === k)) return sectorOptions.value;
  return [{ kode: k, nama: sectorName.value || k }, ...sectorOptions.value];
});
const projectLocationList = computed(() => {
  const k = form.lokasi_proyek;
  if (!k || projectLocationOptions.value.some((o) => o.kode === k)) return projectLocationOptions.value;
  return [{ kode: k, nama: projectLocationName.value || k }, ...projectLocationOptions.value];
});

watch(
  () => props.creditId,
  (id) => {
    if (id) load();
  },
  { immediate: true }
);

onUnmounted(() => {
  clearTimeout(sectorTimer);
  clearTimeout(projectLocationTimer);
});

function emptyForm() {
  return {
    kategori_debitur: '',
    jenis_kredit: '',
    sifat_kredit: '',
    jenis_penggunaan: '',
    orientasi_penggunaan: '',
    sektor_ekonomi: '',
    lokasi_proyek: '',
    nilai_proyek: null,
    jenis_suku_bunga: '',
    jenis_laporan_agunan: '',
    skim_akad_kredit: '',
    kredit_program: '',
    golongan_penjamin: '',
    bmpk: '',
    golongan_nasabah: '',
    cara_restruk: '',
    frekuensi_restruk: '',
    awal_restruk: '',
    akhir_restruk: ''
  };
}

function fill(s) {
  Object.assign(form, {
    kategori_debitur: s.kategori_debitur ?? '',
    jenis_kredit: s.jenis_kredit ?? '',
    sifat_kredit: s.sifat_kredit ?? '',
    jenis_penggunaan: s.jenis_penggunaan ?? '',
    orientasi_penggunaan: s.orientasi_penggunaan ?? '',
    sektor_ekonomi: s.sektor_ekonomi ?? '',
    lokasi_proyek: s.lokasi_proyek ?? '',
    nilai_proyek: s.nilai_proyek ?? null,
    jenis_suku_bunga: s.jenis_suku_bunga ?? '',
    jenis_laporan_agunan: s.jenis_laporan_agunan ?? '',
    skim_akad_kredit: s.skim_akad_kredit ?? '',
    kredit_program: s.kredit_program ?? '',
    golongan_penjamin: s.golongan_penjamin ?? '',
    bmpk: s.bmpk ?? '',
    golongan_nasabah: s.golongan_nasabah ?? '',
    cara_restruk: s.cara_restruk ?? '',
    frekuensi_restruk: s.frekuensi_restruk == null ? '' : String(s.frekuensi_restruk),
    awal_restruk: s.awal_restruk ?? '',
    akhir_restruk: s.akhir_restruk ?? ''
  });
}

async function load() {
  loading.value = true;
  errs.value = {};
  try {
    const [s, r] = await Promise.all([
      api.get(`/permohonan/${encodeURIComponent(props.creditId)}/sandi-kredit`),
      api.get('/ref/sandi-kredit')
    ]);
    refs.value = r;
    exists.value = s.exists;
    fill(s);
    await searchSectors(s.sektor_ekonomi ?? '');
    sectorQuery.value = '';
    await searchProjectLocations(s.lokasi_proyek ?? '');
    projectLocationQuery.value = '';
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

function searchSectors(v) {
  sectorQuery.value = v;
  clearTimeout(sectorTimer);
  return new Promise((resolve) => {
    sectorTimer = setTimeout(async () => {
      try {
        const r = await api.get('/ref/sektor-ekonomi' + qs({ q: v }));
        sectorOptions.value = r.items || [];
        const o = sectorOptions.value.find((x) => x.kode === form.sektor_ekonomi);
        if (o) sectorName.value = o.nama;
      } catch {
        sectorOptions.value = [];
      } finally {
        resolve();
      }
    }, 200);
  });
}

function searchProjectLocations(v) {
  projectLocationQuery.value = v;
  clearTimeout(projectLocationTimer);
  return new Promise((resolve) => {
    projectLocationTimer = setTimeout(async () => {
      try {
        projectLocationOptions.value = (await api.get('/ref/lokasi-proyek' + qs({ q: v }))) || [];
        const o = projectLocationOptions.value.find((x) => x.kode === form.lokasi_proyek);
        if (o) projectLocationName.value = o.nama;
      } catch {
        projectLocationOptions.value = [];
      } finally {
        resolve();
      }
    }, 200);
  });
}

function selectSector(e) {
  form.sektor_ekonomi = e.target.value;
  const o = sectorList.value.find((x) => x.kode === form.sektor_ekonomi);
  sectorName.value = o ? o.nama : '';
}

function selectProjectLocation(e) {
  form.lokasi_proyek = e.target.value;
  const o = projectLocationList.value.find((x) => x.kode === form.lokasi_proyek);
  projectLocationName.value = o ? o.nama : '';
}

function selectRestructuring(e) {
  form.cara_restruk = e.target.value;
  if (!form.cara_restruk) {
    form.frekuensi_restruk = '';
    form.awal_restruk = '';
    form.akhir_restruk = '';
  }
}

function body() {
  return {
    ...form,
    nilai_proyek: form.nilai_proyek ?? null,
    frekuensi_restruk: form.frekuensi_restruk === '' ? null : Number(form.frekuensi_restruk),
    awal_restruk: form.awal_restruk || null,
    akhir_restruk: form.akhir_restruk || null,
    cara_restruk: form.cara_restruk || null
  };
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  busy.value = true;
  try {
    const r = await api.put(`/permohonan/${encodeURIComponent(props.creditId)}/sandi-kredit`, body());
    exists.value = r.exists;
    fill(r);
    showToast('Sandi kredit disimpan');
  } catch (er) {
    if (er.fields) errs.value = er.fields;
    showError(er);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div v-if="loading" class="panel"><p class="muted">Memuat…</p></div>
  <div v-else class="panel">
    <div class="row">
      <h2>Sandi Kredit</h2>
      <span class="spacer"></span>
      <span v-if="!exists" class="badge warn">Belum ada data — simpan untuk membuat</span>
    </div>

    <form @submit="save">
      <h3>Klasifikasi</h3>
      <div class="grid cols-3">
        <div v-for="[k, label] in CLASSIFICATIONS" :key="k" class="field">
          <label :for="`sdk-${k}`">{{ label }}</label>
          <select :id="`sdk-${k}`" :disabled="!canSave" v-model="form[k]">
            <option value="">-- Pilih --</option>
            <option v-for="o in refs[k] || []" :key="o.kode" :value="o.kode">{{ o.kode }} — {{ o.nama }}</option>
          </select>
          <div v-if="errs[k]" class="field-error">{{ errs[k] }}</div>
        </div>

        <div class="field">
          <label for="sdk-sektor-q">Cari Sektor Ekonomi</label>
          <input
            id="sdk-sektor-q"
            placeholder="kode / nama"
            :disabled="!canSave"
            :value="sectorQuery"
            @input="searchSectors($event.target.value)"
          />
        </div>
        <div class="field">
          <label for="sdk-sektor">Sektor Ekonomi</label>
          <select id="sdk-sektor" :disabled="!canSave" :value="form.sektor_ekonomi" @change="selectSector">
            <option value="">-- Pilih --</option>
            <option v-for="o in sectorList" :key="o.kode" :value="o.kode">{{ o.kode }} — {{ o.nama }}</option>
          </select>
          <div v-if="errs.sektor_ekonomi" class="field-error">{{ errs.sektor_ekonomi }}</div>
        </div>
      </div>

      <h3>Lokasi/Proyek</h3>
      <div class="grid cols-3">
        <div class="field">
          <label for="sdk-lokasi-q">Cari Lokasi Proyek</label>
          <input
            id="sdk-lokasi-q"
            placeholder="kode / nama"
            :disabled="!canSave"
            :value="projectLocationQuery"
            @input="searchProjectLocations($event.target.value)"
          />
        </div>
        <div class="field">
          <label for="sdk-lokasi">Lokasi Proyek</label>
          <select id="sdk-lokasi" :disabled="!canSave" :value="form.lokasi_proyek" @change="selectProjectLocation">
            <option value="">-- Pilih --</option>
            <option v-for="o in projectLocationList" :key="o.kode" :value="o.kode">{{ o.kode }} — {{ o.nama }}</option>
          </select>
          <div v-if="errs.lokasi_proyek" class="field-error">{{ errs.lokasi_proyek }}</div>
        </div>
        <div class="field">
          <label for="sdk-nilai">Nilai Proyek</label>
          <MoneyInput id="sdk-nilai" v-model="form.nilai_proyek" :disabled="!canSave" />
          <div v-if="errs.nilai_proyek" class="field-error">{{ errs.nilai_proyek }}</div>
        </div>
      </div>

      <h3>Restrukturisasi</h3>
      <div class="grid cols-4">
        <div class="field">
          <label for="sdk-cara">Cara Restrukturisasi</label>
          <select id="sdk-cara" :disabled="!canSave" :value="form.cara_restruk" @change="selectRestructuring">
            <option value="">-- Tidak ada --</option>
            <option v-for="o in refs.cara_restruk || []" :key="o.kode" :value="o.kode">{{ o.kode }} — {{ o.nama }}</option>
          </select>
          <div v-if="errs.cara_restruk" class="field-error">{{ errs.cara_restruk }}</div>
        </div>

        <template v-if="form.cara_restruk">
          <div class="field">
            <label for="sdk-frek">Frekuensi Restrukturisasi</label>
            <input id="sdk-frek" type="number" min="0" :disabled="!canSave" v-model="form.frekuensi_restruk" />
            <div v-if="errs.frekuensi_restruk" class="field-error">{{ errs.frekuensi_restruk }}</div>
          </div>
          <div class="field">
            <label for="sdk-awal">Tanggal Awal</label>
            <DateInput id="sdk-awal" :disabled="!canSave" v-model="form.awal_restruk" />
            <div v-if="errs.awal_restruk" class="field-error">{{ errs.awal_restruk }}</div>
          </div>
          <div class="field">
            <label for="sdk-akhir">Tanggal Akhir</label>
            <DateInput id="sdk-akhir" :disabled="!canSave" v-model="form.akhir_restruk" />
            <div v-if="errs.akhir_restruk" class="field-error">{{ errs.akhir_restruk }}</div>
          </div>
        </template>
      </div>

      <button v-if="canSave" class="primary" type="submit" :disabled="busy">
        {{ busy ? 'Menyimpan…' : 'Simpan' }}
      </button>
    </form>
  </div>
</template>
