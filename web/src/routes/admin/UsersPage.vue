<script setup>
import { ref, reactive, computed, onMounted } from 'vue';
import { api } from '../../lib/api.js';
import { session, isAdmin } from '../../lib/session.js';
import { showToast, showError } from '../../lib/toast.js';
import { formatDateTime } from '../../lib/format.js';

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

const EMPTY = {
  username: '',
  password: '',
  nama: '',
  role: '',
  kode_kantor: '',
  email: '',
  no_hp: '',
  kode_wilayah: ''
};

const user = computed(() => session.user);
const admin = computed(() => isAdmin());

const form = reactive({ ...EMPTY });
const errs = ref({});
const busy = ref(false);

const offices = ref([]);
const officesLoading = ref(true);
const officesError = ref('');

const created = ref([]);

const wilayahRequired = computed(() => form.role === 'KEPALA_WILAYAH');

function officeLabel(kode) {
  const office = offices.value.find((o) => o.kode === kode);
  return office ? `${office.kode} - ${office.nama}` : kode;
}

function prefillOffice() {
  const kode = session.user?.kode_kantor;
  if (kode && offices.value.some((o) => o.kode === kode)) form.kode_kantor = kode;
}

async function loadOffices() {
  officesLoading.value = true;
  officesError.value = '';
  try {
    const r = await api.get('/ref/kantor');
    offices.value = r.items || [];
    prefillOffice();
  } catch (e) {
    officesError.value = 'Daftar kantor gagal dimuat.';
    showError(e);
  } finally {
    officesLoading.value = false;
  }
}

function payload() {
  const body = {
    username: form.username.trim(),
    password: form.password,
    nama: form.nama.trim(),
    role: form.role,
    kode_kantor: form.kode_kantor
  };
  const email = form.email.trim();
  if (email) body.email = email;
  const noHp = form.no_hp.trim();
  if (noHp) body.no_hp = noHp;
  const kodeWilayah = form.kode_wilayah.trim();
  if (kodeWilayah) body.kode_wilayah = kodeWilayah;
  return body;
}

function resetForm() {
  const kodeKantor = form.kode_kantor;
  Object.assign(form, EMPTY);
  form.kode_kantor = kodeKantor;
  errs.value = {};
}

async function submit(e) {
  e.preventDefault();
  if (busy.value) return;
  busy.value = true;
  errs.value = {};
  try {
    const row = await api.post('/pengguna', payload());
    created.value.unshift(row);
    resetForm();
    showToast(
      `Pengguna ${row.username} dibuat. Wajib ganti password saat login pertama.`
    );
  } catch (err) {
    errs.value = err.fields || {};
    showError(err);
  } finally {
    busy.value = false;
  }
}

onMounted(() => {
  if (admin.value) loadOffices();
  else officesLoading.value = false;
});
</script>

<template>
  <h1>Admin Pengguna</h1>

  <div v-if="!admin" class="panel">
    <p><strong>Hanya ADMIN yang dapat menambah pengguna.</strong></p>
    <p class="muted">
      Hubungi administrator sistem bila akun baru perlu dibuat.
    </p>
  </div>

  <template v-else>
    <form class="panel" @submit="submit">
      <h2>Tambah Pengguna</h2>

      <div class="grid cols-2">
        <div class="field">
          <label for="pengguna-username">Username</label>
          <input
            id="pengguna-username"
            v-model="form.username"
            required
            minlength="3"
            maxlength="32"
            autocomplete="off"
          />
          <p v-if="errs.username" class="field-error">{{ errs.username }}</p>
        </div>

        <div class="field">
          <label for="pengguna-password">Password</label>
          <input
            id="pengguna-password"
            v-model="form.password"
            type="password"
            required
            minlength="10"
            maxlength="128"
            autocomplete="new-password"
          />
          <p v-if="errs.password" class="field-error">{{ errs.password }}</p>
        </div>

        <div class="field">
          <label for="pengguna-nama">Nama</label>
          <input id="pengguna-nama" v-model="form.nama" required maxlength="100" />
          <p v-if="errs.nama" class="field-error">{{ errs.nama }}</p>
        </div>

        <div class="field">
          <label for="pengguna-role">Role</label>
          <select id="pengguna-role" v-model="form.role" required>
            <option value="" disabled>-- Pilih role --</option>
            <option v-for="[code, label] in ROLES" :key="code" :value="code">{{ label }}</option>
          </select>
          <p v-if="errs.role" class="field-error">{{ errs.role }}</p>
        </div>

        <div class="field">
          <label for="pengguna-kantor">Kantor</label>
          <select
            id="pengguna-kantor"
            v-model="form.kode_kantor"
            required
            :disabled="officesLoading || !!officesError"
          >
            <option value="" disabled>{{ officesLoading ? 'Memuat…' : '-- Pilih kantor --' }}</option>
            <option v-for="o in offices" :key="o.kode" :value="o.kode">
              {{ o.kode }} - {{ o.nama }}
            </option>
          </select>
          <p v-if="officesError" class="muted">{{ officesError }}</p>
          <p v-if="errs.kode_kantor" class="field-error">{{ errs.kode_kantor }}</p>
        </div>

        <div class="field">
          <label for="pengguna-email">Email (opsional)</label>
          <input id="pengguna-email" v-model="form.email" type="email" maxlength="254" />
          <p v-if="errs.email" class="field-error">{{ errs.email }}</p>
        </div>

        <div class="field">
          <label for="pengguna-nohp">No. HP (opsional)</label>
          <input id="pengguna-nohp" v-model="form.no_hp" inputmode="tel" maxlength="15" />
          <p v-if="errs.no_hp" class="field-error">{{ errs.no_hp }}</p>
        </div>

        <div class="field">
          <label for="pengguna-wilayah">
            Kode wilayah
            <span v-if="wilayahRequired" class="badge warn">Wajib untuk Kepala Wilayah</span>
            <span v-else class="muted">(opsional)</span>
          </label>
          <input
            id="pengguna-wilayah"
            v-model="form.kode_wilayah"
            maxlength="10"
            :required="wilayahRequired"
          />
          <p v-if="errs.kode_wilayah" class="field-error">{{ errs.kode_wilayah }}</p>
        </div>
      </div>

      <div class="row">
        <button
          class="primary"
          type="submit"
          :disabled="busy || officesLoading || !!officesError"
        >
          {{ busy ? 'Menyimpan…' : 'Simpan pengguna' }}
        </button>
        <span class="muted">Password baru wajib diganti saat login pertama.</span>
      </div>
    </form>

    <div v-if="created.length" class="panel" style="margin-top: 1rem; overflow-x: auto">
      <h2>Pengguna baru pada sesi ini</h2>
      <table class="table">
        <thead>
          <tr>
            <th>Username</th>
            <th>Nama</th>
            <th>Role</th>
            <th>Kantor</th>
            <th>Status</th>
            <th>Dibuat</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="u in created" :key="u.id">
            <td>{{ u.username }}</td>
            <td>{{ u.nama }}</td>
            <td><span class="badge">{{ u.role }}</span></td>
            <td>{{ officeLabel(u.kode_kantor) }}</td>
            <td><span class="badge warn">Wajib ganti password</span></td>
            <td>{{ formatDateTime(u.created_at) }}</td>
          </tr>
        </tbody>
      </table>
      <p class="muted" style="margin: 0.5rem 0 0">
        Daftar ini hanya ada di sesi browser ini, bukan daftar pengguna dari server.
      </p>
    </div>
  </template>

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
