<script setup>
import { ref, reactive, computed, watch } from 'vue';
import { api } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can } from '../../lib/session.js';
import { formatDateTime } from '../../lib/format.js';

const props = defineProps({ creditId: { type: String, default: '' } });

const NARRATIVES = [
  ['profile', 'Profile'],
  ['watak', 'Character (Watak)'],
  ['kemampuan', 'Capacity (Kemampuan)'],
  ['modal', 'Capital (Modal)'],
  ['agunan', 'Collateral (Agunan)'],
  ['kondisi_keuangan', 'Condition of Economics']
];
const SCORES = [
  ['skor_watak', 'Skor Watak'],
  ['skor_kemampuan', 'Skor Kemampuan'],
  ['skor_modal', 'Skor Modal'],
  ['skor_agunan', 'Skor Agunan'],
  ['skor_kondisi', 'Skor Kondisi']
];
const RECOMMENDATIONS = [
  ['LAYAK', 'Layak'],
  ['LAYAK_DENGAN_SYARAT', 'Layak dengan syarat'],
  ['TIDAK_LAYAK', 'Tidak layak']
];

const cif = ref('');
const loading = ref(true);
const hasData = ref(false);
const busy = ref(false);
const errs = ref({});
const history = ref([]);
const form = reactive(emptyForm());

const canSave = computed(() => can(['ANALIS']));
const requirementRequired = computed(() => form.rekomendasi === 'LAYAK_DENGAN_SYARAT');
const totalScore = computed(() => {
  const v = [form.skor_watak, form.skor_kemampuan, form.skor_modal, form.skor_agunan, form.skor_kondisi];
  if (v.some((x) => x === '' || x === null || x === undefined)) return null;
  const [w, k, m, a, c] = v.map(Number);
  return Math.round((0.3 * w + 0.25 * k + 0.15 * m + 0.2 * a + 0.1 * c) * 100) / 100;
});

function emptyForm() {
  return {
    profile: '',
    watak: '',
    kemampuan: '',
    modal: '',
    agunan: '',
    kondisi_keuangan: '',
    skor_watak: '',
    skor_kemampuan: '',
    skor_modal: '',
    skor_agunan: '',
    skor_kondisi: '',
    rekomendasi: '',
    syarat: '',
    catatan: ''
  };
}

function fill(a) {
  Object.assign(form, {
    profile: a.profile ?? '',
    watak: a.watak ?? '',
    kemampuan: a.kemampuan ?? '',
    modal: a.modal ?? '',
    agunan: a.agunan ?? '',
    kondisi_keuangan: a.kondisi_keuangan ?? '',
    skor_watak: a.skor_watak == null ? '' : String(a.skor_watak),
    skor_kemampuan: a.skor_kemampuan == null ? '' : String(a.skor_kemampuan),
    skor_modal: a.skor_modal == null ? '' : String(a.skor_modal),
    skor_agunan: a.skor_agunan == null ? '' : String(a.skor_agunan),
    skor_kondisi: a.skor_kondisi == null ? '' : String(a.skor_kondisi),
    rekomendasi: a.rekomendasi ?? '',
    syarat: a.syarat ?? '',
    catatan: a.catatan ?? ''
  });
}

watch(
  () => props.creditId,
  (id) => {
    if (id) load(id);
  },
  { immediate: true }
);

