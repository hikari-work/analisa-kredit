<script setup>
import { ref, reactive, computed, onMounted, onBeforeUnmount } from 'vue';
import { api, qs } from '../../lib/api.js';
import { can, session } from '../../lib/session.js';
import { navigate } from '../../lib/router.js';
import { showError, showToast } from '../../lib/toast.js';
import SearchSelect from '../../components/SearchSelect.vue';
import Region from '../../components/Region.vue';
import DateInput from '../../components/DateInput.vue';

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

const emptyForm = () => ({
  cif: '',
  nik: '',
  nama_sesuai_id: '',
  nama_lengkap: '',
  nama_panggilan: '',
  jenis_id: '',
  jenis_kelamin: '',
  tempat_lahir: '',
  tanggal_lahir: '',
  status_perkawinan: '',
  agama: '',
  pendidikan: '',
  gelar: '',
  hobi: '',
  npwp: '',
  email: '',
  nomor_hp: '',
  nomor_telepon: '',
  hubungan_dengan_bank: '',
  golongan_debitur: '',
  jumlah_anak: '',
  jumlah_tanggungan: '',
  alamat: '',
  rt: '',
  rw: '',
  kode_provinsi: '',
  kode_kabupaten: '',
  kode_kecamatan: '',
  kode_desa: '',
  kode_pos: '',
  alamat_tempat_tinggal: '',
  tahun_tinggal: '',
  status_tempat_tinggal: '',
  alamat_sebelumnya: '',
  nama_ibu_kandung: '',
  kode_sektor_ekonomi: '',
  pekerjaan: '',
  detail_pekerjaan: '',
  lama_bekerja_tahun: '',
  tempat_bekerja: '',
  alamat_tempat_bekerja: '',
  sumber_penghasilan: '',
  cara_pembelian: '',
  cara_pemasaran: '',
  pelanggan: '',
  pisah_harta: 'n',
  latitude: '',
  longitude: ''
});

const today = new Date().toISOString().slice(0, 10);

const form = reactive(emptyForm());
const options = ref({});
const sectors = ref([]);
const showCreate = ref(false);
const busy = ref(false);
const reserving = ref(false);
const errs = ref({});
let disposed = false;

const canEdit = computed(() => can(['AO']));

onMounted(() => {
  loadRefs();
  window.addEventListener('beforeunload', onBeforeUnload);
});

onBeforeUnmount(() => {
  disposed = true;
  window.removeEventListener('beforeunload', onBeforeUnload);
  releaseReservation();
});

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

async function searchDebtors(term) {
  return await api.get('/debitur' + qs({ format: 'select2', q: term }));
}

function selectDebtor(item) {
  navigate('/debitur/' + item.id);
}

function num(v) {
  return v === '' || v === null || v === undefined ? null : Number(v);
}
function nz(v) {
  return v === '' || v === null || v === undefined ? null : v;
}

async function openCreate() {
  if (showCreate.value || reserving.value) return;
  reserving.value = true;
  try {
    const r = await api.post('/cif-reservations');
    if (disposed) {
      api.del('/cif-reservations/' + r.cif).catch(() => {});
      return;
    }
    Object.assign(form, emptyForm());
    form.cif = r.cif;
    errs.value = {};
    showCreate.value = true;
  } catch (e) {
    showError(e);
  } finally {
    reserving.value = false;
  }
}

function releaseReservation() {
  const cif = form.cif;
  if (!cif) return;
  form.cif = '';
  api.del('/cif-reservations/' + cif).catch(() => {});
}

function closeCreate() {
  if (busy.value) return;
  showCreate.value = false;
  errs.value = {};
  releaseReservation();
}

function onBeforeUnload() {
  if (!form.cif) return;
  // keepalive lets the DELETE outlive the page; the reservation TTL is the backstop.
  fetch('/api/v1/cif-reservations/' + form.cif, {
    method: 'DELETE',
    keepalive: true,
    credentials: 'include',
    headers: session.token ? { Authorization: 'Bearer ' + session.token } : {}
  }).catch(() => {});
}

