<script setup>
import { ref } from 'vue';
import { login } from '../lib/api.js';
import { session } from '../lib/session.js';

const username = ref('');
const password = ref('');
const busy = ref(false);
const error = ref('');

async function submit(e) {
  e.preventDefault();
  error.value = '';
  busy.value = true;
  try {
    await login(username.value, password.value);
    session.ready = true;
  } catch (err) {
    error.value =
      err.status === 429 ? 'Terlalu banyak percobaan, coba lagi nanti.' : 'Username atau password salah.';
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="login">
    <form class="panel" @submit="submit">
      <h1>ANALISA KREDIT</h1>
      <div class="field">
        <label for="u">Username</label>
        <input id="u" v-model="username" autocomplete="username" required minlength="3" maxlength="32" />
      </div>
      <div class="field">
        <label for="p">Password</label>
        <input id="p" type="password" v-model="password" autocomplete="current-password" required />
      </div>
      <p v-if="error" class="field-error" role="alert">{{ error }}</p>
      <button class="primary" style="width: 100%" :disabled="busy">{{ busy ? 'Memproses…' : 'MASUK' }}</button>
    </form>
  </div>
</template>

<style scoped>
.login {
  min-height: 100vh;
  display: grid;
  place-items: center;
  padding: 1rem;
}
form {
  width: 340px;
}
h1 {
  text-align: center;
  margin-bottom: 1.2rem;
}
</style>
