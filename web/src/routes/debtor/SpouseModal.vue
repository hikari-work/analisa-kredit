<script setup>
import { reactive, ref, computed, watch } from 'vue';
import { api } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import Region from '../../components/Region.vue';
import DateInput from '../../components/DateInput.vue';

const props = defineProps({
  cif: { type: String, default: '' },
  spouse: { type: Object, default: null },
  onClose: { type: Function, default: () => {} },
  onSaved: { type: Function, default: () => {} }
});

const edit = computed(() => !!props.spouse);

function blank(row) {
  return {
    pasangan_cif: row?.pasangan_cif || '',
    nama_sesuai_id: row?.nama_sesuai_id || '',
    tempat_lahir: '',
    tanggal_lahir: '',
    status_pasangan: row?.status_pasangan === 2 || row?.status_pasangan === '2' ? '2' : '1',
    pekerjaan: row?.pekerjaan || '',
    detail_pekerjaan: '',
    alamat: '',
    rt: '',
    rw: '',
    kode_provinsi: '',
    kode_kabupaten: '',
    kode_kecamatan: '',
    kode_desa: '',
    nomor_akta_perkawinan: row?.nomor_akta_perkawinan || ''
  };
}

const form = reactive(blank(null));
const occupations = ref([]);
const busy = ref(false);
const loading = ref(false);
const errs = ref({});

const today = new Date().toISOString().slice(0, 10);

async function loadOptions() {
  try {
    const r = await api.get('/ref/opsi/pekerjaan');
    occupations.value = r.items || [];
  } catch (e) {
    showError(e);
  }
}

