<script setup>
import { computed } from 'vue';
import { session } from '../../lib/session.js';

const ROLES = [
  ['ADMIN', 'Administrasi Sistem'],
  ['AO', 'Account Officer'],
  ['ANALIS', 'Analis Kredit'],
  ['KOMITE', 'Komite Kredit'],
  ['KEPALA_CABANG', 'Kacab / Kabag'],
  ['KEPALA_WILAYAH', 'Kepala Wilayah'],
  ['DIREKTUR_BISNIS', 'Direktur Bisnis'],
  ['DIREKTUR_UTAMA', 'Direktur Utama'],
  ['AUDITOR', 'Auditor (baca-saja)']
];

const user = computed(() => session.user);
</script>

<template>
  <h1>Admin Pengguna</h1>

  <div class="panel">
    <p><strong>Endpoint daftar pengguna belum tersedia.</strong></p>
    <p class="muted">
      Backend belum mengekspos API daftar maupun CRUD pengguna. Layar ini hanya menampilkan
      informasi yang memang ada; tidak ada data pengguna yang diambil dari endpoint yang tidak ada.
    </p>
  </div>

  <div v-if="user" class="panel" style="margin-top: 1rem">
    <h2>Sesi saat ini</h2>
    <table class="table">
      <tbody>
        <tr><th style="width: 180px">Username</th><td>{{ user.username }}</td></tr>
        <tr><th>Nama</th><td>{{ user.nama }}</td></tr>
        <tr><th>Role</th><td><span class="badge">{{ user.role }}</span></td></tr>
        <tr><th>Kode kantor</th><td>{{ user.kode_kantor }}</td></tr>
      </tbody>
    </table>
  </div>

  <div class="panel" style="margin-top: 1rem">
    <h2>Role yang dikenal</h2>
    <table class="table">
      <thead><tr><th>Role</th><th>Label</th></tr></thead>
      <tbody>
        <tr v-for="[code, label] in ROLES" :key="code"><td>{{ code }}</td><td>{{ label }}</td></tr>
      </tbody>
    </table>
  </div>

  <div class="panel" style="margin-top: 1rem">
    <h2>Admin bootstrap</h2>
    <p>
      Saat startup, backend membuat satu akun ADMIN bila belum ada baris <code>pengguna</code>
      dengan role ADMIN. Nilainya diambil dari env <code>BOOTSTRAP_ADMIN_USERNAME</code>,
      <code>BOOTSTRAP_ADMIN_PASSWORD</code>, <code>BOOTSTRAP_ADMIN_NAMA</code>, dan
      <code>BOOTSTRAP_ADMIN_KODE_KANTOR</code> (default <code>1075</code>). Akun itu dibuat dengan
      <code>must_change_password=true</code>.
    </p>
    <p class="muted">
      Bila <code>BOOTSTRAP_ADMIN_PASSWORD</code> kosong, admin tidak dibuat dan backend menulis
      peringatan, jadi tidak ada admin tanpa password.
    </p>
  </div>
</template>
