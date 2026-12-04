<script setup>
import { onMounted } from 'vue';
import { session, clearSession } from './lib/session.js';
import { installLinkCapture } from './lib/router.js';
import { refresh } from './lib/api.js';
import Login from './routes/Login.vue';
import Shell from './routes/Shell.vue';
import ForcePassword from './routes/ForcePassword.vue';
import Toast from './components/Toast.vue';

onMounted(() => {
  installLinkCapture();
  refresh()
    .catch(() => clearSession())
    .finally(() => (session.ready = true));
});
</script>

<template>
  <div v-if="!session.ready" class="boot">Memuat…</div>
  <Login v-else-if="!session.token" />
  <ForcePassword v-else-if="session.user?.must_change_password" />
  <Shell v-else />
  <Toast />
</template>

<style scoped>
.boot { padding: 3rem; text-align: center; color: #5d6b7d; }
</style>