async function reserveAgain() {
  if (!showCreate.value) return;
  try {
    const r = await api.post('/cif-reservations');
    form.cif = r.cif;
    showToast('CIF diperbarui, silakan simpan kembali.');
  } catch (e) {
    showError(e);
  }
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  busy.value = true;
  const body = {
    cif: form.cif.trim(),
    nik: form.nik.trim(),
    nama_sesuai_id: form.nama_sesuai_id,
    nama_lengkap: nz(form.nama_lengkap),
    nama_panggilan: nz(form.nama_panggilan),
    jenis_id: form.jenis_id,
    jenis_kelamin: form.jenis_kelamin,
    tempat_lahir: form.tempat_lahir,
    tanggal_lahir: form.tanggal_lahir,
    status_perkawinan: form.status_perkawinan,
    agama: form.agama,
    pendidikan: form.pendidikan,
    gelar: nz(form.gelar),
    hobi: form.hobi,
    npwp: nz(form.npwp),
    email: nz(form.email),
    nomor_hp: nz(form.nomor_hp),
    nomor_telepon: nz(form.nomor_telepon),
    hubungan_dengan_bank: form.hubungan_dengan_bank,
    golongan_debitur: form.golongan_debitur,
    jumlah_anak: num(form.jumlah_anak),
    jumlah_tanggungan: num(form.jumlah_tanggungan),
    alamat: nz(form.alamat),
    rt: form.rt,
    rw: form.rw,
    kode_provinsi: form.kode_provinsi || '',
    kode_kabupaten: form.kode_kabupaten || '',
    kode_kecamatan: form.kode_kecamatan || '',
    kode_desa: form.kode_desa || '',
    kode_pos: nz(form.kode_pos),
    alamat_tempat_tinggal: nz(form.alamat_tempat_tinggal),
    latitude: num(form.latitude),
    longitude: num(form.longitude),
    tahun_tinggal: num(form.tahun_tinggal),
    status_tempat_tinggal: form.status_tempat_tinggal,
    alamat_sebelumnya: nz(form.alamat_sebelumnya),
    nama_ibu_kandung: form.nama_ibu_kandung,
    kode_sektor_ekonomi: form.kode_sektor_ekonomi,
    pekerjaan: form.pekerjaan,
    detail_pekerjaan: form.detail_pekerjaan,
    lama_bekerja_tahun: num(form.lama_bekerja_tahun),
    tempat_bekerja: form.tempat_bekerja,
    alamat_tempat_bekerja: form.alamat_tempat_bekerja,
    sumber_penghasilan: form.sumber_penghasilan,
    cara_pembelian: nz(form.cara_pembelian),
    cara_pemasaran: nz(form.cara_pemasaran),
    pelanggan: nz(form.pelanggan),
    pisah_harta: form.pisah_harta
  };
  try {
    const saved = await api.post('/debitur', body);
    form.cif = '';
    showToast('Debitur baru disimpan.');
    navigate('/debitur/' + saved.cif);
  } catch (err) {
    // 409 = expired/free number, 403 = another user reclaimed it. Both mean
    // this form lost its reservation, so ask the server for a fresh number
    // without discarding what the user already typed.
    if (err.fields?.cif && (err.status === 409 || err.status === 403)) {
      await reserveAgain();
      return;
    }
    errs.value = err.fields || {};
    showError(err);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <h1>PROFIL</h1>

  <div class="panel" style="max-width: 640px">
    <SearchSelect
      id="cari-debitur"
      label="Debitur"
      placeholder="-- Pilih Debitur --"
      :minChars="2"
      :search="searchDebtors"
      :on-select="selectDebtor"
    />
    <div v-if="canEdit" class="row" style="margin-top: 0.8rem">
      <div class="spacer"></div>
      <button class="primary" @click="openCreate">Debitur Baru</button>
    </div>
  </div>

  <form v-if="showCreate" class="panel" style="margin-top: 1rem" @submit="save">
    <div class="row">
      <h2>DEBITUR BARU</h2>
      <div class="spacer"></div>
      <button type="button" :disabled="busy" @click="closeCreate">Tutup</button>
    </div>

    <h3>Identitas</h3>
    <div class="grid cols-3">
      <div class="field">
        <label for="c-cif">No. CIF (otomatis)</label>
        <input id="c-cif" :value="form.cif" disabled />
      </div>
      <div class="field">
        <label for="c-nik">NIK (16 digit)</label>
        <input id="c-nik" v-model="form.nik" maxlength="16" pattern="\d{16}" required :disabled="busy" />
        <p v-if="errs.nik" class="field-error">{{ errs.nik }}</p>
      </div>
      <div class="field">
        <label for="c-nama-id">Nama Sesuai Identitas</label>
        <input id="c-nama-id" v-model="form.nama_sesuai_id" v-titlecase required :disabled="busy" />
        <p v-if="errs.nama_sesuai_id" class="field-error">{{ errs.nama_sesuai_id }}</p>
      </div>
      <div class="field">
        <label for="c-nama-lengkap">Nama Lengkap</label>
        <input id="c-nama-lengkap" v-model="form.nama_lengkap" v-titlecase required :disabled="busy" />
        <p v-if="errs.nama_lengkap" class="field-error">{{ errs.nama_lengkap }}</p>
      </div>
      <div class="field">
        <label for="c-panggilan">Nama Panggilan</label>
        <input id="c-panggilan" v-model="form.nama_panggilan" v-titlecase required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-jenis-id">Jenis Identitas</label>
        <select id="c-jenis-id" v-model="form.jenis_id" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.jenis_id || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-jk">Jenis Kelamin</label>
        <select id="c-jk" v-model="form.jenis_kelamin" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.jenis_kelamin || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-tempat-lahir">Tempat Lahir</label>
        <input id="c-tempat-lahir" v-model="form.tempat_lahir" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-tgl-lahir">Tanggal Lahir</label>
        <DateInput id="c-tgl-lahir" :max="today" v-model="form.tanggal_lahir" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-status-kawin">Status Perkawinan</label>
        <select id="c-status-kawin" v-model="form.status_perkawinan" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.status_perkawinan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-agama">Agama</label>
        <select id="c-agama" v-model="form.agama" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.agama || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-pendidikan">Pendidikan</label>
        <select id="c-pendidikan" v-model="form.pendidikan" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.pendidikan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div v-if="Number(form.pendidikan) > 5" class="field">
        <label for="c-gelar">Gelar</label>
        <input id="c-gelar" v-model="form.gelar" required :disabled="busy" />
        <p v-if="errs.gelar" class="field-error">{{ errs.gelar }}</p>
      </div>
      <div class="field">
        <label for="c-hobi">Hobi</label>
        <input id="c-hobi" v-model="form.hobi" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-npwp">NPWP</label>
        <input id="c-npwp" v-model="form.npwp" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-email">Email</label>
        <input id="c-email" type="email" v-model="form.email" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-hp">No. HP</label>
        <input id="c-hp" v-model="form.nomor_hp" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-telp">No. Telepon</label>
        <input id="c-telp" v-model="form.nomor_telepon" :disabled="busy" />
      </div>
    </div>

    <h3>Alamat</h3>
    <div class="grid cols-3">
      <div class="field">
        <label for="c-alamat">Dukuh/Dusun/Jalan</label>
        <input id="c-alamat" v-model="form.alamat" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-rt">RT</label>
        <input id="c-rt" v-model="form.rt" maxlength="3" pattern="\d{3}" required :disabled="busy" />
        <p v-if="errs.rt" class="field-error">{{ errs.rt }}</p>
      </div>
      <div class="field">
        <label for="c-rw">RW</label>
        <input id="c-rw" v-model="form.rw" maxlength="3" pattern="\d{3}" required :disabled="busy" />
        <p v-if="errs.rw" class="field-error">{{ errs.rw }}</p>
      </div>
    </div>
    <fieldset class="plain" :disabled="busy">
      <Region
        v-model:province-code="form.kode_provinsi"
        v-model:regency-code="form.kode_kabupaten"
        v-model:district-code="form.kode_kecamatan"
        v-model:village-code="form.kode_desa"
        idPrefix="c-wil"
        required
      />
    </fieldset>
    <div class="grid cols-3">
      <div class="field">
        <label for="c-kodepos">Kode Pos</label>
        <input id="c-kodepos" v-model="form.kode_pos" maxlength="5" pattern="\d{5}" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-tahun-tinggal">Lama Tinggal (tahun)</label>
        <input id="c-tahun-tinggal" type="number" min="0" v-model="form.tahun_tinggal" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-status-tinggal">Status Tempat Tinggal</label>
        <select id="c-status-tinggal" v-model="form.status_tempat_tinggal" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.status_tempat_tinggal || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-alamat-sebelum">Alamat Sebelumnya</label>
        <input id="c-alamat-sebelum" v-model="form.alamat_sebelumnya" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-lat">Latitude</label>
        <input id="c-lat" type="number" step="any" v-model="form.latitude" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-lng">Longitude</label>
        <input id="c-lng" type="number" step="any" v-model="form.longitude" :disabled="busy" />
      </div>
    </div>

    <h3>Pekerjaan</h3>
    <div class="grid cols-3">
      <div class="field">
        <label for="c-sektor">Sektor Ekonomi</label>
        <select id="c-sektor" v-model="form.kode_sektor_ekonomi" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="s in sectors" :key="s.kode" :value="s.kode">{{ s.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-pekerjaan">Pekerjaan</label>
        <select id="c-pekerjaan" v-model="form.pekerjaan" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.pekerjaan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-detail-pekerjaan">Detail Pekerjaan</label>
        <input id="c-detail-pekerjaan" v-model="form.detail_pekerjaan" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-lama-kerja">Lama Bekerja (tahun)</label>
        <input id="c-lama-kerja" type="number" min="0" v-model="form.lama_bekerja_tahun" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-tempat-kerja">Tempat Bekerja</label>
        <input id="c-tempat-kerja" v-model="form.tempat_bekerja" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-alamat-kerja">Alamat Tempat Bekerja</label>
        <input id="c-alamat-kerja" v-model="form.alamat_tempat_bekerja" required :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-sumber">Sumber Penghasilan</label>
        <select id="c-sumber" v-model="form.sumber_penghasilan" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.sumber_penghasilan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <template v-if="String(form.sumber_penghasilan) === '22'">
        <div class="field">
          <label for="c-cara-beli">Cara Pembelian</label>
          <input id="c-cara-beli" v-model="form.cara_pembelian" :disabled="busy" />
        </div>
        <div class="field">
          <label for="c-cara-pasar">Cara Pemasaran</label>
          <input id="c-cara-pasar" v-model="form.cara_pemasaran" :disabled="busy" />
        </div>
        <div class="field">
          <label for="c-pelanggan">Nama Pelanggan</label>
          <input id="c-pelanggan" v-model="form.pelanggan" :disabled="busy" />
        </div>
      </template>
      <div class="field">
        <label for="c-ibu">Nama Gadis Ibu Kandung</label>
        <input id="c-ibu" v-model="form.nama_ibu_kandung" v-titlecase required :disabled="busy" />
      </div>
    </div>

    <h3>Bank</h3>
    <div class="grid cols-3">
      <div class="field">
        <label for="c-hubungan">Hubungan Dengan Bank</label>
        <select id="c-hubungan" v-model="form.hubungan_dengan_bank" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.hubungan_dengan_bank || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-golongan">Golongan Debitur</label>
        <select id="c-golongan" v-model="form.golongan_debitur" required :disabled="busy">
          <option value="">-- Pilih --</option>
          <option v-for="o in options.golongan_debitur || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
        </select>
      </div>
      <div class="field">
        <label for="c-pisah">Perjanjian Pisah Harta</label>
        <select id="c-pisah" v-model="form.pisah_harta" :disabled="busy">
          <option value="n">Tidak</option>
          <option value="y">Iya</option>
        </select>
      </div>
      <div class="field">
        <label for="c-anak">Jumlah Anak</label>
        <input id="c-anak" type="number" min="0" v-model="form.jumlah_anak" :disabled="busy" />
      </div>
      <div class="field">
        <label for="c-tanggungan">Jumlah Tanggungan</label>
        <input id="c-tanggungan" type="number" min="0" v-model="form.jumlah_tanggungan" :disabled="busy" />
      </div>
    </div>

    <p v-if="Object.keys(errs).length" class="field-error" role="alert">Periksa kembali isian yang ditandai.</p>

    <div class="row">
      <div class="spacer"></div>
      <button type="button" :disabled="busy" @click="closeCreate">Batal</button>
      <button class="primary" type="submit" :disabled="busy">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
    </div>
  </form>
</template>

<style scoped>
.plain {
  border: 0;
  padding: 0;
  margin: 0;
  min-width: 0;
}
</style>
