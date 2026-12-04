<script setup>
import { ref } from 'vue';
import { api, logout } from '../lib/api.js';
import { clearSession } from '../lib/session.js';

const oldPassword = ref('');
const newPassword = ref('');
const confirmPassword = ref('');
const busy = ref(false);
const error = ref('');

async function submit(e) {
  e.preventDefault();
  error.value = '';
  if (newPassword.value !== confirmPassword.value) {
    error.value = 'Konfirmasi password tidak sama.';
    return;
  }
  busy.value = true;
  try {
    await api.post('/auth/change-password', { password_lama: oldPassword.value, password_baru: newPassword.value });
    clearSession();
  } catch (err) {
    error.value = err.message || 'Gagal mengganti password.';
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="wrap">
    <form class="panel" @submit="submit">
      <h2>GANTI PASSWORD</h2>
      <p class="muted">Password wajib diganti sebelum melanjutkan.</p>
      <div class="field">
        <label for="l">Password lama</label>
        <input id="l" type="password" v-model="oldPassword" autocomplete="current-password" required />
      </div>
      <div class="field">
        <label for="b">Password baru</label>
        <input id="b" type="password" v-model="newPassword" autocomplete="new-password" required minlength="10" />
      </div>
      <div class="field">
        <label for="r">Ulangi password baru</label>
        <input id="r" type="password" v-model="confirmPassword" autocomplete="new-password" required minlength="10" />
      </div>
      <p v-if="error" class="field-error" role="alert">{{ error }}</p>
      <div class="row">
        <button class="primary" :disabled="busy">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
        <div class="spacer"></div>
        <button type="button" @click="logout()">Keluar</button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.wrap {
  min-height: 100vh;
  display: grid;
  place-items: center;
  padding: 1rem;
}
form {
  width: 380px;
}
</style>
