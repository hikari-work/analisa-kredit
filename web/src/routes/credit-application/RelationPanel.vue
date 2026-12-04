<script setup>
import { ref, reactive, computed, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { session, isAdmin } from '../../lib/session.js';
import { showError, showToast } from '../../lib/toast.js';
import { formatRupiah } from '../../lib/format.js';
import SearchSelect from '../../components/SearchSelect.vue';
import MoneyInput from '../../components/MoneyInput.vue';

const props = defineProps({
  cif: { type: String, default: '' },
  creditId: { type: String, default: '' }
});

const KINDS = {
  PENJAMIN: { label: 'Penjamin', field: 'cif_penjamin' },
  PENDAMPING: { label: 'Pendamping', field: 'pendamping_cif' }
};

const rows = reactive({ PENJAMIN: [], PENDAMPING: [] });
const loading = ref(false);
const busy = ref(false);
const admin = computed(() => isAdmin());
const writable = computed(() => session.user?.role === 'AO');
const kinds = computed(() => (props.creditId ? ['PENJAMIN', 'PENDAMPING'] : ['PENDAMPING']));

const form = reactive({
  kind: '',
  cif: '',
  nama: '',
  nilai_jaminan: null,
  editing: false
});

async function load() {
  if (admin.value) return;
  loading.value = true;
  rows.PENJAMIN = [];
  rows.PENDAMPING = [];
  try {
    const jobs = [];
    if (props.creditId) {
      jobs.push(
        api
          .get('/permohonan/' + encodeURIComponent(props.creditId) + '/penjamin')
          .then((r) => (rows.PENJAMIN = r.items || []))
      );
    }
    if (props.cif) {
      jobs.push(
        api
          .get('/debitur/' + encodeURIComponent(props.cif) + '/pendamping')
          .then((r) => (rows.PENDAMPING = r.items || []))
      );
    }
    await Promise.all(jobs);
  } catch (e) {
    if (e.status !== 403) showError(e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => [props.cif, props.creditId],
  () => {
    closeForm();
    load();
  },
  { immediate: true }
);

function searchDebtors(term) {
  return api.get('/debitur' + qs({ format: 'select2', q: term }));
}

function openAdd(kind) {
  Object.assign(form, { kind, cif: '', nama: '', nilai_jaminan: null, editing: false });
}

function openEdit(kind, item) {
  const key = KINDS[kind].field;
  Object.assign(form, {
    kind,
    cif: item[key],
    nama: item.nama_sesuai_id,
    nilai_jaminan: Number(item.nilai_jaminan) || null,
    editing: true
  });
}

function closeForm() {
  Object.assign(form, { kind: '', cif: '', nama: '', nilai_jaminan: null, editing: false });
}

function selectDebtor(item) {
  form.cif = item.id;
  form.nama = item.text;
}

async function submit(kind) {
  if (!form.cif) {
    showError({ message: 'Pilih CIF debitur terlebih dahulu.' });
    return;
  }
  busy.value = true;
  try {
    if (kind === 'PENJAMIN') {
      await api.post('/permohonan/' + encodeURIComponent(props.creditId) + '/penjamin', {
        cif_penjamin: form.cif,
        nilai_jaminan: Number(form.nilai_jaminan) || 0
      });
    } else {
      await api.post('/debitur/' + encodeURIComponent(props.cif) + '/pendamping', {
        pendamping_cif: form.cif
      });
    }
    showToast(KINDS[kind].label + ' tersimpan.');
    closeForm();
    await load();
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function remove(kind, item) {
  if (!confirm(`Hapus ${KINDS[kind].label.toLowerCase()} ${item.nama_sesuai_id}?`)) return;
  busy.value = true;
  try {
    if (kind === 'PENJAMIN') {
      await api.del(
        '/permohonan/' +
          encodeURIComponent(props.creditId) +
          '/penjamin/' +
          encodeURIComponent(item.cif_penjamin)
      );
    } else {
      await api.del(
        '/debitur/' +
          encodeURIComponent(props.cif) +
          '/pendamping/' +
          encodeURIComponent(item.pendamping_cif)
      );
    }
    showToast('Relasi dihapus.');
    await load();
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div v-if="admin" class="panel">
    <h2>PENJAMIN &amp; PENDAMPING</h2>
    <p class="muted">Relasi penjamin/pendamping tidak tersedia untuk peran ADMIN.</p>
  </div>
  <template v-else>
    <section v-if="loading" class="panel"><p class="muted">Memuat relasi…</p></section>
    <template v-else>
      <section
        v-for="kind in kinds"
        :key="kind"
        class="panel"
        style="margin-bottom: 1rem"
      >
        <div class="row">
          <h2>{{ KINDS[kind].label.toUpperCase() }}</h2>
          <div class="spacer"></div>
          <button v-if="writable" class="primary" :disabled="busy" @click="openAdd(kind)">
            + TAMBAH {{ KINDS[kind].label.toUpperCase() }}
          </button>
        </div>
        <p class="muted">
          Masukkan CIF debitur yang sudah terdaftar. Bila CIF belum ada,
          <a data-link href="/debitur">daftarkan dulu di menu Debitur</a>.
          <template v-if="kind === 'PENJAMIN'">Penjamin berlaku untuk permohonan ini.</template>
          <template v-else>Pendamping berlaku untuk CIF pemohon.</template>
        </p>

        <form v-if="form.kind === kind" class="add" @submit.prevent="submit(kind)">
          <div class="grid cols-2">
            <div class="field">
              <template v-if="form.cif">
                <label>Debitur</label>
                <div class="row">
                  <strong>{{ form.nama || form.cif }}</strong>
                  <div class="spacer"></div>
                  <button
                    v-if="!form.editing"
                    type="button"
                    @click="form.cif = ''; form.nama = ''"
                  >
                    Ganti
                  </button>
                </div>
              </template>
              <SearchSelect
                v-else
                :id="'rel-' + kind"
                label="CIF Debitur"
                placeholder="Cari nama / CIF debitur (min. 2 karakter)"
                :search="searchDebtors"
                :on-select="selectDebtor"
              />
            </div>
            <div v-if="kind === 'PENJAMIN'" class="field">
              <label :for="'rel-nilai-' + kind">Nilai Jaminan</label>
              <MoneyInput :id="'rel-nilai-' + kind" v-model="form.nilai_jaminan" />
            </div>
          </div>
          <div class="row">
            <div class="spacer"></div>
            <button type="button" :disabled="busy" @click="closeForm">Batal</button>
            <button class="primary" :disabled="busy || !form.cif">
              {{ busy ? 'Menyimpan…' : 'SIMPAN' }}
            </button>
          </div>
        </form>

        <p v-if="!rows[kind].length" class="muted">
          Belum ada {{ KINDS[kind].label.toLowerCase() }}.
        </p>
        <table v-else class="table">
          <thead>
            <tr>
              <th>CIF</th>
              <th>Nama</th>
              <th>Alamat</th>
              <th v-if="kind === 'PENJAMIN'">Nilai Jaminan</th>
              <th v-if="writable">Aksi</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in rows[kind]" :key="r[KINDS[kind].field]">
              <td>
                <a data-link :href="'/debitur/' + r[KINDS[kind].field]">
                  {{ r[KINDS[kind].field] }}
                </a>
              </td>
              <td>{{ r.nama_sesuai_id }}</td>
              <td class="muted">{{ r.detail || '-' }}</td>
              <td v-if="kind === 'PENJAMIN'" class="money">
                {{ formatRupiah(r.nilai_jaminan) }}
              </td>
              <td v-if="writable" class="row">
                <button type="button" :disabled="busy" @click="openEdit(kind, r)">Ubah</button>
                <button type="button" class="danger" :disabled="busy" @click="remove(kind, r)">
                  Hapus
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </section>
    </template>
  </template>
</template>

<style scoped>
.add {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 0.6rem;
  margin: 0.5rem 0;
}
</style>
