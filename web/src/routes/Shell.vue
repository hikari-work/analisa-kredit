<script setup>
import { ref, computed } from 'vue';
import { session, isAdmin } from '../lib/session.js';
import { route } from '../lib/router.js';
import { logout } from '../lib/api.js';

import DebtorList from './debtor/DebtorList.vue';
import DebtorDetail from './debtor/DebtorDetail.vue';
import GuarantorList from './guarantor/GuarantorList.vue';
import CreditApplicationList from './credit-application/CreditApplicationList.vue';
import CreditApplicationDetail from './credit-application/CreditApplicationDetail.vue';
import Simulation from './simulation/Simulation.vue';
import Report from './report/Report.vue';
import CommitteeList from './committee/CommitteeList.vue';
import CommitteeDetail from './committee/CommitteeDetail.vue';
import ReferencesPage from './admin/ReferencesPage.vue';
import UsersPage from './admin/UsersPage.vue';
import AuditPage from './admin/AuditPage.vue';
import NotFound from './NotFound.vue';

const open = ref(true);
const user = computed(() => session.user);

const nav = [
  ['Debitur', '/debitur'],
  ['Penjamin', '/penjamin'],
  ['Permohonan', '/permohonan'],
  ['Simulasi', '/simulasi'],
  ['Laporan', '/laporan'],
  ['Loan Committee', '/loan-committee']
];

const visibleNav = computed(() => nav.filter(([, href]) => href !== '/penjamin' || user.value?.role !== 'ADMIN'));

function seg(i) {
  return decodeURIComponent(route.path.split('/').filter(Boolean)[i] ?? '');
}

function view() {
  const p = route.path;
  if (p === '/debitur') return { c: DebtorList, p: {} };
  if (p.startsWith('/debitur/')) return { c: DebtorDetail, p: { cif: seg(1) } };
  if (p === '/penjamin') return { c: GuarantorList, p: {} };
  if (p.startsWith('/penjamin/')) return { c: DebtorDetail, p: { cif: seg(1) } };
  if (p === '/permohonan') return { c: CreditApplicationList, p: {} };
  if (p.startsWith('/permohonan/')) return { c: CreditApplicationDetail, p: { id: seg(1) } };
  if (p === '/simulasi') return { c: Simulation, p: {} };
  if (p === '/laporan') return { c: Report, p: {} };
  if (p === '/loan-committee') return { c: CommitteeList, p: {} };
  if (p.startsWith('/loan-committee/')) return { c: CommitteeDetail, p: { id: seg(1) } };
  if (p === '/admin/ref/opsi' || p.startsWith('/admin/ref/opsi/'))
    return { c: ReferencesPage, p: { source: 'opsi:' + (seg(3) || 'agama') } };
  if (p === '/admin/ref/wilayah') return { c: ReferencesPage, p: { source: 'wilayah' } };
  if (p === '/admin/ref/agunan') return { c: ReferencesPage, p: { source: 'agunan' } };
  if (p === '/admin/ref/laporan') return { c: ReferencesPage, p: { source: 'laporan' } };
  if (p === '/admin/ref/kantor') return { c: ReferencesPage, p: { source: 'kantor' } };
  if (p === '/admin/ref/ljk') return { c: ReferencesPage, p: { source: 'ljk' } };
  if (p === '/admin/ref/sektor') return { c: ReferencesPage, p: { source: 'sektor' } };
  if (p === '/admin/pengguna') return { c: UsersPage, p: {} };
  if (p === '/admin/audit') return { c: AuditPage, p: {} };
  return { c: NotFound, p: {} };
}

const current = computed(view);
</script>

<template>
  <div class="layout" :class="{ collapsed: !open }">
    <header class="topbar">
      <button class="icon" @click="open = !open" aria-label="Toggle menu">≡</button>
      <strong>Analisa Kredit</strong>
      <div class="spacer"></div>
      <span class="muted">{{ user?.nama }}</span>
      <span class="badge">{{ user?.role }}</span>
      <button @click="logout()">Keluar</button>
    </header>

    <aside class="sidebar">
      <a
        v-for="[label, href] in visibleNav"
        :key="href"
        data-link
        :href="href"
        :class="{ active: route.path === href || route.path.startsWith(href + '/') }"
        >{{ label }}</a
      >
      <template v-if="isAdmin() || user?.role === 'AUDITOR'">
        <div class="section">ADMIN</div>
        <a data-link href="/admin/ref/opsi/agama" :class="{ active: route.path.startsWith('/admin/ref/opsi') }">Referensi Opsi</a>
        <a data-link href="/admin/ref/wilayah" :class="{ active: route.path.startsWith('/admin/ref/wilayah') }">Wilayah</a>
        <a data-link href="/admin/ref/agunan" :class="{ active: route.path.startsWith('/admin/ref/agunan') }">Jenis Agunan</a>
        <a data-link href="/admin/ref/laporan" :class="{ active: route.path.startsWith('/admin/ref/laporan') }">Katalog Laporan</a>
        <a data-link href="/admin/ref/kantor" :class="{ active: route.path.startsWith('/admin/ref/kantor') }">Kantor</a>
        <a data-link href="/admin/ref/ljk" :class="{ active: route.path.startsWith('/admin/ref/ljk') }">LJK</a>
        <a data-link href="/admin/ref/sektor" :class="{ active: route.path.startsWith('/admin/ref/sektor') }">Sektor</a>
        <a data-link href="/admin/pengguna" :class="{ active: route.path.startsWith('/admin/pengguna') }">Pengguna</a>
        <a data-link href="/admin/audit" :class="{ active: route.path.startsWith('/admin/audit') }">Audit</a>
      </template>
    </aside>

    <main class="content">
      <component :is="current.c" v-bind="current.p" />
    </main>
  </div>
</template>

<style scoped>
.layout {
  display: grid;
  grid-template-columns: var(--sidebar) 1fr;
  grid-template-rows: 52px 1fr;
  grid-template-areas: 'top top' 'side content';
  min-height: 100vh;
}
.layout.collapsed {
  grid-template-columns: 0 1fr;
}
.layout.collapsed .sidebar {
  display: none;
}
.topbar {
  grid-area: top;
  display: flex;
  align-items: center;
  gap: 0.6rem;
  background: #fff;
  border-bottom: 1px solid var(--border);
  padding: 0 0.8rem;
}
.topbar .icon {
  border: none;
  font-size: 1.2rem;
}
.sidebar {
  grid-area: side;
  background: #fff;
  border-right: 1px solid var(--border);
  padding: 0.6rem;
  overflow-y: auto;
}
.sidebar a {
  display: block;
  padding: 0.5rem 0.6rem;
  border-radius: var(--radius);
  color: var(--text);
  text-decoration: none;
  font-size: 0.9rem;
}
.sidebar a:hover {
  background: #f0f4f9;
}
.sidebar a.active {
  background: #e8eef6;
  color: var(--primary);
  font-weight: 600;
}
.section {
  margin: 0.8rem 0.6rem 0.3rem;
  font-size: 0.7rem;
  letter-spacing: 0.06em;
  color: var(--muted);
}
.content {
  grid-area: content;
  padding: 1rem;
  overflow-y: auto;
}
@media (max-width: 1024px) {
  .layout {
    grid-template-columns: 0 1fr;
  }
  .sidebar {
    display: none;
  }
}
</style>
