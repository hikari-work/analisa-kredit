<script setup>
import { ref, reactive, computed, watch, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can } from '../../lib/session.js';
import { formatRupiah } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';

const props = defineProps({ creditId: { type: String, default: '' } });

const OWNERSHIP_STATUSES = ['DEBITUR', 'PENDAMPING', 'PENJAMIN', 'PEMILIK_PENGURUS'];
const SYSTEMS = ['ANUITAS', 'BT', 'EFEKTIF', 'FLAT', 'RC'];
const QUALITIES = ['LANCAR', 'DPK', 'KURANG_LANCAR', 'DIRAGUKAN', 'MACET'];
const USAGES = [
  ['MODAL_KERJA', 'Modal Kerja'],
  ['INVESTASI', 'Investasi'],
  ['KONSUMSI_KENDARAAN', 'Konsumsi Kendaraan'],
  ['KONSUMSI_LAINNYA', 'Konsumsi Lainnya']
];
const APPLICATION_STATUSES = ['TETAP_JALAN', 'DIGABUNG', 'DILUNASI', 'TAKE_OVER'];
const NPL = ['KURANG_LANCAR', 'DIRAGUKAN', 'MACET'];
const PER_PAGE = 25;

const canEdit = computed(() => can(['AO', 'ANALIS']));

const summary = ref(null);
const items = ref([]);
const total = ref(0);
const page = ref(1);
const loading = ref(true);

const editing = ref(null);
const errs = ref({});
const busy = ref(false);

const ljkOptions = ref([]);
const ljkQuery = ref('');
let timer = null;

const nplRequired = computed(() => editing.value !== null && NPL.includes(editing.value.kualitas));
const totalPages = computed(() => Math.max(1, Math.ceil(total.value / PER_PAGE)));

watch([() => props.creditId, page], () => {
  if (props.creditId) load();
}, { immediate: true });

onUnmounted(() => clearTimeout(timer));

