<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { can } from '../../lib/session.js';
import { formatRupiah, formatPercent } from '../../lib/format.js';
import { showError, showToast } from '../../lib/toast.js';
import MoneyInput from '../../components/MoneyInput.vue';
import BalanceSheetPanel from './BalanceSheetPanel.vue';
import IncomeStatementGroup from './IncomeStatementGroup.vue';

const props = defineProps({ creditId: { type: String, default: '' } });

const KIND_FALLBACK = [
  { kode: '1', nama: 'Usaha (Total Plafond > 100 juta)' },
  { kode: '2', nama: 'Potong Gaji' },
  { kode: '3', nama: 'Back to Back' },
  { kode: '4', nama: 'Usaha (Total Plafond ≤ 100 juta)' }
];
const PERIOD_FALLBACK = [{ kode: '1', nama: 'Laporan Keuangan (Terbaru)' }];
const GROUPS = [
  { kind: 'PENDAPATAN', group: 'USAHA', title: 'Pendapatan Usaha' },
  { kind: 'PENDAPATAN', group: 'LAINNYA', title: 'Pendapatan Lainnya' },
  { kind: 'BIAYA', group: 'USAHA', title: 'Biaya Usaha' },
  { kind: 'BIAYA', group: 'RUMAH_TANGGA', title: 'Biaya Rumah Tangga' }
];

function emptyForm() {
  return {
    aktiva_kas: 0,
    aktiva_simpanan_di_bank: 0,
    aktiva_piutang: 0,
    aktiva_persediaan: 0,
    aktiva_lainnya: 0,
    aktiva_aset_tetap: 0,
    aktiva_aset_tetap_penyusutan: 0,
    pasiva_hutang_usaha: 0,
    pasiva_hutang_bank: 0,
    pasiva_modal: 0,
    pasiva_rugi_laba_tahun_sebelumnya: 0
  };
}

const loading = ref(true);
const busy = ref(false);
const loadError = ref('');
const cif = ref('');
const kind = ref('1');
const period = ref('1');
const year = ref(null);
const kindOptions = ref(KIND_FALLBACK);
const periodOptions = ref(PERIOD_FALLBACK);
const analysis = ref(null);
const capacity = ref(null);
const installment = ref(null);
const tax = ref(0);
const n = ref(emptyForm());
const balanceSheetMessage = ref('');
const itemBeingEdited = ref(null);
const itemBeingAdded = ref(null);

const editable = computed(() => can(['ADMIN', 'ANALIS']) && analysis.value !== null && analysis.value.status !== 'FINAL');
const num = (v) => (v === null || v === undefined || v === '' ? 0 : Number(v));

let balanceSheetTimer = null;

function applyAnalysis(data) {
  analysis.value = data;
  capacity.value = data.repayment_capacity ?? null;
  installment.value = capacity.value?.total_angsuran_bulanan ?? null;
  tax.value = data.laba_rugi?.pajak ?? 0;
  kind.value = data.jenis_repayment || kind.value;
  period.value = data.periode_laporan || period.value;
  year.value = data.tahun ?? null;
  const balanceSheetData = data.neraca;
  n.value = balanceSheetData
    ? {
        aktiva_kas: balanceSheetData.aktiva.kas,
        aktiva_simpanan_di_bank: balanceSheetData.aktiva.simpanan_di_bank,
        aktiva_piutang: balanceSheetData.aktiva.piutang,
        aktiva_persediaan: balanceSheetData.aktiva.persediaan,
        aktiva_lainnya: balanceSheetData.aktiva.lainnya,
        aktiva_aset_tetap: balanceSheetData.aktiva.aset_tetap,
        aktiva_aset_tetap_penyusutan: balanceSheetData.aktiva.penyusutan,
        pasiva_hutang_usaha: balanceSheetData.pasiva.hutang_usaha,
        pasiva_hutang_bank: balanceSheetData.pasiva.hutang_bank,
        pasiva_modal: balanceSheetData.pasiva.modal,
        pasiva_rugi_laba_tahun_sebelumnya: balanceSheetData.pasiva.rugi_laba_tahun_sebelumnya
      }
    : emptyForm();
}

function clearAnalysis() {
  analysis.value = null;
  capacity.value = null;
  installment.value = null;
  tax.value = 0;
  n.value = emptyForm();
  itemBeingAdded.value = null;
  itemBeingEdited.value = null;
}

async function loadOptions() {
  try {
    const [j, p] = await Promise.all([
      api.get('/ref/opsi/jenis_repayment'),
      api.get('/ref/opsi/periode_laporan')
    ]);
    if (j?.items?.length) kindOptions.value = j.items;
    if (p?.items?.length) periodOptions.value = p.items;
  } catch {
  }
}

