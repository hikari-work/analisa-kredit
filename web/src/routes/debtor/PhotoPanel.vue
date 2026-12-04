<script setup>
import { ref, computed, watch, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { session, can } from '../../lib/session.js';
import { showError, showToast } from '../../lib/toast.js';

const props = defineProps({
  cif: { type: String, default: '' },
  category: { type: String, default: 'RUMAH' },
  creditId: { type: String, default: '' }
});

const TITLES = {
  RUMAH: 'FOTO RUMAH',
  USAHA: 'FOTO USAHA',
  SURVEI: 'FOTO SURVEI',
  REALISASI: 'FOTO REALISASI'
};

const items = ref([]);
const loading = ref(true);
const slot = ref(1);
const urls = ref({});
let prevUrls = {};
let token = 0;

const showUpload = ref(false);
const file = ref(null);
const description = ref('');
const previewUrl = ref(null);
const uploadBusy = ref(false);

const lbIndex = ref(-1);
const lbItem = computed(() => (lbIndex.value >= 0 ? items.value[lbIndex.value] || null : null));

const conclusion = ref('');
const location = ref('');
const lat = ref('');
const lng = ref('');
const conclusionBusy = ref(false);

const isCredit = computed(() => props.category === 'SURVEI' || props.category === 'REALISASI');
const validGroup = computed(() => (isCredit.value ? !!props.creditId : !!props.cif));
const canUpload = computed(() => can(['AO', 'ANALIS']));
const showConclusion = computed(() => props.category !== 'REALISASI');

function groupParams() {
  if (props.category === 'USAHA') {
    return { entitas: 'DEBITUR', entitas_id: props.cif, kategori: props.category, jenis_usaha: slot.value };
  }
  if (isCredit.value) {
    return { entitas: 'KREDIT', entitas_id: props.creditId, kategori: props.category, id_kredit: props.creditId };
  }
  return { entitas: 'DEBITUR', entitas_id: props.cif, kategori: props.category };
}

function revokeUrls() {
  for (const u of Object.values(prevUrls)) URL.revokeObjectURL(u);
  prevUrls = {};
  urls.value = {};
}

function putUrl(id, u) {
  prevUrls[id] = u;
  urls.value = { ...urls.value, [id]: u };
}

function resetConclusion() {
  conclusion.value = '';
  location.value = '';
  lat.value = '';
  lng.value = '';
}

async function load() {
  const params = groupParams();
  const my = ++token;
  revokeUrls();
  items.value = [];
  lbIndex.value = -1;
  resetConclusion();
  if (!validGroup.value) {
    loading.value = false;
    return;
  }
  loading.value = true;
  try {
    const res = await api.get('/foto' + qs({ ...params, page: 1, per_page: 100 }));
    if (my !== token) return;
    items.value = res.items || [];
    if (showConclusion.value && items.value.length > 0) {
      try {
        const k = await api.get('/foto/kesimpulan' + qs(params));
        if (my !== token) return;
        conclusion.value = k.kesimpulan || '';
        location.value = k.lokasi || '';
        lat.value = k.latitude ?? '';
        lng.value = k.longitude ?? '';
      } catch (e) {
        if (my === token && e.status !== 404) showError(e);
      }
    }
    await loadFiles(my);
  } catch (e) {
    if (my === token) {
      items.value = [];
      showError(e);
    }
  } finally {
    if (my === token) loading.value = false;
  }
}

async function loadFiles(my) {
  await Promise.all(
    items.value.map(async (item) => {
      if (my !== token) return;
      try {
        const res = await api.raw('/foto/' + item.id + '/file');
        if (my !== token) return;
        const blob = await res.blob();
        if (my !== token) return;
        putUrl(item.id, URL.createObjectURL(blob));
      } catch {
      }
    })
  );
}

function openUpload() {
  file.value = null;
  description.value = '';
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value);
  previewUrl.value = null;
  showUpload.value = true;
}

function closeUpload() {
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value);
  previewUrl.value = null;
  showUpload.value = false;
}

function selectFile(e) {
  const f = e.target.files?.[0] || null;
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value);
  previewUrl.value = null;
  file.value = f;
  if (f && f.size > 10 * 1024 * 1024) {
    showToast('Ukuran file maksimal 10 MB.', 'error');
    file.value = null;
    e.target.value = '';
    return;
  }
  if (f && (f.type === 'image/jpeg' || f.type === 'image/png')) {
    previewUrl.value = URL.createObjectURL(f);
  }
}

async function upload(e) {
  e.preventDefault();
  if (!file.value) {
    showToast('File wajib diunggah.', 'error');
    return;
  }
  if (!description.value.trim()) {
    showToast('Keterangan wajib diisi.', 'error');
    return;
  }
  uploadBusy.value = true;
  const fd = new FormData();
  fd.append('file', file.value);
  fd.append('keterangan', description.value.trim());
  try {
    await api.post('/foto' + qs(groupParams()), fd);
    showToast('Foto diunggah.');
    closeUpload();
    await load();
  } catch (err) {
    showError(err);
  } finally {
    uploadBusy.value = false;
  }
}