async function load() {
  loading.value = true;
  try {
    const [l, r] = await Promise.all([
      api.get('/slik' + qs({ id_kredit: props.creditId, page: page.value, per_page: PER_PAGE })),
      api.get('/slik/ringkasan' + qs({ id_kredit: props.creditId }))
    ]);
    items.value = l.items || [];
    total.value = l.total;
    summary.value = r;
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

function searchLjk(v) {
  ljkQuery.value = v;
  clearTimeout(timer);
  timer = setTimeout(async () => {
    try {
      const r = await api.get('/ref/ljk' + qs({ q: v }));
      ljkOptions.value = r.items || [];
    } catch {
      ljkOptions.value = [];
    }
  }, 200);
}

function emptyForm() {
  return {
    status_milik: '',
    nama_pemilik: '',
    kode_ljk: '',
    nomor_pinjaman: '',
    sistem_angsuran: '',
    jangka_waktu: '',
    kualitas: '',
    jenis_penggunaan: '',
    plafon: null,
    bakidebet: null,
    tunggakan_bunga: null,
    tunggakan_pokok: null,
    total_angsuran: null,
    status_permohonan: '',
    digabung: false,
    keterangan: ''
  };
}

function add() {
  errs.value = {};
  searchLjk('');
  editing.value = emptyForm();
}

function editRow(row) {
  errs.value = {};
  searchLjk('');
  editing.value = {
    id: row.id,
    status_milik: row.status_milik,
    nama_pemilik: row.nama_pemilik,
    kode_ljk: row.kode_ljk,
    nomor_pinjaman: row.nomor_pinjaman ?? '',
    sistem_angsuran: row.sistem_angsuran ?? '',
    jangka_waktu: row.jangka_waktu == null ? '' : String(row.jangka_waktu),
    kualitas: row.kualitas,
    jenis_penggunaan: row.jenis_penggunaan ?? '',
    plafon: row.plafon,
    bakidebet: row.bakidebet,
    tunggakan_bunga: row.tunggakan_bunga,
    tunggakan_pokok: row.tunggakan_pokok,
    total_angsuran: row.total_angsuran,
    status_permohonan: row.status_permohonan,
    digabung: row.digabung,
    keterangan: row.keterangan ?? ''
  };
}

function body() {
  const e = editing.value;
  return {
    status_milik: e.status_milik,
    nama_pemilik: e.nama_pemilik,
    kode_ljk: e.kode_ljk,
    nomor_pinjaman: e.nomor_pinjaman || null,
    sistem_angsuran: e.sistem_angsuran || null,
    jangka_waktu: e.jangka_waktu === '' ? null : Number(e.jangka_waktu),
    kualitas: e.kualitas,
    jenis_penggunaan: e.jenis_penggunaan || null,
    plafon: e.plafon ?? 0,
    bakidebet: e.bakidebet ?? 0,
    tunggakan_bunga: e.tunggakan_bunga ?? 0,
    tunggakan_pokok: e.tunggakan_pokok ?? 0,
    total_angsuran: e.total_angsuran ?? 0,
    status_permohonan: e.status_permohonan,
    digabung: e.digabung,
    keterangan: e.keterangan || null
  };
}

async function save(ev) {
  ev.preventDefault();
  errs.value = {};
  if (nplRequired.value && !editing.value.keterangan.trim()) {
    errs.value = { keterangan: 'Wajib diisi untuk Kurang Lancar/Diragukan/Macet' };
    return;
  }
  busy.value = true;
  try {
    if (editing.value.id) await api.put(`/slik/${editing.value.id}`, body());
    else await api.post('/slik', { id_kredit: props.creditId, ...body() });
    showToast('Data SLIK disimpan');
    editing.value = null;
    load();
  } catch (e) {
    if (e.fields) errs.value = e.fields;
    showError(e);
  } finally {
    busy.value = false;
  }
}

async function deleteRow(row) {
  if (!confirm(`Hapus fasilitas ${row.nama_pemilik}?`)) return;
  try {
    await api.del(`/slik/${row.id}`);
    showToast('Data SLIK dihapus');
    if (items.value.length === 1 && page.value > 1) page.value = page.value - 1;
    else load();
  } catch (e) {
    showError(e);
  }
}

function qualityBadge(k) {
  if (k === 'MACET') return 'badge danger';
  if (k === 'KURANG_LANCAR' || k === 'DIRAGUKAN') return 'badge warn';
  return 'badge ok';
}

function totalArrears(row) {
  return Number(row.tunggakan_bunga) + Number(row.tunggakan_pokok);
}
</script>

<template>
  <div class="panel">
    <div class="row">
      <h2>SLIK — Daftar pinjaman masih aktif</h2>
      <span class="spacer"></span>
      <button v-if="canEdit && !editing" class="primary" @click="add">Tambah</button>
    </div>

    <div v-if="summary" class="grid cols-4" style="margin: 0.75rem 0">
      <div><div class="muted sum-label">Jumlah fasilitas</div><strong>{{ summary.jumlah_fasilitas }}</strong></div>
      <div><div class="muted sum-label">Total plafon</div><strong class="money">{{ formatRupiah(summary.total_plafon) }}</strong></div>
      <div><div class="muted sum-label">Total bakidebet</div><strong class="money">{{ formatRupiah(summary.total_bakidebet) }}</strong></div>
      <div><div class="muted sum-label">Total tunggakan</div><strong class="money">{{ formatRupiah(summary.total_tunggakan) }}</strong></div>
      <div>
        <div class="muted sum-label">Kualitas terburuk</div>
        <span v-if="summary.kualitas_terburuk" :class="qualityBadge(summary.kualitas_terburuk)">{{ summary.kualitas_terburuk }}</span>
        <span v-else class="muted">—</span>
      </div>
    </div>

      <p v-if="loading" class="muted">Memuat…</p>
      <p v-else-if="items.length === 0" class="muted">Belum ada data SLIK.</p>
      <template v-else>
        <table class="table">
          <thead>
            <tr>
              <th>Pemilik</th>
              <th>LJK</th>
              <th>No. Pinjaman</th>
              <th>Kualitas</th>
              <th class="money">Plafon</th>
              <th class="money">Bakidebet</th>
              <th class="money">Tunggakan</th>
              <th>Status</th>
              <th v-if="canEdit">Aksi</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in items" :key="row.id">
              <td>{{ row.nama_pemilik }}</td>
              <td>{{ row.kode_ljk }}<br /><span class="muted">{{ row.ljk_nama }}</span></td>
              <td>{{ row.nomor_pinjaman ?? '—' }}</td>
              <td><span :class="qualityBadge(row.kualitas)">{{ row.kualitas }}</span></td>
              <td class="money">{{ formatRupiah(row.plafon) }}</td>
              <td class="money">{{ formatRupiah(row.bakidebet) }}</td>
              <td class="money">{{ formatRupiah(totalArrears(row)) }}</td>
              <td>{{ row.status_permohonan }}</td>
              <td v-if="canEdit">
                <button type="button" @click="editRow(row)">Ubah</button>
                <button type="button" class="danger" @click="deleteRow(row)">Hapus</button>
              </td>
            </tr>
          </tbody>
        </table>
        <div v-if="totalPages > 1" class="row" style="margin-top: 0.5rem">
          <button type="button" :disabled="page <= 1" @click="page = page - 1">Sebelumnya</button>
          <span class="muted">Halaman {{ page }} / {{ totalPages }}</span>
          <button type="button" :disabled="page >= totalPages" @click="page = page + 1">Berikutnya</button>
        </div>
      </template>
  </div>

  <div v-if="editing" class="overlay">
    <div class="modal panel">
      <div class="row">
        <h2>{{ editing.id ? 'Ubah' : 'Tambah' }} SLIK</h2>
        <span class="spacer"></span>
        <button type="button" @click="editing = null">Tutup</button>
      </div>

      <form @submit="save">
        <div class="grid cols-2">
          <div class="field">
            <label for="slik-milik">Status Milik</label>
            <select id="slik-milik" v-model="editing.status_milik" required>
              <option value="">-- Pilih --</option>
              <option v-for="v in OWNERSHIP_STATUSES" :key="v" :value="v">{{ v }}</option>
            </select>
            <div v-if="errs.status_milik" class="field-error">{{ errs.status_milik }}</div>
          </div>
          <div class="field">
            <label for="slik-nama">Nama Pemilik Pinjaman</label>
            <input id="slik-nama" maxlength="200" v-model="editing.nama_pemilik" v-titlecase required />
            <div v-if="errs.nama_pemilik" class="field-error">{{ errs.nama_pemilik }}</div>
          </div>
          <div class="field">
            <label for="slik-ljk-q">Cari LJK</label>
            <input id="slik-ljk-q" placeholder="kode / nama" :value="ljkQuery" @input="searchLjk($event.target.value)" />
          </div>
          <div class="field">
            <label for="slik-ljk">LJK</label>
            <select id="slik-ljk" v-model="editing.kode_ljk" required>
              <option value="">-- Pilih --</option>
              <option v-for="o in ljkOptions" :key="o.kode" :value="o.kode">{{ o.kode }} — {{ o.nama }}</option>
              <option v-if="editing.kode_ljk && !ljkOptions.some((o) => o.kode === editing.kode_ljk)" :value="editing.kode_ljk">
                {{ editing.kode_ljk }}
              </option>
            </select>
            <div v-if="errs.kode_ljk" class="field-error">{{ errs.kode_ljk }}</div>
          </div>
          <div class="field">
            <label for="slik-nomor">Nomor Pinjaman/Rekening</label>
            <input id="slik-nomor" v-model="editing.nomor_pinjaman" />
            <div v-if="errs.nomor_pinjaman" class="field-error">{{ errs.nomor_pinjaman }}</div>
          </div>
          <div class="field">
            <label for="slik-sistem">Sistem Angsuran</label>
            <select id="slik-sistem" v-model="editing.sistem_angsuran">
              <option value="">-- Pilih --</option>
              <option v-for="v in SYSTEMS" :key="v" :value="v">{{ v }}</option>
            </select>
            <div v-if="errs.sistem_angsuran" class="field-error">{{ errs.sistem_angsuran }}</div>
          </div>
          <div class="field">
            <label for="slik-jw">Jangka Waktu (bulan)</label>
            <input id="slik-jw" type="number" min="0" v-model="editing.jangka_waktu" />
            <div v-if="errs.jangka_waktu" class="field-error">{{ errs.jangka_waktu }}</div>
          </div>
          <div class="field">
            <label for="slik-kualitas">Kualitas</label>
            <select id="slik-kualitas" v-model="editing.kualitas" required>
              <option value="">-- Pilih --</option>
              <option v-for="v in QUALITIES" :key="v" :value="v">{{ v }}</option>
            </select>
            <div v-if="errs.kualitas" class="field-error">{{ errs.kualitas }}</div>
          </div>
          <div class="field">
            <label for="slik-penggunaan">Jenis Penggunaan</label>
            <select id="slik-penggunaan" v-model="editing.jenis_penggunaan">
              <option value="">-- Pilih --</option>
              <option v-for="[v, label] in USAGES" :key="v" :value="v">{{ label }}</option>
            </select>
            <div v-if="errs.jenis_penggunaan" class="field-error">{{ errs.jenis_penggunaan }}</div>
          </div>
          <div class="field">
            <label for="slik-status">Status Pinjaman</label>
            <select id="slik-status" v-model="editing.status_permohonan" required>
              <option value="">-- Pilih --</option>
              <option v-for="v in APPLICATION_STATUSES" :key="v" :value="v">{{ v }}</option>
            </select>
            <div v-if="errs.status_permohonan" class="field-error">{{ errs.status_permohonan }}</div>
          </div>
          <div class="field">
            <label for="slik-plafon">Plafon</label>
            <MoneyInput id="slik-plafon" v-model="editing.plafon" required />
            <div v-if="errs.plafon" class="field-error">{{ errs.plafon }}</div>
          </div>
          <div class="field">
            <label for="slik-baki">Bakidebet</label>
            <MoneyInput id="slik-baki" v-model="editing.bakidebet" />
            <div v-if="errs.bakidebet" class="field-error">{{ errs.bakidebet }}</div>
          </div>
          <div class="field">
            <label for="slik-tb">Tunggakan Bunga</label>
            <MoneyInput id="slik-tb" v-model="editing.tunggakan_bunga" />
            <div v-if="errs.tunggakan_bunga" class="field-error">{{ errs.tunggakan_bunga }}</div>
          </div>
          <div class="field">
            <label for="slik-tp">Tunggakan Pokok</label>
            <MoneyInput id="slik-tp" v-model="editing.tunggakan_pokok" />
            <div v-if="errs.tunggakan_pokok" class="field-error">{{ errs.tunggakan_pokok }}</div>
          </div>
          <div class="field">
            <label for="slik-angsuran">Total Angsuran</label>
            <MoneyInput id="slik-angsuran" v-model="editing.total_angsuran" required />
            <div v-if="errs.total_angsuran" class="field-error">{{ errs.total_angsuran }}</div>
          </div>
          <div class="field">
            <label class="chk" for="slik-gabung">
              <input id="slik-gabung" type="checkbox" v-model="editing.digabung" />
              Digabung dengan Debitur
            </label>
            <div v-if="errs.digabung" class="field-error">{{ errs.digabung }}</div>
          </div>
        </div>

        <div class="field">
          <label for="slik-ket">Keterangan{{ nplRequired ? ' (wajib)' : '' }}</label>
          <textarea id="slik-ket" rows="2" v-model="editing.keterangan" :required="nplRequired"></textarea>
          <div v-if="errs.keterangan" class="field-error">{{ errs.keterangan }}</div>
        </div>

        <div class="row">
          <button class="primary" type="submit" :disabled="busy">{{ busy ? 'Menyimpan…' : 'Simpan' }}</button>
          <button type="button" @click="editing = null">Batal</button>
        </div>
      </form>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.35);
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding: 1.5rem;
  z-index: 40;
  overflow-y: auto;
}
.modal { width: 100%; max-width: 760px; }
.sum-label { font-size: 0.8rem; }
.chk {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  color: var(--text);
  font-size: 0.9rem;
}
.chk input { width: auto; margin: 0; }
</style>