async function loadAnalysis() {
  if (!cif.value) return;
  try {
    const d = await api.get(
      `/analisa-keuangan/by-debitur/${cif.value}${qs({ jenis_repayment: kind.value, periode_laporan: period.value })}`
    );
    applyAnalysis(d);
  } catch (e) {
    if (e.status === 404) clearAnalysis();
    else showError(e);
  }
}

onMounted(async () => {
  try {
    const applicationResponse = await api.get(`/permohonan/${encodeURIComponent(props.creditId)}`);
    cif.value = applicationResponse.cif;
    await Promise.all([loadOptions(), loadAnalysis()]);
  } catch (e) {
    loadError.value = e?.message || 'Gagal memuat data permohonan.';
    showError(e);
  } finally {
    loading.value = false;
  }
});

onUnmounted(() => clearTimeout(balanceSheetTimer));

async function createAnalysis() {
  if (busy.value) return;
  busy.value = true;
  try {
    const d = await api.post('/analisa-keuangan', {
      id_debitur: cif.value,
      jenis_repayment: kind.value,
      periode_laporan: period.value,
      id_kredit: props.creditId,
      tahun: year.value ? Number(year.value) : null
    });
    applyAnalysis(d);
    showToast('Analisa keuangan dibuat.');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

function balanceSheetBody() {
  const v = n.value;
  return {
    aktiva_kas: num(v.aktiva_kas),
    aktiva_simpanan_di_bank: num(v.aktiva_simpanan_di_bank),
    aktiva_piutang: num(v.aktiva_piutang),
    aktiva_persediaan: num(v.aktiva_persediaan),
    aktiva_lainnya: num(v.aktiva_lainnya),
    aktiva_aset_tetap: num(v.aktiva_aset_tetap),
    aktiva_aset_tetap_penyusutan: num(v.aktiva_aset_tetap_penyusutan),
    pasiva_hutang_usaha: num(v.pasiva_hutang_usaha),
    pasiva_hutang_bank: num(v.pasiva_hutang_bank),
    pasiva_modal: num(v.pasiva_modal),
    pasiva_rugi_laba_tahun_sebelumnya: num(v.pasiva_rugi_laba_tahun_sebelumnya)
  };
}

function scheduleBalanceSheet() {
  if (!editable.value) return;
  balanceSheetMessage.value = 'Menyimpan…';
  clearTimeout(balanceSheetTimer);
  balanceSheetTimer = setTimeout(saveBalanceSheet, 800);
}

async function saveBalanceSheet() {
  if (!analysis.value) return;
  try {
    const resp = await api.put(`/analisa-keuangan/${analysis.value.id}/neraca`, balanceSheetBody());
    analysis.value.neraca = resp;
    balanceSheetMessage.value = 'Tersimpan';
  } catch (e) {
    balanceSheetMessage.value = '';
    showError(e);
  }
}

async function refreshAnalysis() {
  if (!analysis.value) return;
  const d = await api.get(`/analisa-keuangan/${analysis.value.id}`);
  analysis.value = d;
  capacity.value = d.repayment_capacity ?? capacity.value;
  tax.value = d.laba_rugi.pajak;
}

async function saveTax() {
  if (!analysis.value || busy.value) return;
  busy.value = true;
  try {
    await api.put(`/analisa-keuangan/${analysis.value.id}/laba-rugi`, { pajak: num(tax.value) });
    await refreshAnalysis();
    showToast('Pajak disimpan.');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

function openAdd(kindArg, groupArg) {
  itemBeingEdited.value = null;
  itemBeingAdded.value = { jenis: kindArg, kelompok: groupArg, coa1: '', keterangan: '', nominal: null };
}

async function addItem() {
  if (!analysis.value || !itemBeingAdded.value || busy.value) return;
  busy.value = true;
  try {
    const a = itemBeingAdded.value;
    await api.post(`/analisa-keuangan/${analysis.value.id}/laba-rugi/item`, {
      jenis: a.jenis,
      kelompok: a.kelompok,
      coa1: a.coa1.trim(),
      keterangan: a.keterangan.trim(),
      nominal: num(a.nominal)
    });
    itemBeingAdded.value = null;
    await refreshAnalysis();
    showToast('Item ditambahkan.');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

function openEdit(it) {
  itemBeingAdded.value = null;
  itemBeingEdited.value = { id: it.id, coa1: it.coa1, keterangan: it.keterangan, nominal: it.nominal };
}

async function saveEdit() {
  if (!analysis.value || !itemBeingEdited.value || busy.value) return;
  busy.value = true;
  try {
    const e = itemBeingEdited.value;
    await api.patch(`/analisa-keuangan/${analysis.value.id}/laba-rugi/item/${e.id}`, {
      coa1: e.coa1.trim(),
      keterangan: e.keterangan.trim(),
      nominal: num(e.nominal)
    });
    itemBeingEdited.value = null;
    await refreshAnalysis();
    showToast('Item diperbarui.');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function deleteItem(it) {
  if (!analysis.value || busy.value) return;
  if (!confirm('Hapus item ini?')) return;
  busy.value = true;
  try {
    await api.del(`/analisa-keuangan/${analysis.value.id}/laba-rugi/item/${it.id}`);
    await refreshAnalysis();
    showToast('Item dihapus.');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function computeCapacity() {
  if (!analysis.value) return;
  try {
    capacity.value = await api.get(
      `/analisa-keuangan/${analysis.value.id}/repayment-capacity${qs({ angsuran_bulanan: installment.value })}`
    );
    analysis.value.repayment_capacity = capacity.value;
  } catch (e) {
    showError(e);
  }
}

async function changeStatus(status) {
  if (!analysis.value) return;
  if (status === 'FINAL' && !confirm('Finalisasi analisa? Data tidak dapat diubah sampai dikembalikan ke DRAFT.')) return;
  try {
    await api.put(`/analisa-keuangan/${analysis.value.id}/status`, { status });
    await refreshAnalysis();
    showToast(status === 'FINAL' ? 'Analisa difinalisasi.' : 'Analisa dikembalikan ke DRAFT.');
  } catch (e) {
    showError(e);
  }
}

function itemsFor(kindArg, groupArg) {
  return (analysis.value?.laba_rugi.items || []).filter((i) => i.jenis === kindArg && i.kelompok === groupArg);
}
</script>

<template>
  <div v-if="loading" class="panel"><p class="muted">Memuat…</p></div>
  <div v-else-if="loadError" class="panel"><p class="field-error">{{ loadError }}</p></div>
  <template v-else>
    <div class="row">
      <h1>Analisa Keuangan</h1>
      <template v-if="analysis">
        <span class="badge" :class="analysis.status === 'FINAL' ? 'ok' : 'warn'">{{ analysis.status }}</span>
        <span class="muted">{{ analysis.nama_debitur }} · {{ analysis.cif }}</span>
      </template>
      <div class="spacer"></div>
      <template v-if="analysis && can(['ADMIN', 'ANALIS'])">
        <button v-if="analysis.status === 'FINAL'" @click="changeStatus('DRAFT')">Kembalikan ke DRAFT</button>
        <button v-else class="primary" @click="changeStatus('FINAL')">Finalisasi</button>
      </template>
    </div>

    <div v-if="!analysis" class="panel">
      <h2>Buat Analisa</h2>
      <p class="muted">Belum ada analisa keuangan untuk debitur ini pada jenis/periode terpilih.</p>
      <div class="grid cols-3">
        <div class="field">
          <label for="c-jenis">Jenis Repayment</label>
          <select id="c-jenis" v-model="kind" @change="loadAnalysis">
            <option v-for="o in kindOptions" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="c-periode">Periode Laporan</label>
          <select id="c-periode" v-model="period" @change="loadAnalysis">
            <option v-for="o in periodOptions" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="c-tahun">Tahun</label>
          <input id="c-tahun" type="number" min="2000" max="2100" v-model="year" />
        </div>
      </div>
      <button class="primary" :disabled="busy || !can(['ADMIN', 'ANALIS'])" @click="createAnalysis">Buat Analisa</button>
    </div>

    <template v-else>
      <div class="grid cols-2">
        <div class="field">
          <label for="h-jenis">Jenis Repayment</label>
          <select id="h-jenis" v-model="kind" :disabled="busy" @change="loadAnalysis">
            <option v-for="o in kindOptions" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="h-periode">Periode Laporan</label>
          <select id="h-periode" v-model="period" :disabled="busy" @change="loadAnalysis">
            <option v-for="o in periodOptions" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
      </div>

      <div v-if="analysis.neraca && Number(analysis.neraca.selisih) !== 0" class="panel">
        <p class="field-error">
          {{ analysis.neraca.warning || `Neraca tidak seimbang: selisih ${formatRupiah(analysis.neraca.selisih)}.` }}
        </p>
      </div>

      <div @input="jadwalNeraca">
        <div class="row">
          <h2>Neraca</h2>
          <span v-if="balanceSheetMessage" class="muted">{{ balanceSheetMessage }}</span>
        </div>
        <BalanceSheetPanel :n="n" :editable="editable" :balance-sheet="analysis.neraca" />
      </div>

      <h2>Laba Rugi</h2>
      <div class="panel">
        <div class="grid cols-4">
          <div><span class="lbl">Pendapatan Usaha</span><div class="money">{{ formatRupiah(analysis.laba_rugi.pendapatan_usaha) }}</div></div>
          <div><span class="lbl">Pendapatan Lainnya</span><div class="money">{{ formatRupiah(analysis.laba_rugi.pendapatan_lainnya) }}</div></div>
          <div><span class="lbl">Total Pendapatan</span><div class="money">{{ formatRupiah(analysis.laba_rugi.pendapatan_total) }}</div></div>
          <div><span class="lbl">Laba Kotor</span><div class="money">{{ formatRupiah(analysis.laba_rugi.laba_kotor) }}</div></div>
          <div><span class="lbl">Biaya Usaha</span><div class="money">{{ formatRupiah(analysis.laba_rugi.biaya_usaha) }}</div></div>
          <div><span class="lbl">Biaya Rumah Tangga</span><div class="money">{{ formatRupiah(analysis.laba_rugi.biaya_rumah_tangga) }}</div></div>
          <div><span class="lbl">Total Biaya</span><div class="money">{{ formatRupiah(analysis.laba_rugi.biaya_total) }}</div></div>
          <div><span class="lbl">Laba Bersih</span><div class="money"><strong>{{ formatRupiah(analysis.laba_rugi.laba_bersih) }}</strong></div></div>
        </div>
        <div class="row">
          <div class="field" style="max-width: 240px; margin-bottom: 0">
            <label for="pajak">Pajak</label>
            <MoneyInput id="pajak" v-model="tax" :disabled="!editable" />
          </div>
          <button v-if="editable" class="primary" :disabled="busy" @click="saveTax">Simpan Pajak</button>
        </div>
      </div>

      <div class="grid cols-2">
        <div>
          <IncomeStatementGroup
            v-for="g in GROUPS.slice(0, 2)"
            :key="g.kind + g.group"
            :g="g"
            :items="itemsFor(g.kind, g.group)"
            :editable="editable"
            :busy="busy"
            :item-being-edited="itemBeingEdited"
            :item-being-added="itemBeingAdded"
            :on-add="openAdd"
            :on-edit="openEdit"
            :on-delete="deleteItem"
            :on-save-edit="saveEdit"
            :on-cancel-edit="() => (itemBeingEdited = null)"
            :on-save-add="addItem"
            :on-cancel-add="() => (itemBeingAdded = null)"
          />
        </div>
        <div>
          <IncomeStatementGroup
            v-for="g in GROUPS.slice(2)"
            :key="g.kind + g.group"
            :g="g"
            :items="itemsFor(g.kind, g.group)"
            :editable="editable"
            :busy="busy"
            :item-being-edited="itemBeingEdited"
            :item-being-added="itemBeingAdded"
            :on-add="openAdd"
            :on-edit="openEdit"
            :on-delete="deleteItem"
            :on-save-edit="saveEdit"
            :on-cancel-edit="() => (itemBeingEdited = null)"
            :on-save-add="addItem"
            :on-cancel-add="() => (itemBeingAdded = null)"
          />
        </div>
      </div>

      <h2>Repayment Capacity</h2>
      <div class="panel">
        <div class="row">
          <div class="field" style="max-width: 240px; margin-bottom: 0">
            <label for="angsuran">Angsuran Bulanan</label>
            <MoneyInput id="angsuran" v-model="installment" placeholder="Angsuran bulanan" />
          </div>
          <button class="primary" @click="computeCapacity">Hitung</button>
        </div>
        <div v-if="capacity" class="grid cols-4" style="margin-top: 0.75rem">
          <div><span class="lbl">Laba Bersih</span><div class="money">{{ formatRupiah(capacity.laba_bersih) }}</div></div>
          <div><span class="lbl">Penyusutan</span><div class="money">{{ formatRupiah(capacity.penyusutan) }}</div></div>
          <div><span class="lbl">Kapasitas Tahunan</span><div class="money">{{ formatRupiah(capacity.kapasitas_tahunan) }}</div></div>
          <div><span class="lbl">Angsuran Tahunan</span><div class="money">{{ formatRupiah(capacity.angsuran_tahunan) }}</div></div>
          <div><span class="lbl">Rasio</span><div class="money">{{ capacity.rasio === null ? '—' : formatPercent(Number(capacity.rasio) * 100) }}</div></div>
          <div>
            <span class="lbl">Status</span>
            <span class="badge" :class="capacity.status === 'MEMADAI' ? 'ok' : 'danger'">{{ capacity.status }}</span>
          </div>
        </div>
        <p v-else class="muted" style="margin-top: 0.75rem">Belum dihitung.</p>
      </div>
    </template>
  </template>
</template>

<style scoped>
.lbl { display: block; font-size: 0.8rem; color: var(--muted); margin-bottom: 0.15rem; }
</style>