function canDelete(item) {
  return session.user?.role === 'ADMIN' || session.user?.id === item.created_by;
}

async function deletePhoto(item) {
  if (!confirm('Foto akan dihapus?')) return;
  try {
    await api.del('/foto/' + item.id);
    showToast('Foto dihapus.');
    if (lbIndex.value >= 0) lbIndex.value = -1;
    await load();
  } catch (e) {
    showError(e);
  }
}

async function saveConclusion(e) {
  e.preventDefault();
  if (items.value.length === 0) {
    showToast('Grup foto belum memiliki foto.', 'error');
    return;
  }
  if (!conclusion.value.trim()) {
    showToast('Kesimpulan wajib diisi.', 'error');
    return;
  }
  const body = { kesimpulan: conclusion.value.trim(), lokasi: null, latitude: null, longitude: null };
  if (props.category === 'USAHA') {
    if (!location.value.trim()) {
      showToast('Lokasi wajib diisi untuk foto usaha.', 'error');
      return;
    }
    body.lokasi = location.value.trim();
    if (lat.value !== '' || lng.value !== '') {
      if (lat.value === '' || lng.value === '') {
        showToast('Latitude dan longitude harus diisi berpasangan.', 'error');
        return;
      }
      body.latitude = Number(lat.value);
      body.longitude = Number(lng.value);
    }
  }
  conclusionBusy.value = true;
  try {
    await api.put('/foto/kesimpulan' + qs(groupParams()), body);
    showToast('Kesimpulan disimpan.');
  } catch (err) {
    showError(err);
  } finally {
    conclusionBusy.value = false;
  }
}

function onKey(e) {
  if (e.key === 'Escape') {
    if (showUpload.value) closeUpload();
    else if (lbIndex.value >= 0) lbIndex.value = -1;
    return;
  }
  if (lbIndex.value < 0) return;
  if (e.key === 'ArrowLeft') lbIndex.value = (lbIndex.value - 1 + items.value.length) % items.value.length;
  if (e.key === 'ArrowRight') lbIndex.value = (lbIndex.value + 1) % items.value.length;
}

watch(
  [() => props.cif, () => props.category, () => props.creditId, slot],
  () => {
    void load();
  },
  { immediate: true }
);

onUnmounted(() => revokeUrls());
</script>

