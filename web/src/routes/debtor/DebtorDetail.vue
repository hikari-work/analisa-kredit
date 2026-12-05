<script setup>
import { ref, reactive, computed, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { can } from '../../lib/session.js';
import { route, query } from '../../lib/router.js';
import { showError, showToast } from '../../lib/toast.js';
import Region from '../../components/Region.vue';
import SpouseModal from './SpouseModal.vue';
import PhotoPanel from './PhotoPanel.vue';
import DebtorProfile from './DebtorProfile.vue';
import RelationPanel from '../credit-application/RelationPanel.vue';

const props = defineProps({ cif: { type: String, default: '' } });

const segs = computed(() => route.path.split('/').filter(Boolean));
const isPhoto = computed(() => segs.value[0] === 'debitur' && segs.value[2] === 'foto' && segs.value.length >= 4);
const photoCategory = computed(() => (isPhoto.value ? segs.value[3].toUpperCase() : ''));
const creditId = computed(() => query().id_kredit || '');

const DOMAINS = [
  'jenis_id',
  'jenis_kelamin',
  'status_perkawinan',
  'agama',
  'pendidikan',
  'hubungan_dengan_bank',
  'golongan_debitur',
  'status_tempat_tinggal',
  'pekerjaan',
  'sumber_penghasilan'
];

const options = ref({});
const sectors = ref([]);
const profile = ref(null);
const form = reactive(fromProfile({}));
const spouses = ref([]);
const credits = ref([]);
const loading = ref(true);
const notFound = ref(false);
const edit = ref(false);
const busy = ref(false);
const showSpouseModal = ref(false);
const spouseRow = ref(null);

const canEdit = computed(() => can(['AO']));

function str(v) {
  return v === null || v === undefined ? '' : String(v);
}
function numOr(v) {
  return v === null || v === undefined ? '' : v;
}

function fromProfile(p) {
  return {
    nik: str(p.nik),
    nama_sesuai_id: str(p.nama_sesuai_id),
    nama_lengkap: str(p.nama_lengkap),
    nama_panggilan: str(p.nama_panggilan),
    jenis_id: str(p.jenis_id),
    jenis_kelamin: str(p.jenis_kelamin),
    tempat_lahir: str(p.tempat_lahir),
    tanggal_lahir: str(p.tanggal_lahir),
    status_perkawinan: str(p.status_perkawinan),
    agama: str(p.agama),
    pendidikan: str(p.pendidikan),
    gelar: str(p.gelar),
    hobi: str(p.hobi),
    npwp: str(p.npwp),
    email: str(p.email),
    nomor_hp: str(p.nomor_hp),
    nomor_telepon: str(p.nomor_telepon),
    hubungan_dengan_bank: str(p.hubungan_dengan_bank),
    golongan_debitur: str(p.golongan_debitur),
    jumlah_anak: numOr(p.jumlah_anak),
    jumlah_tanggungan: numOr(p.jumlah_tanggungan),
    alamat: str(p.alamat),
    rt: str(p.rt),
    rw: str(p.rw),
    kode_provinsi: str(p.kode_provinsi),
    kode_kabupaten: str(p.kode_kabupaten),
    kode_kecamatan: str(p.kode_kecamatan),
    kode_desa: str(p.kode_desa),
    kode_pos: str(p.kode_pos),
    alamat_tempat_tinggal: str(p.alamat_tempat_tinggal),
    tahun_tinggal: numOr(p.tahun_tinggal),
    status_tempat_tinggal: str(p.status_tempat_tinggal),
    alamat_sebelumnya: str(p.alamat_sebelumnya),
    latitude: numOr(p.latitude),
    longitude: numOr(p.longitude),
    nama_ibu_kandung: str(p.nama_ibu_kandung),
    kode_sektor_ekonomi: str(p.kode_sektor_ekonomi),
    pekerjaan: str(p.pekerjaan),
    detail_pekerjaan: str(p.detail_pekerjaan),
    lama_bekerja_tahun: numOr(p.lama_bekerja_tahun),
    tempat_bekerja: str(p.tempat_bekerja),
    alamat_tempat_bekerja: str(p.alamat_tempat_bekerja),
    sumber_penghasilan: str(p.sumber_penghasilan),
    cara_pembelian: str(p.cara_pembelian),
    cara_pemasaran: str(p.cara_pemasaran),
    pelanggan: str(p.pelanggan),
    pisah_harta: str(p.pisah_harta) || 'n'
  };
}

async function loadRefs() {
  try {
    const [s, ...lists] = await Promise.all([
      api.get('/ref/sektor-ekonomi' + qs({ limit: 50 })),
      ...DOMAINS.map((d) => api.get('/ref/opsi/' + d))
    ]);
    sectors.value = s.items || [];
    const map = {};
    DOMAINS.forEach((d, i) => (map[d] = lists[i].items || []));
    options.value = map;
  } catch (e) {
    showError(e);
  }
}

async function load() {
  loading.value = true;
  notFound.value = false;
  try {
    const p = await api.get('/debitur/' + props.cif);
    profile.value = p;
    Object.assign(form, fromProfile(p));
    edit.value = false;
    await Promise.all([loadSpouses(), loadCredits()]);
  } catch (e) {
    if (e.status === 404) notFound.value = true;
    else showError(e);
  } finally {
    loading.value = false;
  }
}

async function loadSpouses() {
  try {
    const r = await api.get('/debitur/' + props.cif + '/pasangan');
    spouses.value = r.items || [];
  } catch (e) {
    showError(e);
  }
}

async function loadCredits() {
  try {
    credits.value = await api.get('/debitur/' + props.cif + '/kredit' + qs({ limit: 50 }));
  } catch (e) {
    showError(e);
  }
}

function buildPayload() {
  const f = form;
  const o = {};
  const required = [
    'nik',
    'nama_sesuai_id',
    'jenis_id',
    'jenis_kelamin',
    'tempat_lahir',
    'tanggal_lahir',
    'status_perkawinan',
    'agama',
    'pendidikan',
    'hubungan_dengan_bank',
    'golongan_debitur',
    'rt',
    'rw',
    'kode_provinsi',
    'kode_kabupaten',
    'kode_kecamatan',
    'kode_desa',
    'status_tempat_tinggal',
    'nama_ibu_kandung',
    'kode_sektor_ekonomi',
    'pekerjaan',
    'detail_pekerjaan',
    'tempat_bekerja',
    'alamat_tempat_bekerja',
    'sumber_penghasilan',
    'pisah_harta'
  ];
  for (const k of required) {
    if (f[k] !== '' && f[k] !== null && f[k] !== undefined) o[k] = f[k];
  }
  for (const k of ['nama_lengkap', 'nama_panggilan', 'hobi']) {
    if (f[k] !== '') o[k] = f[k];
  }
  for (const k of [
    'gelar',
    'npwp',
    'email',
    'alamat',
    'nomor_hp',
    'nomor_telepon',
    'kode_pos',
    'alamat_tempat_tinggal',
    'alamat_sebelumnya',
    'cara_pembelian',
    'cara_pemasaran',
    'pelanggan'
  ]) {
    o[k] = f[k] === '' ? null : f[k];
  }
  o.jumlah_anak = f.jumlah_anak === '' ? null : Number(f.jumlah_anak);
  o.jumlah_tanggungan = f.jumlah_tanggungan === '' ? null : Number(f.jumlah_tanggungan);
  o.latitude = f.latitude === '' ? null : Number(f.latitude);
  o.longitude = f.longitude === '' ? null : Number(f.longitude);
  if (f.tahun_tinggal !== '') o.tahun_tinggal = Number(f.tahun_tinggal);
  if (f.lama_bekerja_tahun !== '') o.lama_bekerja_tahun = Number(f.lama_bekerja_tahun);
  return o;
}

async function save() {
  busy.value = true;
  try {
    await api.put('/debitur/' + props.cif, buildPayload());
    showToast('Profil disimpan.');
    await load();
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function deleteSpouse(row) {
  if (!confirm('Hapus relasi pasangan ini?')) return;
  try {
    await api.del('/debitur/' + props.cif + '/pasangan/' + row.pasangan_cif);
    showToast('Pasangan dihapus.');
    await loadSpouses();
  } catch (e) {
    showError(e);
  }
}

function openSpouse(row) {
  spouseRow.value = row;
  showSpouseModal.value = true;
}

async function spouseSaved() {
  showSpouseModal.value = false;
  spouseRow.value = null;
  await loadSpouses();
}

watch(
  () => isPhoto.value,
  (v) => {
    if (!v) void loadRefs();
  },
  { immediate: true }
);

watch(
  () => props.cif,
  (cif) => {
    if (cif && !isPhoto.value) load();
  },
  { immediate: true }
);
</script>

<template>
  <PhotoPanel v-if="isPhoto" :cif="cif" :category="photoCategory" :credit-id="creditId" />
  <div v-else-if="loading" class="panel"><p class="muted">Memuat…</p></div>
  <div v-else-if="notFound" class="panel">
    <h2>Debitur tidak ditemukan</h2>
    <p class="muted">CIF {{ cif }} tidak terdaftar.</p>
    <a data-link href="/debitur">Kembali ke pencarian</a>
  </div>
  <template v-else-if="profile">
    <div class="row">
      <h1>PROFIL DEBITUR</h1>
      <div class="spacer"></div>
      <template v-if="canEdit">
        <template v-if="edit">
          <button :disabled="busy" @click="edit = false">Batal</button>
          <button class="primary" :disabled="busy" @click="save">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
        </template>
        <button v-else @click="edit = true">Ubah</button>
      </template>
    </div>
    <p class="muted">{{ profile.nama_sesuai_id }} — CIF {{ profile.cif }}</p>

    <div class="row" style="margin: 0.5rem 0 1rem">
      <a data-link class="badge" :href="'/debitur/' + cif + '/foto/rumah'">Foto Rumah</a>
      <a data-link class="badge" :href="'/debitur/' + cif + '/foto/usaha'">Foto Usaha</a>
    </div>

    <DebtorProfile :form="form" :profile="profile" :options="options" :sectors="sectors" :edit="edit" :busy="busy" />

    <section v-if="String(form.status_perkawinan) === '2'" class="panel" style="margin-bottom: 1rem">
      <div class="row">
        <h2>Pasangan</h2>
        <div class="spacer"></div>
        <button v-if="canEdit" @click="openSpouse(null)">+ TAMBAH PASANGAN</button>
      </div>
      <p v-if="spouses.length === 0" class="muted">Belum ada data pasangan.</p>
      <table v-else class="table">
        <thead>
          <tr>
            <th>#</th>
            <th v-if="canEdit">Aksi</th>
            <th>Nama</th>
            <th>Pekerjaan</th>
            <th>Status Pasangan</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(p, i) in spouses" :key="p.pasangan_cif">
            <td>{{ i + 1 }}</td>
            <td v-if="canEdit" class="row">
              <button @click="openSpouse(p)">Edit</button>
              <button class="danger" @click="deleteSpouse(p)">Hapus</button>
            </td>
            <td>{{ p.nama_sesuai_id }}</td>
            <td>{{ p.pekerjaan_nama || p.pekerjaan || '-' }}</td>
            <td>{{ p.status_pasangan_nama || p.status_pasangan }}</td>
          </tr>
        </tbody>
      </table>
    </section>

    <RelationPanel :cif="cif" />

    <section class="panel" style="margin-bottom: 1rem">
      <h2>Kredit</h2>
      <p v-if="credits.length === 0" class="muted">Belum ada kredit.</p>
      <table v-else class="table">
        <thead>
          <tr><th>ID Kredit</th><th>Keterangan</th></tr>
        </thead>
        <tbody>
          <tr v-for="k in credits" :key="k.id_kredit">
            <td><a data-link :href="'/permohonan/' + k.id_kredit">{{ k.id_kredit }}</a></td>
            <td>{{ k.label }}</td>
          </tr>
        </tbody>
      </table>
    </section>

    <SpouseModal
      v-if="showSpouseModal"
      :cif="cif"
      :spouse="spouseRow"
      :on-close="() => (showSpouseModal = false)"
      :on-saved="spouseSaved"
    />
  </template>
</template>

