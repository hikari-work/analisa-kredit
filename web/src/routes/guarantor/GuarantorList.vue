<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError } from '../../lib/toast.js';
import { isAdmin } from '../../lib/session.js';

const q = ref('');
const items = ref([]);
const loading = ref(false);
const searched = ref(false);
const admin = computed(() => isAdmin());
let timer = null;
let seq = 0;

onUnmounted(() => clearTimeout(timer));

function onInput(e) {
  q.value = e.target.value;
  clearTimeout(timer);
  const term = q.value.trim();
  if (term.length < 2) {
    items.value = [];
    searched.value = false;
    return;
  }
  timer = setTimeout(() => search(term), 250);
}

async function search(term) {
  const my = ++seq;
  loading.value = true;
  try {
    const r = await api.get('/penjamin' + qs({ q: term, limit: 50 }));
    if (my !== seq) return;
    items.value = r.items || [];
    searched.value = true;
  } catch (err) {
    if (my !== seq) return;
    showError(err);
  } finally {
    if (my === seq) loading.value = false;
  }
}
</script>

<template>
  <div v-if="admin" class="panel">
    <h1>PENJAMIN</h1>
    <p class="muted">Modul penjamin tidak tersedia untuk peran ADMIN.</p>
  </div>
  <div v-else class="panel">
    <h1>PENJAMIN</h1>
    <p class="muted">
      Penjamin adalah debitur dengan CIF sendiri. Tambahkan relasi dari profil debitur pemohon
      atau dari halaman permohonan kredit.
    </p>
    <div class="field">
      <label for="penjamin-cari">Cari penjamin (minimal 2 karakter)</label>
      <input
        id="penjamin-cari"
        :value="q"
        @input="onInput"
        placeholder="CIF atau nama penjamin"
        autocomplete="off"
      />
    </div>
    <p v-if="loading" class="muted">Mencari…</p>
    <p v-else-if="searched && items.length === 0" class="muted">Penjamin tidak ditemukan.</p>
    <table v-else-if="items.length" class="table">
      <thead>
        <tr><th>Penjamin</th></tr>
      </thead>
      <tbody>
        <tr v-for="it in items" :key="it.id">
          <td>
            <a data-link :href="`/debitur/${it.id}`">{{ it.text }}</a>
            <div v-if="it.detail" class="muted">{{ it.detail }}</div>
          </td>
        </tr>
      </tbody>
    </table>
    <p v-else class="muted">Ketik minimal 2 karakter untuk mencari penjamin.</p>
  </div>
</template>