<template>
  <div class="row" @keydown="onKey">
    <h1>{{ TITLES[category] || 'FOTO' }}</h1>
    <div class="spacer"></div>
    <a data-link class="badge" :href="'/debitur/' + cif">Kembali ke profil</a>
    <button v-if="canUpload && validGroup" class="primary" @click="openUpload">UPLOAD</button>
  </div>

  <div v-if="!validGroup" class="panel">
    <p class="muted">ID kredit wajib dipilih untuk melihat foto {{ category.toLowerCase() }}.</p>
  </div>
  <template v-else>
    <div
      v-if="category === 'USAHA'"
      class="row"
      style="flex-wrap: wrap; margin: 0.5rem 0 1rem"
      role="tablist"
      aria-label="Slot usaha"
    >
      <button
        v-for="n in Array.from({ length: 10 }, (_, i) => i + 1)"
        :key="n"
        role="tab"
        :aria-selected="slot === n"
        :class="{ primary: slot === n }"
        @click="slot = n"
      >
        Usaha {{ n }}
      </button>
    </div>

    <section class="panel" style="margin-bottom: 1rem">
      <p v-if="loading" class="muted">Memuat foto…</p>
      <p v-else-if="items.length === 0" class="muted">Belum ada foto.</p>
      <div v-else class="grid-foto">
        <button
          v-for="(item, i) in items"
          :key="item.id"
          class="tile"
          :aria-label="'Buka foto: ' + item.keterangan"
          @click="lbIndex = i"
        >
          <template v-if="urls[item.id] && item.mime !== 'application/pdf'">
            <img :src="urls[item.id]" :alt="item.keterangan" loading="lazy" />
          </template>
          <template v-else-if="urls[item.id]">
            <span class="pdf">PDF</span>
          </template>
          <template v-else>
            <span class="muted">Memuat…</span>
          </template>
          <span class="ket">{{ item.keterangan }}</span>
        </button>
      </div>
    </section>

    <form v-if="showConclusion" class="panel" @submit="saveConclusion">
      <h2>Kesimpulan</h2>
      <div v-if="category === 'USAHA'" class="grid cols-2">
        <div class="field">
          <label for="f-lokasi">Berlokasi di</label>
          <input id="f-lokasi" v-model="location" maxlength="255" :disabled="!canUpload || conclusionBusy" />
        </div>
        <div class="grid cols-2">
          <div class="field">
            <label for="f-lat">Latitude</label>
            <input id="f-lat" type="number" step="any" v-model="lat" :disabled="!canUpload || conclusionBusy" />
          </div>
          <div class="field">
            <label for="f-lng">Longitude</label>
            <input id="f-lng" type="number" step="any" v-model="lng" :disabled="!canUpload || conclusionBusy" />
          </div>
        </div>
      </div>
      <div class="field">
        <label for="f-kesimpulan">Kesimpulan</label>
        <textarea
          id="f-kesimpulan"
          rows="3"
          maxlength="2000"
          v-model="conclusion"
          :disabled="!canUpload || conclusionBusy"
        ></textarea>
      </div>
      <div v-if="canUpload" class="row">
        <div class="spacer"></div>
        <button class="primary" type="submit" :disabled="conclusionBusy || items.length === 0">
          {{ conclusionBusy ? 'Menyimpan…' : 'SIMPAN' }}
        </button>
      </div>
    </form>
  </template>

  <div v-if="showUpload" class="overlay" role="dialog" aria-modal="true" aria-labelledby="upload-title">
    <form class="modal panel" @submit="upload">
      <h2 id="upload-title">UPLOAD FOTO</h2>
      <div class="field">
        <label for="f-file">File (JPEG/PNG/PDF, maks 10 MB)</label>
        <input
          id="f-file"
          type="file"
          accept="image/jpeg,image/png,application/pdf"
          required
          @change="selectFile"
        />
      </div>
      <img v-if="previewUrl" class="preview" :src="previewUrl" alt="Pratinjau foto" />
      <div class="field">
        <label for="f-ket">Keterangan / Judul Foto</label>
        <textarea id="f-ket" rows="3" maxlength="255" v-model="description" required></textarea>
      </div>
      <div class="row">
        <div class="spacer"></div>
        <button type="button" :disabled="uploadBusy" @click="closeUpload">Batal</button>
        <button class="primary" type="submit" :disabled="uploadBusy">
          {{ uploadBusy ? 'Mengunggah…' : 'UPLOAD' }}
        </button>
      </div>
    </form>
  </div>

  <div v-if="lbItem" class="overlay">
    <div class="lightbox panel" role="dialog" aria-modal="true" aria-labelledby="lb-title">
      <div class="row">
        <h2 id="lb-title">{{ lbItem.keterangan }}</h2>
        <div class="spacer"></div>
        <button aria-label="Tutup" @click="lbIndex = -1">Tutup</button>
      </div>
      <template v-if="lbItem.mime === 'application/pdf'">
        <p class="muted">
          Berkas PDF. <a :href="urls[lbItem.id]" target="_blank" rel="noopener">Buka PDF</a>
        </p>
      </template>
      <template v-else-if="urls[lbItem.id]">
        <img class="full" :src="urls[lbItem.id]" :alt="lbItem.keterangan" />
      </template>
      <p v-else class="muted">Memuat…</p>
      <p class="muted">{{ lbItem.keterangan }}</p>
      <div class="row">
        <template v-if="items.length > 1">
          <button
            aria-label="Foto sebelumnya"
            @click="lbIndex = (lbIndex - 1 + items.length) % items.length"
          >←</button>
          <button aria-label="Foto berikutnya" @click="lbIndex = (lbIndex + 1) % items.length">→</button>
        </template>
        <div class="spacer"></div>
        <button v-if="canDelete(lbItem)" class="danger" @click="deletePhoto(lbItem)">Hapus</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.grid-foto {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 0.75rem;
}
@media (max-width: 1024px) {
  .grid-foto { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 600px) {
  .grid-foto { grid-template-columns: 1fr; }
}
.tile {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  padding: 0;
  overflow: hidden;
  text-align: left;
}
.tile img, .tile .pdf {
  width: 100%;
  aspect-ratio: 16 / 9;
  height: 216px;
  object-fit: cover;
  background: #eef1f5;
}
.tile .pdf {
  display: grid;
  place-items: center;
  font-weight: 700;
  color: var(--muted);
}
.tile .ket {
  padding: 0.3rem 0.45rem;
  font-size: 0.82rem;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}
.overlay {
  position: fixed;
  inset: 0;
  z-index: 40;
  background: rgba(0, 0, 0, 0.45);
  display: grid;
  place-items: center;
  padding: 1rem;
  overflow-y: auto;
}
.modal, .lightbox {
  width: min(560px, 100%);
  max-height: calc(100vh - 2rem);
  overflow-y: auto;
}
.lightbox { width: min(900px, 100%); }
.preview, .full {
  width: 100%;
  max-height: 60vh;
  object-fit: contain;
  background: #eef1f5;
  margin-bottom: 0.75rem;
}
</style>
