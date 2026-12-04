<script setup>
import { ref, computed, watch, onMounted } from 'vue';
import { api } from '../../lib/api.js';
import { route, navigate } from '../../lib/router.js';
import { can, isAdmin } from '../../lib/session.js';
import { showError, showToast } from '../../lib/toast.js';
import { formatRupiah, formatPercent, formatDate } from '../../lib/format.js';
import CreditApplicationForm from './CreditApplicationForm.vue';
import DeviationModal from './DeviationModal.vue';
import CollateralPanel from './CollateralPanel.vue';
import FinancialAnalysis from './FinancialAnalysis.vue';
import FiveCAnalysis from './FiveCAnalysis.vue';
import SlikPanel from './SlikPanel.vue';
import CreditCode from './CreditCode.vue';
import RelationPanel from './RelationPanel.vue';

const props = defineProps({ id: { type: String, default: '' } });

const STATUS_LABEL = {
  DRAFT: 'Draf',
  DIAJUKAN: 'Diajukan',
  PERSETUJUAN_KOMITE: 'Persetujuan Komite',
  REALISASI: 'Realisasi',
  DITOLAK: 'Ditolak',
  BATAL: 'Batal'
};
const TERMINAL = ['REALISASI', 'DITOLAK', 'BATAL'];
const TRANSITIONS = {
  DRAFT: ['BATAL'],
  DIAJUKAN: ['PERSETUJUAN_KOMITE', 'DITOLAK', 'BATAL'],
  PERSETUJUAN_KOMITE: ['REALISASI'],
  REALISASI: [],
  DITOLAK: [],
  BATAL: []
};

function targetRoles(t) {
  if (t === 'PERSETUJUAN_KOMITE' || t === 'REALISASI')
    return ['KEPALA_CABANG', 'KEPALA_WILAYAH', 'DIREKTUR_BISNIS', 'DIREKTUR_UTAMA', 'KOMITE'];
  if (t === 'DITOLAK' || t === 'BATAL') return ['AO'];
  return [];
}

function statusClass(s) {
  if (s === 'REALISASI') return 'ok';
  if (s === 'DITOLAK' || s === 'BATAL') return 'danger';
  if (s === 'DIAJUKAN') return 'warn';
  return '';
}

const p = ref(null);
const loading = ref(false);
const error = ref('');
const editing = ref(false);
const options = ref({});

function name(domain, code) {
  if (code === null || code === undefined || code === '') return '';
  const list = options.value[domain] || [];
  const hit = list.find((o) => o.kode === String(code));
  return hit ? hit.nama : String(code);
}

onMounted(() => {
  api
    .get('/ref/bootstrap')
    .then((r) => (options.value = r.opsi || {}))
    .catch(() => {});
});

const deviationModal = ref(false);
const deviationEdit = ref(null);

const statusOpen = ref(false);
const target = ref('');
const reason = ref('');
const busy = ref(false);

const isCreate = computed(() => props.id === 'baru');
const segs = computed(() => route.path.split('/').filter(Boolean));
const sub = computed(() => segs.value.slice(2).join('/'));
const subKey = computed(() => sub.value.split('/')[0] || '');

const transitions = computed(() =>
  p.value ? (TRANSITIONS[p.value.status] || []).filter((t) => can(targetRoles(t))) : []
);
const canWrite = computed(() => can(['AO', 'KEPALA_CABANG']));
const canEdit = computed(() => p.value && !TERMINAL.includes(p.value.status) && canWrite.value);
const canSubmit = computed(() => p.value && p.value.status === 'DRAFT' && canWrite.value);
const canDelete = computed(() => p.value && p.value.status === 'DRAFT' && isAdmin());

const subLinks = computed(() =>
  p.value
    ? [
        ['Agunan', `/permohonan/${props.id}/agunan`],
        ['Penjamin & Pendamping', `/permohonan/${props.id}/relasi`],
        ['Analisa Keuangan', `/permohonan/${props.id}/analisa-keuangan`],
        ['Analisa 5C', `/permohonan/${props.id}/analisa-5c`],
        ['SLIK', `/permohonan/${props.id}/slik`],
        ['Sandi Kredit', `/permohonan/${props.id}/sandi-kredit`],
        ['Foto Survei', `/debitur/${p.value.cif}/foto/survei?id_kredit=${props.id}`],
        ['Foto Realisasi', `/debitur/${p.value.cif}/foto/realisasi?id_kredit=${props.id}`]
      ]
    : []
);

