<script setup>
import { reactive, ref, watch } from 'vue';
import { api } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';

const props = defineProps({
  open: Boolean,
  creditId: { type: String, default: '' },
  deviation: { type: Object, default: null },
  onClose: { type: Function, default: () => {} },
  onSaved: { type: Function, default: () => {} }
});

const form = reactive({ penyimpangan: '', ketentuan: '', dasar_pertimbangan: '' });
const busy = ref(false);

watch(
  [() => props.open, () => props.deviation],
  () => {
    if (!props.open) return;
    const d = props.deviation;
    form.penyimpangan = d?.penyimpangan || '';
    form.ketentuan = d?.ketentuan || '';
    form.dasar_pertimbangan = d?.dasar_pertimbangan || '';
  },
  { immediate: true }
);

async function submit(e) {
  e.preventDefault();
  const body = {
    penyimpangan: form.penyimpangan.trim(),
    ketentuan: form.ketentuan.trim(),
    dasar_pertimbangan: form.dasar_pertimbangan.trim()
  };
  if (!body.penyimpangan || !body.ketentuan || !body.dasar_pertimbangan) {
    showError({ message: 'Semua field wajib diisi.' });
    return;
  }
  busy.value = true;
  try {
    if (props.deviation?.id) await api.patch('/deviasi/' + props.deviation.id, body);
    else await api.post('/permohonan/' + encodeURIComponent(props.creditId) + '/deviasi', body);
    showToast(props.deviation?.id ? 'Deviasi diperbarui.' : 'Deviasi ditambahkan.');
    props.onSaved();
  } catch (err) {
    showError(err);
  } finally {
    busy.value = false;
  }
}

function onKey(e) {
  if (e.key === 'Escape' && props.open) props.onClose();
}
</script>

<template>
  <div v-if="open" class="overlay" @keydown="onKey" tabindex="-1">
    <div class="panel modal" role="dialog" aria-modal="true" aria-labelledby="dev-title">
      <form @submit="submit">
        <h2 id="dev-title">Penyimpangan / Deviasi Kebijakan</h2>
        <div class="field">
          <label for="dev-p">Penyimpangan</label>
          <textarea id="dev-p" rows="2" v-model="form.penyimpangan" required></textarea>
        </div>
        <div class="field">
          <label for="dev-k">Ketentuan</label>
          <textarea id="dev-k" rows="2" v-model="form.ketentuan" required></textarea>
        </div>
        <div class="field">
          <label for="dev-d">Dasar Pertimbangan</label>
          <textarea id="dev-d" rows="3" v-model="form.dasar_pertimbangan" required></textarea>
        </div>
        <div class="row">
          <button class="primary" :disabled="busy" type="submit">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
          <button :disabled="busy" type="button" @click="onClose">Batal</button>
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
  align-items: center;
  justify-content: center;
  padding: 1rem;
  z-index: 40;
}
.modal {
  width: 100%;
  max-width: 560px;
  max-height: 90vh;
  overflow-y: auto;
}
</style>