async function loadProfile(spouseCif) {
  loading.value = true;
  try {
    const p = await api.get('/debitur/' + spouseCif);
    Object.assign(form, {
      nama_sesuai_id: p.nama_sesuai_id || form.nama_sesuai_id,
      tempat_lahir: p.tempat_lahir || '',
      tanggal_lahir: p.tanggal_lahir || '',
      pekerjaan: p.pekerjaan || '',
      detail_pekerjaan: p.detail_pekerjaan || '',
      alamat: p.alamat || '',
      rt: p.rt || '',
      rw: p.rw || '',
      kode_provinsi: p.kode_provinsi || '',
      kode_kabupaten: p.kode_kabupaten || '',
      kode_kecamatan: p.kode_kecamatan || '',
      kode_desa: p.kode_desa || ''
    });
  } catch (e) {
    if (e.status !== 404) showError(e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.spouse,
  (row) => {
    Object.assign(form, blank(row));
    errs.value = {};
    void loadOptions();
    if (row) void loadProfile(row.pasangan_cif);
  },
  { immediate: true }
);

function onKey(e) {
  if (e.key === 'Escape') props.onClose?.();
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  if (!/^\d{16}$/.test(form.pasangan_cif)) {
    errs.value = { pasangan_cif: 'CIF pasangan harus 16 digit.' };
    return;
  }
  if (!/^\d{3}$/.test(form.rt)) {
    errs.value = { rt: 'RT harus 3 digit.' };
    return;
  }
  if (!/^\d{3}$/.test(form.rw)) {
    errs.value = { rw: 'RW harus 3 digit.' };
    return;
  }
  busy.value = true;
  const body = {
    pasangan_cif: form.pasangan_cif,
    nama_sesuai_id: form.nama_sesuai_id,
    tempat_lahir: form.tempat_lahir,
    tanggal_lahir: form.tanggal_lahir,
    status_pasangan: form.status_pasangan,
    pekerjaan: form.pekerjaan,
    detail_pekerjaan: form.detail_pekerjaan,
    alamat: form.alamat,
    rt: form.rt,
    rw: form.rw,
    kode_provinsi: form.kode_provinsi || '',
    kode_kabupaten: form.kode_kabupaten || '',
    kode_kecamatan: form.kode_kecamatan || '',
    kode_desa: form.kode_desa || '',
    nomor_akta_perkawinan: form.nomor_akta_perkawinan
  };
  try {
    if (edit.value) {
      await api.put('/debitur/' + props.cif + '/pasangan/' + props.spouse.pasangan_cif, body);
      showToast('Pasangan disimpan.');
    } else {
      await api.post('/debitur/' + props.cif + '/pasangan', body);
      showToast('Pasangan ditambahkan.');
    }
    props.onSaved?.();
  } catch (err) {
    errs.value = err.fields || {};
    showError(err);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="overlay" role="dialog" aria-modal="true" aria-labelledby="pasangan-title" @keydown="onKey">
    <form class="modal panel" @submit="save">
      <h2 id="pasangan-title">{{ edit ? 'EDIT PASANGAN' : 'TAMBAH PASANGAN' }}</h2>
      <p v-if="loading" class="muted">Memuat data pasangan…</p>

      <div class="grid cols-2">
        <div class="field">
          <label for="p-cif">CIF Pasangan</label>
          <input
            id="p-cif"
            v-model="form.pasangan_cif"
            maxlength="16"
            pattern="\d{16}"
            required
            :disabled="edit || busy"
          />
          <p v-if="errs.pasangan_cif" class="field-error">{{ errs.pasangan_cif }}</p>
        </div>
        <div class="field">
          <label for="p-nama">Nama Sesuai Identitas</label>
          <input id="p-nama" v-model="form.nama_sesuai_id" v-titlecase required :disabled="busy" />
          <p v-if="errs.nama_sesuai_id" class="field-error">{{ errs.nama_sesuai_id }}</p>
        </div>
        <div class="field">
          <label for="p-tempat">Tempat Lahir</label>
          <input id="p-tempat" v-model="form.tempat_lahir" required :disabled="busy" />
          <p v-if="errs.tempat_lahir" class="field-error">{{ errs.tempat_lahir }}</p>
        </div>
        <div class="field">
          <label for="p-tgl">Tanggal Lahir</label>
          <DateInput
            id="p-tgl"
            :max="today"
            v-model="form.tanggal_lahir"
            required
            :disabled="busy"
          />
          <p v-if="errs.tanggal_lahir" class="field-error">{{ errs.tanggal_lahir }}</p>
        </div>
        <div class="field">
          <label for="p-status">Status Pasangan</label>
          <select id="p-status" v-model="form.status_pasangan" required :disabled="busy">
            <option value="1">Istri</option>
            <option value="2">Suami</option>
          </select>
        </div>
        <div class="field">
          <label for="p-pekerjaan">Pekerjaan</label>
          <select id="p-pekerjaan" v-model="form.pekerjaan" required :disabled="busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in occupations" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
          <p v-if="errs.pekerjaan" class="field-error">{{ errs.pekerjaan }}</p>
        </div>
        <div class="field">
          <label for="p-detail">Detail Pekerjaan</label>
          <input id="p-detail" v-model="form.detail_pekerjaan" required :disabled="busy" />
          <p v-if="errs.detail_pekerjaan" class="field-error">{{ errs.detail_pekerjaan }}</p>
        </div>
        <div class="field">
          <label for="p-akta">Nomor Akta Perkawinan</label>
          <input id="p-akta" v-model="form.nomor_akta_perkawinan" required :disabled="busy" />
          <p v-if="errs.nomor_akta_perkawinan" class="field-error">{{ errs.nomor_akta_perkawinan }}</p>
        </div>
      </div>

      <div class="field">
        <label for="p-alamat">Dukuh/Dusun/Jalan</label>
        <input id="p-alamat" v-model="form.alamat" required :disabled="busy" />
        <p v-if="errs.alamat" class="field-error">{{ errs.alamat }}</p>
      </div>
      <div class="grid cols-2">
        <div class="field">
          <label for="p-rt">RT</label>
          <input id="p-rt" v-model="form.rt" maxlength="3" pattern="\d{3}" required :disabled="busy" />
          <p v-if="errs.rt" class="field-error">{{ errs.rt }}</p>
        </div>
        <div class="field">
          <label for="p-rw">RW</label>
          <input id="p-rw" v-model="form.rw" maxlength="3" pattern="\d{3}" required :disabled="busy" />
          <p v-if="errs.rw" class="field-error">{{ errs.rw }}</p>
        </div>
      </div>

      <fieldset class="plain" :disabled="busy">
        <Region
          v-model:province-code="form.kode_provinsi"
          v-model:regency-code="form.kode_kabupaten"
          v-model:district-code="form.kode_kecamatan"
          v-model:village-code="form.kode_desa"
          idPrefix="p-wil"
          required
        />
      </fieldset>

      <div class="row" style="margin-top: 1rem">
        <div class="spacer"></div>
        <button type="button" :disabled="busy" @click="onClose?.()">Batal</button>
        <button class="primary" type="submit" :disabled="busy">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 40;
  background: rgba(0, 0, 0, 0.35);
  display: grid;
  place-items: start center;
  padding: 2rem 1rem;
  overflow-y: auto;
}
.modal {
  width: min(760px, 100%);
  max-height: calc(100vh - 4rem);
  overflow-y: auto;
}
.plain {
  border: 0;
  padding: 0;
  margin: 0;
  min-width: 0;
}
</style>