async function load(id) {
  loading.value = true;
  errs.value = {};
  hasData.value = false;
  try {
    const p = await api.get(`/permohonan/${encodeURIComponent(id)}`);
    cif.value = p.cif;
    try {
      const a = await api.get(`/analisa-5c/${cif.value}`);
      fill(a);
      hasData.value = true;
    } catch (e) {
      if (e.status === 404) fill(emptyForm());
      else throw e;
    }
    loadHistory();
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

async function loadHistory() {
  try {
    const r = await api.get(`/analisa-5c/${cif.value}/histori?page=1&per_page=25`);
    history.value = r.items || [];
  } catch {
    history.value = [];
  }
}

function body() {
  const score = (v) => (v === '' ? null : Number(v));
  return {
    id_kredit: props.creditId,
    profile: form.profile,
    watak: form.watak,
    kemampuan: form.kemampuan,
    modal: form.modal,
    agunan: form.agunan,
    kondisi_keuangan: form.kondisi_keuangan,
    skor_watak: score(form.skor_watak),
    skor_kemampuan: score(form.skor_kemampuan),
    skor_modal: score(form.skor_modal),
    skor_agunan: score(form.skor_agunan),
    skor_kondisi: score(form.skor_kondisi),
    rekomendasi: form.rekomendasi || null,
    syarat: form.syarat || null,
    catatan: form.catatan || null
  };
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  busy.value = true;
  try {
    const r = await api.put(`/analisa-5c/${cif.value}`, body());
    fill(r);
    hasData.value = true;
    showToast('Data berhasil disimpan');
    loadHistory();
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
  <div v-else-if="!cif" class="panel"><p class="muted">Permohonan tidak ditemukan.</p></div>
  <template v-else>
    <div class="panel">
      <div class="row">
        <h2>Analisa 5C — {{ cif }}</h2>
        <span class="spacer"></span>
        <span v-if="!hasData" class="badge warn">Belum ada data</span>
      </div>

      <form @submit="save">
        <div class="grid cols-2">
          <div v-for="[k, label] in NARRATIVES" :key="k" class="field">
            <label :for="`a5c-${k}`">{{ label }}</label>
            <textarea
              :id="`a5c-${k}`"
              rows="3"
              maxlength="10000"
              required
              :disabled="!canSave"
              v-model="form[k]"
            ></textarea>
            <div v-if="errs[k]" class="field-error">{{ errs[k] }}</div>
          </div>
        </div>

        <div class="grid cols-3">
          <div v-for="[k, label] in SCORES" :key="k" class="field">
            <label :for="`a5c-${k}`">{{ label }}</label>
            <select :id="`a5c-${k}`" :disabled="!canSave" v-model="form[k]">
              <option value="">-- Pilih --</option>
              <option v-for="n in [1, 2, 3, 4, 5]" :key="n" :value="String(n)">{{ n }}</option>
            </select>
            <div v-if="errs[k]" class="field-error">{{ errs[k] }}</div>
          </div>
        </div>

        <div class="grid cols-2">
          <div class="field">
            <label for="a5c-total">Skor Total</label>
            <input id="a5c-total" readonly :value="totalScore ?? ''" />
          </div>
          <div class="field">
            <label for="a5c-rekomendasi">Rekomendasi</label>
            <select id="a5c-rekomendasi" :disabled="!canSave" v-model="form.rekomendasi">
              <option value="">-- Pilih --</option>
              <option v-for="[v, label] in RECOMMENDATIONS" :key="v" :value="v">{{ label }}</option>
            </select>
            <div v-if="errs.rekomendasi" class="field-error">{{ errs.rekomendasi }}</div>
          </div>
        </div>

        <div class="field">
          <label for="a5c-syarat">Syarat{{ requirementRequired ? ' (wajib)' : '' }}</label>
          <textarea
            id="a5c-syarat"
            rows="2"
            maxlength="5000"
            :required="requirementRequired"
            :disabled="!canSave"
            v-model="form.syarat"
          ></textarea>
          <div v-if="errs.syarat" class="field-error">{{ errs.syarat }}</div>
        </div>

        <div class="field">
          <label for="a5c-catatan">Catatan</label>
          <textarea id="a5c-catatan" rows="2" maxlength="5000" :disabled="!canSave" v-model="form.catatan"></textarea>
          <div v-if="errs.catatan" class="field-error">{{ errs.catatan }}</div>
        </div>

        <button v-if="canSave" class="primary" type="submit" :disabled="busy">
          {{ busy ? 'Menyimpan…' : 'Simpan' }}
        </button>
      </form>
    </div>

    <div class="panel" style="margin-top: 1rem">
      <h2>Riwayat</h2>
      <p v-if="history.length === 0" class="muted">Belum ada riwayat.</p>
      <table v-else class="table">
        <thead>
          <tr><th>Waktu</th><th>Aktor</th><th>Aksi</th></tr>
        </thead>
        <tbody>
          <tr v-for="r in history" :key="r.id">
            <td>{{ formatDateTime(r.created_at) }}</td>
            <td>{{ r.aktor }}</td>
            <td>{{ r.aksi }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </template>
</template>
