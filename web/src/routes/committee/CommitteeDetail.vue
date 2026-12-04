<script setup>
import { ref, computed, watch, onUnmounted } from 'vue';
import { api } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { navigate } from '../../lib/router.js';
import { session } from '../../lib/session.js';
import { formatDateTime } from '../../lib/format.js';
import CommitteeInfo from './CommitteeInfo.vue';

const props = defineProps({ id: { type: String, default: '' } });

const AUTHORITIES = { 10: 'Kepala Cabang', 20: 'Kepala Wilayah', 40: 'Direktur Bisnis', 50: 'Direktur Utama' };
const AUTHORITY_ROLE = {
  10: 'KEPALA_CABANG',
  20: 'KEPALA_WILAYAH',
  40: 'DIREKTUR_BISNIS',
  50: 'DIREKTUR_UTAMA'
};
const DIVISIONS = { 1: 'Bisnis', 2: 'Analis', 3: 'Risiko', 4: 'Legal', 9: 'Pemutus' };
const ROLE_DIVISIONS = {
  AO: [1],
  ANALIS: [2],
  KOMITE: [1, 3, 4],
  KEPALA_CABANG: [1],
  KEPALA_WILAYAH: [1],
  DIREKTUR_BISNIS: [1],
  DIREKTUR_UTAMA: [1]
};
const STATUS = {
  SUBMITTED: ['Diajukan', 'warn'],
  IN_REVIEW: ['Dalam Review', 'warn'],
  DECIDED: ['Diputus', 'ok'],
  COVENANT: ['Covenant', 'ok'],
  REJECTED: ['Ditolak', 'danger'],
  REALIZED: ['Realisasi', 'ok']
};

const data = ref(null);
const loading = ref(true);
const forbidden = ref(false);
const notFound = ref(false);
const busy = ref(null);
const formError = ref('');

const division = ref(1);
const decision = ref(1);
const note = ref('');

const pendingDecision = ref(3);
const pendingNote = ref('');
const pendingCovenant = ref('');

const photoUrls = ref({});
const docInput = ref(null);
const photoInput = ref(null);

const role = computed(() => session.user?.role || '');
const allowedDivisions = computed(() => ROLE_DIVISIONS[role.value] || []);
const readOnly = computed(
  () =>
    role.value === 'AUDITOR' ||
    (data.value ? ['REALIZED', 'REJECTED'].includes(data.value.putusan.status) : false)
);
const showForm = computed(() => !readOnly.value && allowedDivisions.value.length > 0);
const canDecide = computed(
  () =>
    !readOnly.value &&
    !!data.value &&
    ['SUBMITTED', 'IN_REVIEW'].includes(data.value.putusan.status) &&
    (role.value === 'ADMIN' || AUTHORITY_ROLE[data.value.putusan.kewenangan] === role.value)
);

function statusBadge(s) {
  return STATUS[s] || [s || '-', ''];
}

function formatSize(n) {
  if (n === null || n === undefined) return '-';
  if (n >= 1048576) return (n / 1048576).toFixed(1) + ' MB';
  if (n >= 1024) return (n / 1024).toFixed(0) + ' KB';
  return n + ' B';
}

async function loadPhotos() {
  for (const u of Object.values(photoUrls.value)) URL.revokeObjectURL(u);
  photoUrls.value = {};
  if (!data.value) return;
  const next = {};
  await Promise.all(
    (data.value.berkas.foto || []).map(async (f) => {
      try {
        const res = await api.raw(`/komite/${encodeURIComponent(props.id)}/berkas/${f.id}`);
        next[f.id] = URL.createObjectURL(await res.blob());
      } catch {
      }
    })
  );
  photoUrls.value = next;
}

