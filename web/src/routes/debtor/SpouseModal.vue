<script setup>
import { reactive, ref, computed, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import SearchSelect from '../../components/SearchSelect.vue';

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
    status_pasangan: row?.status_pasangan === 2 || row?.status_pasangan === '2' ? '2' : '1',
    nomor_akta_perkawinan: row?.nomor_akta_perkawinan || ''
  };
}

const form = reactive(blank(null));
const busy = ref(false);
const errs = ref({});

watch(
  () => props.spouse,
  (row) => {
    Object.assign(form, blank(row));
    errs.value = {};
  },
  { immediate: true }
);

async function searchDebtors(term) {
  const rows = await api.get('/debitur' + qs({ format: 'select2', q: term }));
  return rows.filter((r) => r.id !== props.cif);
}

function selectPartner(item) {
  form.pasangan_cif = item.id;
}

function clearPartner() {
  form.pasangan_cif = '';
}

function onKey(e) {
  if (e.key === 'Escape') props.onClose?.();
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  if (!/^\d{16}$/.test(form.pasangan_cif)) {
    errs.value = { pasangan_cif: 'Pilih debitur pasangan terlebih dahulu.' };
    return;
  }
  busy.value = true;
  const body = {
    pasangan_cif: form.pasangan_cif,
    status_pasangan: form.status_pasangan,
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

      <div v-if="edit" class="grid cols-2">
        <div class="field">
          <label for="p-cif">CIF Pasangan</label>
          <input id="p-cif" :value="spouse?.pasangan_cif || ''" disabled />
        </div>
        <div class="field">
          <label for="p-nama">Nama Pasangan</label>
          <input id="p-nama" :value="spouse?.nama_sesuai_id || '-'" disabled />
        </div>
      </div>
      <div v-else class="field">
        <SearchSelect
          id="p-cari"
          label="Debitur Pasangan"
          placeholder="-- Cari nama atau NIK --"
          :minChars="2"
          :search="searchDebtors"
          :on-select="selectPartner"
          :on-input="clearPartner"
        />
        <p class="muted">Pasangan harus terdaftar sebagai debitur. Daftarkan dulu di menu Debitur bila belum ada.</p>
        <p v-if="errs.pasangan_cif" class="field-error">{{ errs.pasangan_cif }}</p>
      </div>

      <div class="grid cols-2">
        <div class="field">
          <label for="p-status">Status Pasangan</label>
          <select id="p-status" v-model="form.status_pasangan" required :disabled="busy">
            <option value="1">Istri</option>
            <option value="2">Suami</option>
          </select>
        </div>
        <div class="field">
          <label for="p-akta">Nomor Akta Perkawinan</label>
          <input id="p-akta" v-model="form.nomor_akta_perkawinan" required :disabled="busy" />
          <p v-if="errs.nomor_akta_perkawinan" class="field-error">{{ errs.nomor_akta_perkawinan }}</p>
        </div>
      </div>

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
</style>
