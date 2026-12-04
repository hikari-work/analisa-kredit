<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can, session } from '../../lib/session.js';
import { formatDateTime } from '../../lib/format.js';

const props = defineProps({
  creditId: { type: String, default: '' },
  collateralId: { type: String, default: '' },
  onClose: { type: Function, default: () => {} }
});

const items = ref([]);
const loading = ref(true);
const busy = ref(false);
const file = ref(null);
const description = ref('');
const lb = ref(-1);
let urls = [];

const canEdit = computed(() => can(['AO', 'ANALIS']));
const current = computed(() => (lb.value >= 0 ? items.value[lb.value] : null));

function canDelete(it) {
  return session.user?.role === 'ADMIN' || it.created_by === session.user?.id;
}

function cleanup() {
  for (const u of urls) URL.revokeObjectURL(u);
  urls = [];
}

async function load() {
  loading.value = true;
  lb.value = -1;
  cleanup();
  try {
    const r = await api.get('/agunan/' + encodeURIComponent(props.collateralId) + '/foto' + qs({ per_page: 100 }));
    items.value = (r.items || []).map((x) => ({ ...x, src: '' }));
    await Promise.all(items.value.filter((x) => x.mime !== 'application/pdf').map(thumb));
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

const filePath = (url) => url.replace(/^\/api\/v1/, '');

async function srcOf(it) {
  if (it.src) return it.src;
  const res = await api.raw(filePath(it.url));
  const url = URL.createObjectURL(await res.blob());
  urls.push(url);
  it.src = url;
  return url;
}

async function thumb(it) {
  try {
    await srcOf(it);
  } catch {
  }
}

function selectFile(e) {
  file.value = e.target.files?.[0] ?? null;
}

async function upload(e) {
  e.preventDefault();
  if (!file.value) {
    showToast('Pilih file terlebih dahulu.', 'error');
    return;
  }
  if (!description.value.trim()) {
    showToast('Keterangan wajib diisi.', 'error');
    return;
  }
  const fd = new FormData();
  fd.append('file', file.value);
  fd.append('keterangan', description.value.trim());
  busy.value = true;
  try {
    await api.post('/agunan/' + encodeURIComponent(props.collateralId) + '/foto', fd);
    showToast('Foto diunggah.');
    file.value = null;
    description.value = '';
    await load();
  } catch (err) {
    showError(err);
  } finally {
    busy.value = false;
  }
}

async function openPdf(it) {
  const w = window.open('', '_blank');
  try {
    const url = await srcOf(it);
    if (w) w.location.href = url;
    else showToast('Popup diblokir browser.', 'error');
  } catch (e) {
    w?.close();
    showError(e);
  }
}

async function openPhoto(it) {
  if (it.mime === 'application/pdf') await openPdf(it);
  else lb.value = items.value.indexOf(it);
}

async function deletePhoto(it) {
  if (!confirm('Foto akan dihapus?')) return;
  try {
    await api.del('/foto/' + it.id);
    showToast('Foto dihapus.');
    await load();
  } catch (e) {
    showError(e);
  }
}

function move(d) {
  if (lb.value < 0 || items.value.length === 0) return;
  lb.value = (lb.value + d + items.value.length) % items.value.length;
}

function onKey(e) {
  if (lb.value < 0) return;
  if (e.key === 'Escape') lb.value = -1;
  else if (e.key === 'ArrowLeft') move(-1);
  else if (e.key === 'ArrowRight') move(1);
}

onMounted(() => {
  load();
  window.addEventListener('keydown', onKey);
});

onUnmounted(() => {
  cleanup();
  window.removeEventListener('keydown', onKey);
});
</script>

<template>
  <div class="panel" style="margin-top: 0.8rem">
    <div class="row">
      <h2>FOTO AGUNAN — {{ collateralId }}</h2>
      <span class="spacer"></span>
      <button v-if="onClose" type="button" @click="onClose">Tutup</button>
    </div>

    <form v-if="canEdit" class="upload" @submit="upload">
      <div class="field">
        <label for="foto-file">File (JPEG/PNG/PDF, maks 10 MB)</label>
        <input id="foto-file" type="file" accept="image/jpeg,image/png,application/pdf" @change="selectFile" />
      </div>
      <div class="field">
        <label for="foto-ket">Keterangan / Judul Foto *</label>
        <input id="foto-ket" maxlength="255" v-model="description" required />
      </div>
      <button class="primary" type="submit" :disabled="busy">{{ busy ? 'Mengunggah…' : 'UPLOAD' }}</button>
    </form>

    <p v-if="loading" class="muted">Memuat…</p>
    <p v-else-if="items.length === 0" class="muted">Belum ada foto.</p>
    <div v-else class="grid cols-4 foto-grid">
      <figure v-for="it in items" :key="it.id">
        <button type="button" class="thumb" @click="openPhoto(it)">
          <span v-if="it.mime === 'application/pdf'" class="badge">PDF</span>
          <img v-else-if="it.src" :src="it.src" :alt="it.keterangan" loading="lazy" />
          <span v-else class="muted">Memuat…</span>
        </button>
        <figcaption>{{ it.keterangan }}</figcaption>
      </figure>
    </div>
  </div>

  <div v-if="current" class="overlay" role="dialog" aria-modal="true" aria-label="Foto agunan">
    <div class="panel modal">
      <div class="row">
        <strong>{{ current.keterangan }}</strong>
        <span class="spacer"></span>
        <span class="muted">{{ formatDateTime(current.created_at) }}</span>
        <button type="button" @click="lb = -1">Tutup</button>
      </div>
      <div class="gambar">
        <button v-if="current.mime === 'application/pdf'" type="button" @click="openPdf(current)">Buka PDF</button>
        <img v-else-if="current.src" :src="current.src" :alt="current.keterangan" />
      </div>
      <div class="row">
        <button type="button" @click="move(-1)">← Sebelumnya</button>
        <span class="muted">{{ lb + 1 }} / {{ items.length }}</span>
        <button type="button" @click="move(1)">Berikutnya →</button>
        <span class="spacer"></span>
        <button v-if="canDelete(current)" type="button" class="danger" @click="deletePhoto(current)">Hapus</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.upload {
  margin: 0.6rem 0;
}
.foto-grid figure {
  margin: 0;
}
.thumb {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  aspect-ratio: 16 / 9;
  padding: 0;
  overflow: hidden;
  background: #eef1f5;
}
.thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
figcaption {
  font-size: 0.8rem;
  color: var(--muted);
  padding: 0.2rem 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.6);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 1rem;
  z-index: 60;
}
.modal {
  width: 100%;
  max-width: 960px;
  max-height: 92vh;
  overflow-y: auto;
}
.gambar {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 240px;
  margin: 0.5rem 0;
}
.gambar img {
  max-width: 100%;
  max-height: 70vh;
  object-fit: contain;
}
</style>