async function load() {
  loading.value = true;
  try {
    data.value = await api.get('/komite/' + encodeURIComponent(props.id));
    forbidden.value = false;
    notFound.value = false;
    formError.value = '';
    await loadPhotos();
  } catch (e) {
    if (e.status === 403) forbidden.value = true;
    else if (e.status === 404) notFound.value = true;
    else showError(e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.id,
  (id) => {
    if (id) {
      const a = ROLE_DIVISIONS[role.value] || [];
      if (a.length > 0 && !a.includes(division.value)) division.value = a[0];
      load();
    }
  },
  { immediate: true }
);

onUnmounted(() => {
  for (const u of Object.values(photoUrls.value)) URL.revokeObjectURL(u);
});

async function saveDisposition(e) {
  e.preventDefault();
  formError.value = '';
  if (!note.value.trim()) {
    formError.value = 'Catatan wajib diisi.';
    return;
  }
  busy.value = 'disposition';
  try {
    await api.post(`/komite/${encodeURIComponent(props.id)}/disposisi`, {
      divisi: Number(division.value),
      keputusan: Number(decision.value),
      catatan: note.value.trim(),
      syarat_covenant: null
    });
    showToast('Disposisi tersimpan.');
    note.value = '';
    await load();
  } catch (err) {
    formError.value = err.message || 'Gagal menyimpan disposisi.';
    if (err.status === 409) showToast(err.message, 'error', 6000);
    else showError(err);
  } finally {
    busy.value = null;
  }
}

async function saveDecision(e) {
  e.preventDefault();
  formError.value = '';
  if (!pendingNote.value.trim()) {
    formError.value = 'Catatan wajib diisi.';
    return;
  }
  busy.value = 'decision';
  try {
    await api.post(`/komite/${encodeURIComponent(props.id)}/putusan`, {
      keputusan: Number(pendingDecision.value),
      catatan: pendingNote.value.trim(),
      syarat_covenant: Number(pendingDecision.value) === 3 ? pendingCovenant.value.trim() || null : null
    });
    showToast('Keputusan tersimpan.');
    pendingNote.value = '';
    pendingCovenant.value = '';
    await load();
  } catch (err) {
    formError.value = err.message || 'Gagal menyimpan keputusan.';
    if (err.status === 409) showToast(err.message, 'error', 6000);
    else showError(err);
  } finally {
    busy.value = null;
  }
}

async function upload(category, input) {
  const files = input?.files;
  if (!files || files.length === 0) return;
  const fd = new FormData();
  fd.append('kategori', category);
  for (const f of files) fd.append('files[]', f);
  busy.value = category;
  try {
    await api.post(`/komite/${encodeURIComponent(props.id)}/berkas`, fd);
    showToast('Berkas diunggah.');
    input.value = '';
    await load();
  } catch (err) {
    if (err.status === 409) showToast(err.message, 'error', 6000);
    else showError(err);
  } finally {
    busy.value = null;
  }
}

async function download(f) {
  try {
    const res = await api.raw(`/komite/${encodeURIComponent(props.id)}/berkas/${f.id}`);
    const url = URL.createObjectURL(await res.blob());
    const a = document.createElement('a');
    a.href = url;
    a.download = f.nama_asli;
    a.target = '_blank';
    a.rel = 'noopener';
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 60000);
  } catch (e) {
    showError(e);
  }
}

async function deleteFile(f) {
  if (!confirm('File akan dihapus?')) return;
  try {
    await api.del(`/komite/${encodeURIComponent(props.id)}/berkas/${f.id}`);
    showToast('Berkas dihapus.');
    await load();
  } catch (e) {
    showError(e);
  }
}
</script>

<template>
  <div class="row" style="margin-bottom: 0.75rem">
    <h1>Loan Committee</h1>
    <div class="spacer"></div>
    <button @click="navigate('/loan-committee')">Kembali</button>
  </div>

  <div v-if="forbidden" class="panel">
    <p>Akses ditolak. Modul Loan Committee tidak tersedia untuk peran Anda.</p>
  </div>
  <div v-else-if="notFound" class="panel">
    <p>Pengajuan kredit tidak ditemukan.</p>
  </div>
  <div v-else-if="loading" class="panel"><p class="muted">Memuat…</p></div>
  <template v-else-if="data">
    <div class="row" style="margin-bottom: 0.75rem">
      <span class="muted">
        Loan Committee pengajuan kredit atas nama: <strong>{{ data.debitur.nama }}</strong>
        <template v-if="data.debitur.alamat">— {{ data.debitur.alamat }}</template>
      </span>
      <div class="spacer"></div>
      <span class="badge" :class="statusBadge(data.putusan.status)[1]">{{ statusBadge(data.putusan.status)[0] }}</span>
    </div>

    <CommitteeInfo :data="data" />
    <div class="panel stack">
      <h2>7. File / Dokumen</h2>
      <div v-if="!readOnly" class="row">
        <input ref="docInput" type="file" accept="application/pdf" multiple />
        <button class="primary" :disabled="busy === 'DOKUMEN'" @click="upload('DOKUMEN', docInput)">Upload File</button>
      </div>
      <p v-if="data.berkas.dokumen.length === 0" class="muted">-</p>
      <table v-else class="table">
        <thead>
          <tr><th>Nama</th><th>Ukuran</th><th>Petugas</th><th>Tanggal</th><th>Aksi</th></tr>
        </thead>
        <tbody>
          <tr v-for="f in data.berkas.dokumen" :key="f.id">
            <td>{{ f.nama_asli }}</td>
            <td>{{ formatSize(f.ukuran) }}</td>
            <td>{{ f.petugas || '-' }}</td>
            <td>{{ formatDateTime(f.created_at) }}</td>
            <td>
              <button @click="download(f)">Unduh</button>
              <button v-if="!readOnly" class="danger" @click="deleteFile(f)">Hapus</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="panel stack">
      <h2>8. Foto</h2>
      <div v-if="!readOnly" class="row">
        <input ref="photoInput" type="file" accept="image/jpeg,image/png" multiple />
        <button class="primary" :disabled="busy === 'FOTO'" @click="upload('FOTO', photoInput)">Upload Foto</button>
      </div>
      <p v-if="data.berkas.foto.length === 0" class="muted">-</p>
      <div v-else class="foto-grid">
        <figure v-for="f in data.berkas.foto" :key="f.id">
          <img v-if="photoUrls[f.id]" :src="photoUrls[f.id]" :alt="f.nama_asli" />
          <div v-else class="foto-empty muted">Memuat…</div>
          <figcaption>
            <span class="muted">{{ f.nama_asli }}</span>
            <div class="row">
              <button @click="download(f)">Unduh</button>
              <button v-if="!readOnly" class="danger" @click="deleteFile(f)">Hapus</button>
            </div>
          </figcaption>
        </figure>
      </div>
    </div>

    <div class="panel stack">
      <h2>9. Timeline</h2>
      <p v-if="data.disposisi.length === 0" class="muted">Belum ada disposisi.</p>
      <section v-for="g in data.disposisi" :key="g.divisi" class="timeline-group">
        <h3>{{ g.label }}</h3>
        <div v-for="d in g.items" :key="d.id" class="timeline-item">
          <div class="row">
            <span class="badge" :class="d.keputusan === 1 || d.keputusan === 3 ? 'ok' : 'danger'">
              {{ d.keputusan_label }}
            </span>
            <span class="muted">{{ formatDateTime(d.created_at) }}</span>
          </div>
          <div>{{ d.catatan }}</div>
          <div class="muted">
            {{ d.pemutus_nama }}<template v-if="d.pemutus_jabatan"> — {{ d.pemutus_jabatan }}</template>
          </div>
          <div v-if="d.syarat_covenant"><strong>Syarat &amp; Covenant:</strong> {{ d.syarat_covenant }}</div>
        </div>
      </section>
    </div>

    <div class="panel stack">
      <h2>10. Form Pertimbangan</h2>
      <p v-if="readOnly" class="muted">Form dinonaktifkan (hanya baca).</p>
      <template v-else-if="showForm">
        <p v-if="formError" class="field-error">{{ formError }}</p>
        <form @submit="saveDisposition">
          <div class="grid cols-2">
            <div class="field">
              <label for="divisi">Divisi</label>
              <select id="divisi" v-model="division">
                <option v-for="d in allowedDivisions" :key="d" :value="d">{{ DIVISIONS[d] }}</option>
              </select>
            </div>
            <div class="field">
              <label for="keputusan">Keputusan</label>
              <select id="keputusan" v-model="decision">
                <option :value="1">Merekomendasikan</option>
                <option :value="2">Tidak Merekomendasikan</option>
              </select>
            </div>
          </div>
          <div class="field">
            <label for="catatan">Catatan</label>
            <textarea id="catatan" v-model="note" maxlength="10000" rows="3"></textarea>
            <small class="muted">Pastikan input sesuai urutan alur proses persetujuan kredit!</small>
          </div>
          <div class="row">
            <div class="spacer"></div>
            <button type="button" @click="note = ''; formError = ''">Batal</button>
            <button class="primary" type="submit" :disabled="busy === 'disposition'">Simpan</button>
          </div>
        </form>
      </template>
      <p v-else class="muted">Peran Anda tidak memiliki divisi disposisi pada modul ini.</p>
    </div>

    <div v-if="canDecide" class="panel stack">
      <h2>Keputusan Akhir ({{ AUTHORITIES[data.putusan.kewenangan] || data.putusan.kewenangan }})</h2>
      <p v-if="formError" class="field-error">{{ formError }}</p>
      <form @submit="saveDecision">
        <div class="field">
          <label for="pkeputusan">Keputusan</label>
          <select id="pkeputusan" v-model="pendingDecision">
            <option :value="3">Menyetujui</option>
            <option :value="4">Tidak Menyetujui</option>
          </select>
        </div>
        <div class="field">
          <label for="pcatatan">Catatan</label>
          <textarea id="pcatatan" v-model="pendingNote" maxlength="10000" rows="3"></textarea>
        </div>
        <div v-if="pendingDecision === 3" class="field">
          <label for="pcovenant">Syarat &amp; Covenant (opsional)</label>
          <textarea id="pcovenant" v-model="pendingCovenant" maxlength="10000" rows="2"></textarea>
        </div>
        <div class="row">
          <div class="spacer"></div>
          <button class="primary" type="submit" :disabled="busy === 'decision'">Simpan Keputusan</button>
        </div>
      </form>
    </div>
    <div v-else-if="data.putusan.decided_at" class="panel">
      <p class="muted">Keputusan akhir sudah dibuat pada {{ formatDateTime(data.putusan.decided_at) }}.</p>
    </div>
  </template>
</template>

<style scoped>
.stack { margin-bottom: 0.75rem; }
.kv { display: grid; grid-template-columns: 180px 1fr; gap: 0.25rem 0.75rem; margin: 0; }
.kv dt { color: var(--muted); font-size: 0.85rem; }
.kv dd { margin: 0; }
.foto-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.75rem; }
@media (max-width: 900px) {
  .foto-grid { grid-template-columns: 1fr; }
}
.foto-grid figure { margin: 0; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
.foto-grid img { width: 100%; height: 160px; object-fit: cover; display: block; }
.foto-empty { height: 160px; display: grid; place-items: center; }
.foto-grid figcaption { padding: 0.4rem; display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.8rem; }
.timeline-group { margin-bottom: 0.75rem; }
.timeline-group h3 { font-size: 0.85rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
.timeline-item { border-left: 3px solid var(--border); padding: 0.3rem 0.6rem; margin-bottom: 0.5rem; }
</style>
