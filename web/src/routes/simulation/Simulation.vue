<script setup>
import { ref, computed, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can } from '../../lib/session.js';
import { formatRupiah, formatDate } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';
import DateInput from '../../components/DateInput.vue';

const SYSTEMS = [
  ['anuitas', 'Anuitas'],
  ['bt', 'Bulanan Tetap'],
  ['efektif', 'Efektif'],
  ['flat', 'Flat'],
  ['rc', 'Rekening Koran']
];

const amount = ref(null);
const term = ref(null);
const rate = ref(null);
const system = ref('anuitas');
const date = ref('');
const result = ref(null);
const errs = ref({});
const busy = ref(false);
const saveBusy = ref(false);
const pdfBusy = ref(false);
const pdfUrl = ref(null);

const canSave = computed(() => can(['AO', 'ANALIS']));

function body() {
  return {
    jumlah_kredit: amount.value,
    jangka_waktu: term.value,
    suku_bunga: rate.value,
    sistem_angsuran: system.value,
    tanggal_realisasi: date.value
  };
}

async function compute() {
  busy.value = true;
  try {
    result.value = await api.post('/simulasi', body());
    errs.value = {};
    revokePdf();
  } catch (e) {
    result.value = null;
    if (e.fields && Object.keys(e.fields).length) errs.value = e.fields;
    else showError(e);
  } finally {
    busy.value = false;
  }
}

async function save() {
  saveBusy.value = true;
  try {
    const r = await api.post('/simulasi/simpan', body());
    showToast(`Simulasi tersimpan (#${r.id}).`);
  } catch (e) {
    if (e.status === 403) showToast('Anda tidak berhak menyimpan simulasi.', 'error');
    else showError(e);
  } finally {
    saveBusy.value = false;
  }
}

async function printPdf() {
  pdfBusy.value = true;
  try {
    const res = await api.raw('/simulasi/pdf' + qs(body()));
    const blob = await res.blob();
    revokePdf();
    pdfUrl.value = URL.createObjectURL(blob);
  } catch (e) {
    showError(e);
  } finally {
    pdfBusy.value = false;
  }
}

function revokePdf() {
  if (pdfUrl.value) {
    URL.revokeObjectURL(pdfUrl.value);
    pdfUrl.value = null;
  }
}

onUnmounted(revokePdf);
</script>

<template>
  <div class="panel">
    <h1>Simulasi Angsuran</h1>
    <form @submit.prevent="compute">
      <div class="grid cols-2">
        <div class="field">
          <label for="jk">Jumlah Pinjaman (Rp.)</label>
          <MoneyInput id="jk" v-model="amount" />
          <div v-if="errs.jumlah_kredit" class="field-error">{{ errs.jumlah_kredit }}</div>
        </div>
        <div class="field">
          <label for="jw">Jangka Waktu (Bln.)</label>
          <input id="jw" type="number" min="1" max="600" step="1" v-model="term" />
          <div v-if="errs.jangka_waktu" class="field-error">{{ errs.jangka_waktu }}</div>
        </div>
        <div class="field">
          <label for="sb">Suku Bunga /thn (%)</label>
          <input id="sb" type="number" min="0" max="99.99" step="0.01" v-model="rate" />
          <div v-if="errs.suku_bunga" class="field-error">{{ errs.suku_bunga }}</div>
        </div>
        <div class="field">
          <label for="sa">Sistem Angsuran</label>
          <select id="sa" v-model="system">
            <option v-for="[val, label] in SYSTEMS" :key="val" :value="val">{{ label }}</option>
          </select>
          <div v-if="errs.sistem_angsuran" class="field-error">{{ errs.sistem_angsuran }}</div>
        </div>
        <div class="field">
          <label for="tr">Tgl. Realisasi</label>
          <DateInput id="tr" min="2000-01-01" max="2100-12-31" v-model="date" />
          <div v-if="errs.tanggal_realisasi" class="field-error">{{ errs.tanggal_realisasi }}</div>
        </div>
      </div>
      <div class="row">
        <div class="spacer"></div>
        <button class="primary" :disabled="busy">{{ busy ? 'Menghitung…' : 'HITUNG' }}</button>
      </div>
    </form>
  </div>

  <template v-if="result">
    <div class="panel" style="margin-top: 1rem">
      <h2>Ringkasan</h2>
      <div class="grid cols-3">
        <div v-if="result.angsuran_per_bulan !== null">
          <div class="muted">Angsuran/bulan</div>
          <strong>{{ formatRupiah(result.angsuran_per_bulan) }}</strong>
        </div>
        <div>
          <div class="muted">Total bunga</div>
          <strong>{{ formatRupiah(result.total_bunga) }}</strong>
        </div>
        <div>
          <div class="muted">Total pembayaran</div>
          <strong>{{ formatRupiah(result.total_pembayaran) }}</strong>
        </div>
      </div>
      <p v-if="result.sistem_angsuran === 'rc'" class="badge warn" style="margin-top: 0.5rem">
        Proyeksi bunga saja, pokok jatuh tempo.
      </p>
      <p v-else-if="result.angsuran_per_bulan === null" class="muted" style="margin-top: 0.5rem">
        Angsuran menurun (pokok tetap, bunga menurun).
      </p>
    </div>

    <table class="table" style="margin-top: 1rem">
      <thead>
        <tr>
          <th>No</th>
          <th>Tanggal</th>
          <th class="money">Pokok</th>
          <th class="money">Bunga</th>
          <th class="money">Total</th>
          <th class="money">Saldo</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="r in result.hasil" :key="r.no">
          <td>{{ r.no }}</td>
          <td>{{ formatDate(r.tanggal) }}</td>
          <td class="money">{{ formatRupiah(r.pokok) }}</td>
          <td class="money">{{ formatRupiah(r.bunga) }}</td>
          <td class="money">{{ formatRupiah(r.total) }}</td>
          <td class="money">{{ formatRupiah(r.saldo) }}</td>
        </tr>
      </tbody>
    </table>

    <div class="row" style="margin-top: 1rem">
      <div class="spacer"></div>
      <button v-if="canSave" :disabled="saveBusy" @click="save">
        {{ saveBusy ? 'Menyimpan…' : 'SIMPAN' }}
      </button>
      <button class="primary" :disabled="pdfBusy" @click="printPdf">
        {{ pdfBusy ? 'Menyiapkan…' : 'CETAK PDF' }}
      </button>
    </div>

    <div v-if="pdfUrl" class="panel preview" style="margin-top: 1rem">
      <div class="row">
        <strong>Pratinjau PDF</strong>
        <div class="spacer"></div>
        <a :href="pdfUrl" download="simulasi.pdf">Unduh</a>
      </div>
      <iframe title="Pratinjau simulasi PDF" :src="pdfUrl"></iframe>
    </div>
  </template>
</template>

<style scoped>
.preview iframe {
  display: block;
  width: 100%;
  height: 70vh;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  margin-top: 0.5rem;
  background: #fff;
}
</style>
