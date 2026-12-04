<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { formatRupiah } from '../../lib/format.js';

const debtorQuery = ref('');
const debtorHits = ref([]);
const debtor = ref(null);
const creditList = ref([]);
const creditId = ref('');
const catalog = ref([]);
const kind = ref('');
const code = ref('');
const checked = ref({});
const switches = ref({});
const loadingCatalog = ref(true);
const busy = ref(false);
const pdfUrl = ref(null);

let searchTimer = null;

const activeKind = computed(() => catalog.value.find((j) => j.jenis === kind.value) || null);
const report = computed(() => activeKind.value?.laporan.find((l) => String(l.kode) === code.value) || null);
const breakPoints = computed(() => (report.value?.page_breaks || []).filter((p) => p.kind === 'page_break'));
const settings = computed(() => (report.value?.page_breaks || []).filter((p) => p.kind === 'setting'));
const templateEmpty = computed(() => !!report.value && report.value.template_key === null);

onMounted(async () => {
  try {
    const r = await api.get('/laporan/catalog');
    catalog.value = r.jenis || [];
  } catch (e) {
    showError(e);
  } finally {
    loadingCatalog.value = false;
  }
});

onUnmounted(() => {
  clearTimeout(searchTimer);
  revokePdf();
});

function onDebtorInput(e) {
  debtorQuery.value = e.target.value;
  debtorHits.value = [];
  if (debtor.value && debtorQuery.value.trim() !== debtor.value.text) resetCascade();
  clearTimeout(searchTimer);
  const q = debtorQuery.value.trim();
  if (q.length < 2) return;
  searchTimer = setTimeout(searchDebtors, 300);
}

async function searchDebtors() {
  try {
    const r = await api.get('/debitur' + qs({ format: 'select2', q: debtorQuery.value.trim() }));
    debtorHits.value = Array.isArray(r) ? r : [];
  } catch (e) {
    showError(e);
  }
}

function resetCascade() {
  debtor.value = null;
  creditId.value = '';
  kind.value = '';
  code.value = '';
  checked.value = {};
  switches.value = {};
  creditList.value = [];
  revokePdf();
}

async function selectDebtor(e) {
  const id = e.target.value;
  const item = debtorHits.value.find((d) => d.id === id);
  const chosen = item || null;
  resetCascade();
  debtor.value = chosen;
  debtorHits.value = [];
  debtorQuery.value = chosen ? chosen.text : '';
  if (!debtor.value) return;
  try {
    const r = await api.get('/permohonan' + qs({ id_debitur: debtor.value.id, per_page: 200 }));
    creditList.value = r.items || [];
  } catch (e) {
    showError(e);
  }
}

function selectCredit(e) {
  creditId.value = e.target.value;
  revokePdf();
}

function selectKind(e) {
  kind.value = e.target.value;
  code.value = '';
  checked.value = {};
  switches.value = {};
  revokePdf();
}

function selectReport(e) {
  code.value = e.target.value;
  checked.value = {};
  switches.value = {};
  const l = activeKind.value?.laporan.find((x) => String(x.kode) === code.value);
  for (const p of l?.page_breaks || []) {
    if (p.kind === 'page_break') checked.value[p.field] = true;
  }
  revokePdf();
}

async function printReport() {
  let msg = '';
  if (!debtor.value) msg = 'ID Debitur wajib diisi.';
  else if (!creditId.value) msg = 'ID Kredit wajib diisi.';
  else if (!kind.value) msg = 'Jenis laporan wajib diisi.';
  else if (!code.value) msg = 'Nama laporan wajib diisi.';
  if (msg) {
    showToast(msg, 'error');
    return;
  }
  const pageBreaks = [
    ...breakPoints.value.filter((p) => checked.value[p.field]).map((p) => p.field),
    ...settings.value.filter((p) => switches.value[p.field]).map((p) => p.field)
  ];
  busy.value = true;
  try {
    const res = await api.raw('/laporan/render', {
      method: 'POST',
      body: {
        jenis: kind.value,
        nama_laporan: code.value,
        id_debitur: debtor.value.id,
        id_kredit: creditId.value,
        page_breaks: pageBreaks
      }
    });
    const blob = await res.blob();
    revokePdf();
    pdfUrl.value = URL.createObjectURL(blob);
  } catch (e) {
    if (e.status === 409) showToast('Template laporan belum tersedia.', 'error');
    else showError(e);
  } finally {
    busy.value = false;
  }
}

function revokePdf() {
  if (pdfUrl.value) {
    URL.revokeObjectURL(pdfUrl.value);
    pdfUrl.value = null;
  }
}
</script>