async function load() {
  if (isCreate.value) return;
  loading.value = true;
  error.value = '';
  try {
    p.value = await api.get('/permohonan/' + encodeURIComponent(props.id));
  } catch (e) {
    p.value = null;
    error.value = e.message || 'Gagal memuat permohonan.';
    showError(e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.id,
  () => {
    editing.value = false;
    load();
  },
  { immediate: true }
);

async function submit() {
  if (!confirm('Ajukan permohonan ini ke komite?')) return;
  busy.value = true;
  try {
    await api.post('/permohonan/' + encodeURIComponent(props.id) + '/ajukan', {});
    showToast('Permohonan diajukan.');
    await load();
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

function openStatus() {
  target.value = transitions.value[0] || '';
  reason.value = '';
  statusOpen.value = true;
}

async function submitStatus() {
  if (!target.value) return;
  const body = { status: target.value };
  if (reason.value.trim()) body.alasan = reason.value.trim();
  busy.value = true;
  try {
    await api.post('/permohonan/' + encodeURIComponent(props.id) + '/status', body);
    showToast('Status diperbarui menjadi ' + (STATUS_LABEL[target.value] || target.value) + '.');
    statusOpen.value = false;
    await load();
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function deleteApplication() {
  if (!confirm('Hapus permohonan ' + p.value.id_kredit + '?')) return;
  busy.value = true;
  try {
    await api.del('/permohonan/' + encodeURIComponent(props.id));
    showToast('Permohonan dihapus.');
    navigate('/permohonan');
  } catch (e) {
    showError(e);
  } finally {
    busy.value = false;
  }
}

function addDeviation() {
  deviationEdit.value = null;
  deviationModal.value = true;
}
function editDeviation(d) {
  deviationEdit.value = d;
  deviationModal.value = true;
}
async function deleteDeviation(d) {
  if (!confirm('Hapus deviasi ini?')) return;
  try {
    await api.del('/deviasi/' + d.id);
    showToast('Deviasi dihapus.');
    await load();
  } catch (e) {
    showError(e);
  }
}
async function deviationSaved() {
  deviationModal.value = false;
  await load();
}

function needsReason() {
  return target.value === 'DITOLAK' || target.value === 'BATAL';
}
const disbursementComplete = computed(
  () => p.value && p.value.realisasi && p.value.jatuh_tempo && p.value.nomor_persetujuan_kredit
);
</script>

<template>
  <template v-if="isCreate">
    <div class="row" style="margin-bottom: 0.8rem">
      <h1>PERMOHONAN KREDIT BARU</h1>
      <div class="spacer"></div>
      <a data-link href="/permohonan">Kembali</a>
    </div>
    <CreditApplicationForm
      :on-done="(res) => navigate('/permohonan/' + (res?.id_kredit || ''))"
      :on-cancel="() => navigate('/permohonan')"
    />
  </template>
  <div v-else-if="loading && !p" class="panel"><p class="muted">Memuat…</p></div>
  <div v-else-if="error && !p" class="panel"><p class="muted">{{ error }}</p></div>
  <template v-else-if="p">
    <div class="row" style="margin-bottom: 0.6rem">
      <h1>DATA KREDIT #{{ p.id_kredit }}</h1>
      <span class="badge" :class="statusClass(p.status)">{{ STATUS_LABEL[p.status] || p.status }}</span>
      <div class="spacer"></div>
      <a data-link href="/permohonan">Daftar</a>
    </div>

    <nav class="subnav panel" aria-label="Modul kredit">
      <a data-link :href="`/permohonan/${id}`" :class="{ active: !sub }">Data Kredit</a>
      <a
        v-for="[label, href] in subLinks"
        :key="label"
        data-link
        :href="href"
        :class="{ active: subKey && href.includes('/' + subKey) }"
        >{{ label }}</a
      >
    </nav>

    <div v-if="subKey === 'agunan'" style="margin-top: 0.8rem"><CollateralPanel :credit-id="id" /></div>
    <div v-else-if="subKey === 'relasi'" style="margin-top: 0.8rem"><RelationPanel :cif="p.cif" :credit-id="id" /></div>
    <div v-else-if="subKey === 'analisa-keuangan'" style="margin-top: 0.8rem"><FinancialAnalysis :credit-id="id" /></div>
    <div v-else-if="subKey === 'analisa-5c'" style="margin-top: 0.8rem"><FiveCAnalysis :credit-id="id" /></div>
    <div v-else-if="subKey === 'slik'" style="margin-top: 0.8rem"><SlikPanel :credit-id="id" /></div>
    <div v-else-if="subKey === 'sandi-kredit'" style="margin-top: 0.8rem"><CreditCode :credit-id="id" /></div>
    <div v-else-if="editing" class="panel" style="margin-top: 0.8rem">
      <h2>Ubah Permohonan</h2>
      <CreditApplicationForm
        :initial="p"
        :on-done="() => { editing = false; load(); }"
        :on-cancel="() => (editing = false)"
      />
    </div>
    <template v-else>
      <div class="row" style="margin: 0.8rem 0; flex-wrap: wrap">
        <button v-if="canSubmit" class="primary" :disabled="busy" @click="submit">AJUKAN</button>
        <button v-if="transitions.length && !statusOpen" :disabled="busy" @click="openStatus">UBAH STATUS</button>
        <button v-if="canEdit" :disabled="busy" @click="editing = true">EDIT</button>
        <button v-if="canDelete" class="danger" :disabled="busy" @click="deleteApplication">HAPUS</button>
      </div>

      <div v-if="statusOpen" class="panel" style="margin-bottom: 0.8rem">
        <div class="grid cols-2">
          <div class="field">
            <label for="st-target">Status Tujuan</label>
            <select id="st-target" v-model="target">
              <option v-for="t in transitions" :key="t" :value="t">{{ STATUS_LABEL[t] || t }}</option>
            </select>
          </div>
          <div v-if="needsReason()" class="field">
            <label for="st-alasan">Alasan (wajib)</label>
            <input id="st-alasan" v-model="reason" />
          </div>
        </div>
        <p v-if="target === 'REALISASI' && !disbursementComplete" class="field-error">
          Isi Tanggal Realisasi, Nomor SP3K terlebih dahulu (jatuh tempo dihitung server) sebelum realisasi.
        </p>
        <div class="row">
          <button
            class="primary"
            :disabled="busy || !target || (needsReason() && !reason.trim()) || (target === 'REALISASI' && !disbursementComplete)"
            @click="submitStatus"
          >
            Simpan Status
          </button>
          <button :disabled="busy" @click="statusOpen = false">Batal</button>
        </div>
      </div>

      <div class="grid cols-3">
        <div class="panel">
          <h2>Pinjaman</h2>
          <table class="table">
            <tbody>
              <tr><td class="muted">Debitur</td><td><a data-link :href="`/debitur/${p.cif}`">{{ p.cif }}</a></td></tr>
              <tr><td class="muted">Kantor</td><td>{{ p.kode_kantor }}</td></tr>
              <tr><td class="muted">Tgl. Ajuan</td><td>{{ formatDate(p.tanggal_ajuan) }}</td></tr>
              <tr><td class="muted">Status Pinjaman</td><td>{{ name('status_pinjaman', p.status_pinjaman) }}</td></tr>
              <tr><td class="muted">Kredit ke</td><td>{{ p.kredit_ke }}</td></tr>
              <tr><td class="muted">Fasilitas ke</td><td>{{ p.fasilitas_ke }}</td></tr>
              <tr><td class="muted">Sistem Angsuran</td><td>{{ name('sistem_angsuran', p.sistem_angsuran) }}</td></tr>
              <tr><td class="muted">Nominal Ajuan</td><td class="money">{{ formatRupiah(p.nominal_ajuan) }}</td></tr>
              <tr><td class="muted">Tipe Kredit</td><td>{{ name('tipe_kredit', p.tipe_kredit) }}</td></tr>
              <tr><td class="muted">Harga Pertanggungan</td><td class="money">{{ formatRupiah(p.harga_pertanggungan) }}</td></tr>
              <tr><td class="muted">Jenis Penggunaan</td><td>{{ name('jenis_penggunaan', p.jenis_penggunaan) }}</td></tr>
              <tr><td class="muted">Tujuan Penggunaan</td><td>{{ p.tujuan_penggunaan }}</td></tr>
            </tbody>
          </table>
        </div>

        <div class="panel">
          <h2>Persetujuan</h2>
          <table class="table">
            <tbody>
              <tr><td class="muted">Plafon</td><td class="money">{{ formatRupiah(p.plafon) }}</td></tr>
              <tr><td class="muted">Jangka Waktu</td><td>{{ p.jangka_waktu }} bln</td></tr>
              <tr><td class="muted">Suku Bunga</td><td>{{ formatPercent(p.suku_bunga) }}</td></tr>
              <tr><td class="muted">Provisi</td><td>{{ formatPercent(p.provisi) }}</td></tr>
              <tr><td class="muted">Nominal Provisi</td><td class="money">{{ formatRupiah(p.nominal_provisi) }}</td></tr>
              <tr><td class="muted">Biaya Administrasi</td><td class="money">{{ formatRupiah(p.biaya_administrasi) }}</td></tr>
              <tr><td class="muted">Angsuran Bunga</td><td class="money">{{ formatRupiah(p.angsuran_bunga) }}</td></tr>
              <tr><td class="muted">Angsuran Pokok</td><td class="money">{{ formatRupiah(p.angsuran_pokok) }}</td></tr>
              <tr><td class="muted">Jumlah Angsuran</td><td class="money">{{ formatRupiah(p.jumlah_angsuran) }}</td></tr>
              <tr><td class="muted">Kewenangan</td><td>{{ name('kewenangan', p.kewenangan) }}</td></tr>
            </tbody>
          </table>
        </div>

        <div class="panel">
          <h2>Realisasi</h2>
          <table class="table">
            <tbody>
              <tr><td class="muted">Tgl. Realisasi</td><td>{{ formatDate(p.realisasi) }}</td></tr>
              <tr><td class="muted">Tgl. Jth. Tempo</td><td>{{ formatDate(p.jatuh_tempo) }}</td></tr>
              <tr><td class="muted">Account Officer</td><td>{{ p.ao }}</td></tr>
              <tr><td class="muted">Angsuran Via</td><td>{{ name('angsuran_via', p.angsuran_via) }}</td></tr>
              <tr><td class="muted">Nomor Rekening</td><td>{{ p.nomor_rekening || '' }}</td></tr>
              <tr><td class="muted">Kantor Dinas</td><td>{{ p.nomor_unit || '' }}</td></tr>
              <tr><td class="muted">Tanggal Pensiun</td><td>{{ formatDate(p.tanggal_pensiun) }}</td></tr>
              <tr><td class="muted">Kode Linkage</td><td>{{ name('kode_linkage', p.kode_linkage) }}</td></tr>
              <tr><td class="muted">Kode Obligor</td><td>{{ p.kode_obligor || '' }}</td></tr>
              <tr><td class="muted">Agunan (+LTV)</td><td>{{ name('agunan_ltv', p.agunan_ltv) }}</td></tr>
              <tr><td class="muted">Sumber Dana</td><td>{{ p.sumber_dana_pelunasan || '' }}</td></tr>
              <tr><td class="muted">Asuransi Jiwa</td><td>{{ p.asuransi_jiwa }}</td></tr>
              <tr><td class="muted">Pengadilan Negeri</td><td>{{ p.pengadilan_negeri || '' }}</td></tr>
              <tr><td class="muted">Nomor SP3K</td><td>{{ p.nomor_persetujuan_kredit || '' }}</td></tr>
              <tr><td class="muted">Tanggal SP3K</td><td>{{ formatDate(p.tanggal_persetujuan_kredit) }}</td></tr>
            </tbody>
          </table>
        </div>
      </div>

      <div class="panel" style="margin-top: 0.8rem">
        <div class="row" style="margin-bottom: 0.5rem">
          <h2>DEVIASI KEBIJAKAN</h2>
          <div class="spacer"></div>
          <button v-if="canWrite && !TERMINAL.includes(p.status)" @click="addDeviation">+ Tambah</button>
        </div>
        <table class="table">
          <thead>
            <tr>
              <th>Aksi</th>
              <th>Penyimpangan</th>
              <th>Ketentuan</th>
              <th>Dasar Pertimbangan</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="d in p.deviasi || []" :key="d.id">
              <td>
                <template v-if="canWrite && !TERMINAL.includes(p.status)">
                  <button @click="editDeviation(d)">Ubah</button>
                  <button class="danger" @click="deleteDeviation(d)">Hapus</button>
                </template>
              </td>
              <td>{{ d.penyimpangan }}</td>
              <td>{{ d.ketentuan }}</td>
              <td>{{ d.dasar_pertimbangan }}</td>
            </tr>
            <tr v-if="!(p.deviasi || []).length">
              <td colspan="4" class="muted">Tidak ada penyimpangan / deviasi kebijakan.</td>
            </tr>
          </tbody>
        </table>
      </div>

      <DeviationModal
        :open="deviationModal"
        :credit-id="p.id_kredit"
        :deviation="deviationEdit"
        :on-close="() => (deviationModal = false)"
        :on-saved="deviationSaved"
      />
    </template>
  </template>
</template>

<style scoped>
.subnav {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem 1rem;
  padding: 0.6rem 0.8rem;
}
.subnav a {
  text-decoration: none;
  font-size: 0.88rem;
  padding: 0.2rem 0.4rem;
  border-radius: var(--radius);
}
.subnav a.active {
  background: #e8eef6;
  color: var(--primary);
  font-weight: 600;
}
</style>
