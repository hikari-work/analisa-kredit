<script setup>
import { toast } from '../lib/toast.js';
</script>

<template>
  <div class="sr-live" aria-live="polite">{{ toast.visible ? toast.message : '' }}</div>
  <div v-if="toast.visible" :class="['toast', toast.kind]" role="status">{{ toast.message }}</div>
</template>

<style scoped>
.sr-live {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
