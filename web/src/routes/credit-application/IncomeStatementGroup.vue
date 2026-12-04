<script setup>
import { formatRupiah } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';

defineProps({
  g: { type: Object, required: true },
  items: { type: Array, default: () => [] },
  editable: Boolean,
  busy: Boolean,
  itemBeingEdited: { type: Object, default: null },
  itemBeingAdded: { type: Object, default: null },
  onAdd: { type: Function, default: () => {} },
  onEdit: { type: Function, default: () => {} },
  onDelete: { type: Function, default: () => {} },
  onSaveEdit: { type: Function, default: () => {} },
  onCancelEdit: { type: Function, default: () => {} },
  onSaveAdd: { type: Function, default: () => {} },
  onCancelAdd: { type: Function, default: () => {} }
});
</script>

<template>
  <div class="panel">
    <div class="row">
      <h3>{{ g.title }}</h3>
      <div class="spacer"></div>
      <button v-if="editable" :disabled="busy" @click="onAdd(g.kind, g.group)">+ Tambah</button>
    </div>
    <table class="table">
      <thead>
        <tr><th>Jenis Transaksi</th><th>Keterangan</th><th class="money">Nominal</th><th>Aksi</th></tr>
      </thead>
      <tbody>
        <template v-for="it in items" :key="it.id">
          <tr v-if="itemBeingEdited && itemBeingEdited.id === it.id">
            <td><input v-model="itemBeingEdited.coa1" /></td>
            <td><input v-model="itemBeingEdited.keterangan" /></td>
            <td><MoneyInput v-model="itemBeingEdited.nominal" /></td>
            <td class="row">
              <button class="primary" :disabled="busy" @click="onSaveEdit">Simpan</button>
              <button @click="onCancelEdit">Batal</button>
            </td>
          </tr>
          <tr v-else>
            <td>{{ it.coa1 }}</td>
            <td>{{ it.keterangan }}</td>
            <td class="money">{{ formatRupiah(it.nominal) }}</td>
            <td class="row">
              <template v-if="editable">
                <button @click="onEdit(it)">Ubah</button>
                <button class="danger" :disabled="busy" @click="onDelete(it)">Hapus</button>
              </template>
            </td>
          </tr>
        </template>
        <tr v-if="itemBeingAdded && itemBeingAdded.jenis === g.kind && itemBeingAdded.kelompok === g.group">
          <td><input v-model="itemBeingAdded.coa1" placeholder="Jenis transaksi" /></td>
          <td><input v-model="itemBeingAdded.keterangan" placeholder="Keterangan" /></td>
          <td><MoneyInput v-model="itemBeingAdded.nominal" /></td>
          <td class="row">
            <button class="primary" :disabled="busy" @click="onSaveAdd">Simpan</button>
            <button @click="onCancelAdd">Batal</button>
          </td>
        </tr>
        <tr
          v-if="
            !items.length &&
            !(itemBeingAdded && itemBeingAdded.jenis === g.kind && itemBeingAdded.kelompok === g.group)
          "
        >
          <td colspan="4" class="muted">Belum ada data.</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