<template>
  <div class="panel">
    <h1>Cetak Laporan</h1>

    <div class="grid cols-2">
      <div class="field">
        <label for="cari-debitur">Debitur</label>
        <input
          id="cari-debitur"
          type="text"
          placeholder="Cari nama atau CIF (min. 2 huruf)…"
          autocomplete="off"
          :value="debtorQuery"
          @input="onDebtorInput"
        />
        <select v-if="debtorHits.length" aria-label="Hasil pencarian debitur" @change="selectDebtor">
          <option value="">-- Pilih Debitur --</option>
          <option v-for="d in debtorHits" :key="d.id" :value="d.id">{{ d.text }}</option>
        </select>
        <div v-if="debtor" class="muted" style="margin-top: 0.25rem">Terpilih: {{ debtor.text }}</div>
      </div>

      <div class="field">
        <label for="pilih-kredit">Pinjaman</label>
        <select id="pilih-kredit" :value="creditId" :disabled="!debtor" @change="selectCredit">
          <option value="">-- Pilih Pinjaman --</option>
          <option v-for="k in creditList" :key="k.id_kredit" :value="k.id_kredit">
            {{ k.id_kredit }} — {{ formatRupiah(k.plafon) }}
          </option>
        </select>
        <div v-if="debtor && !creditList.length" class="muted" style="margin-top: 0.25rem">
          Debitur ini belum punya pinjaman.
        </div>
      </div>

      <div class="field">
        <label for="pilih-jenis">Jenis Laporan</label>
        <select id="pilih-jenis" :value="kind" :disabled="!creditId || loadingCatalog" @change="selectKind">
          <option value="">-- Jenis Laporan --</option>
          <option v-for="j in catalog" :key="j.jenis" :value="j.jenis">{{ j.nama }}</option>
        </select>
      </div>

      <div class="field">
        <label for="pilih-nama">Nama Laporan</label>
        <select id="pilih-nama" :value="code" :disabled="!kind" @change="selectReport">
          <option value="">-- Nama Laporan --</option>
          <option v-for="l in activeKind?.laporan ?? []" :key="l.kode" :value="String(l.kode)">{{ l.nama }}</option>
        </select>
        <div v-if="templateEmpty" class="muted" style="margin-top: 0.25rem">Template laporan belum tersedia.</div>
      </div>
    </div>

    <template v-if="report">
      <div v-if="settings.length" class="field">
        <div class="group-label">Pengaturan</div>
        <label v-for="p in settings" :key="p.field" class="switch">
          <input type="checkbox" v-model="switches[p.field]" />
          {{ p.label }}
        </label>
      </div>
      <div v-if="breakPoints.length" class="field">
        <div class="group-label">Page Break</div>
        <div class="checks">
          <label v-for="p in breakPoints" :key="p.field" class="switch">
            <input type="checkbox" v-model="checked[p.field]" />
            {{ p.label }}
          </label>
        </div>
      </div>
    </template>

    <div class="row">
      <div class="spacer"></div>
      <button
        class="primary"
        :disabled="busy || templateEmpty"
        :title="templateEmpty ? 'template belum tersedia' : ''"
        @click="printReport"
      >
        {{ busy ? 'Menyiapkan…' : 'CETAK' }}
      </button>
    </div>
  </div>

  <div v-if="pdfUrl" class="panel" style="margin-top: 1rem">
    <div class="row">
      <strong>Pratinjau PDF</strong>
      <div class="spacer"></div>
      <a :href="pdfUrl" download="laporan.pdf">Unduh</a>
    </div>
    <iframe class="pdf-frame" title="Pratinjau laporan PDF" :src="pdfUrl"></iframe>
    <p class="muted mobile-hint">Pratinjau tidak tersedia di layar kecil. Gunakan tautan Unduh di atas.</p>
  </div>
</template>

<style scoped>
.group-label { font-size: 0.8rem; color: var(--muted); margin-bottom: 0.15rem; }
.checks { display: flex; flex-wrap: wrap; gap: 0.4rem 1.2rem; }
.switch { display: flex; align-items: center; gap: 0.35rem; color: var(--text); font-size: 0.88rem; }
.switch input { width: auto; }
.pdf-frame {
  display: block;
  width: 100%;
  height: 75vh;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  margin-top: 0.5rem;
  background: #fff;
}
.mobile-hint { display: none; }
@media (max-width: 640px) {
  .pdf-frame { display: none; }
  .mobile-hint { display: block; }
}
</style>
