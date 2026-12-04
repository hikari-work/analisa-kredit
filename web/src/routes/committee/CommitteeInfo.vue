<script setup>
import { formatRupiah, formatPercent, formatDate } from '../../lib/format.js';

defineProps({ data: { type: Object, required: true } });
</script>

<template>
  <div class="panel stack">
    <h2>1. Identitas</h2>
    <dl class="kv">
      <dt>Nama</dt><dd>{{ data.debitur.nama || '-' }}</dd>
      <dt>ID Debitur</dt><dd>{{ data.debitur.id_debitur || '-' }}</dd>
      <dt>ID Kredit</dt><dd>{{ data.id_kredit }}</dd>
      <dt>Alamat</dt><dd>{{ data.debitur.alamat || '-' }}</dd>
    </dl>
  </div>

  <div class="panel stack">
    <h2>2. Informasi Pekerjaan</h2>
    <dl class="kv">
      <dt>Uraian Usaha</dt><dd>{{ data.pekerjaan.uraian || '-' }}</dd>
      <dt>Lama (tahun)</dt><dd>{{ data.pekerjaan.lama_tahun ?? '-' }}</dd>
    </dl>
  </div>

  <div class="panel stack">
    <h2>3. Informasi Pinjaman</h2>
    <dl class="kv">
      <dt>Tgl Permohonan</dt><dd>{{ formatDate(data.pinjaman.tanggal_ajuan) || '-' }}</dd>
      <dt>Produk</dt><dd>{{ data.pinjaman.produk || '-' }}</dd>
      <dt>Status Pinjaman</dt><dd>{{ data.pinjaman.status_pinjaman || '-' }}</dd>
      <dt>Plafon</dt><dd>{{ formatRupiah(data.pinjaman.plafon) || '-' }}</dd>
      <dt>Jangka Waktu</dt><dd>{{ data.pinjaman.jangka_waktu }} bln</dd>
      <dt>Suku Bunga</dt><dd>{{ formatPercent(data.pinjaman.suku_bunga) || '-' }}</dd>
      <dt>Sistem Angsuran</dt><dd>{{ data.pinjaman.sistem_angsuran || '-' }}</dd>
      <dt>Provisi</dt><dd>{{ formatPercent(data.pinjaman.provisi) || '-' }}</dd>
      <dt>Tujuan Penggunaan</dt><dd>{{ data.pinjaman.tujuan_penggunaan || '-' }}</dd>
    </dl>
  </div>

  <div class="panel stack">
    <h2>4. Informasi Agunan</h2>
    <p v-if="data.agunan.length === 0" class="muted">-</p>
    <div v-else style="overflow-x: auto">
      <table class="table">
        <thead>
          <tr>
            <th>Uraian</th>
            <th>Pengikatan</th>
            <th class="money">Harga Pasar</th>
            <th class="money">Harga Bank</th>
            <th class="money">Penilai Pasar</th>
            <th class="money">Likuidasi</th>
            <th class="money">NJOP</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(a, i) in data.agunan" :key="i">
            <td>{{ a.uraian }}</td>
            <td>{{ a.internal.pengikatan || '-' }}</td>
            <td class="money">{{ formatRupiah(a.internal.harga_pasar) }}</td>
            <td class="money">{{ formatRupiah(a.internal.harga_bank) }}</td>
            <td class="money">{{ formatRupiah(a.penilai_independen.harga_pasar) }}</td>
            <td class="money">{{ formatRupiah(a.penilai_independen.harga_likuidasi) }}</td>
            <td class="money">{{ formatRupiah(a.informasi_lain.njop) }}</td>
          </tr>
        </tbody>
        <tfoot>
          <tr>
            <th colspan="2">Total</th>
            <th class="money">{{ formatRupiah(data.total_harga_pasar) }}</th>
            <th class="money">{{ formatRupiah(data.total_harga_bank) }}</th>
            <th colspan="3"></th>
          </tr>
        </tfoot>
      </table>
    </div>
  </div>

  <div class="panel stack">
    <h2>5. SLIK</h2>
    <p v-if="data.slik.baris.length === 0" class="muted">-</p>
    <div v-else style="overflow-x: auto">
      <table class="table">
        <thead>
          <tr>
            <th>LJK</th>
            <th class="money">Baki Debet</th>
            <th>JW</th>
            <th class="money">Angsuran</th>
            <th>Kolektibilitas</th>
            <th class="money">Tunggakan</th>
            <th>Keterangan</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(s, i) in data.slik.baris" :key="i">
            <td>{{ s.ljk }}</td>
            <td class="money">{{ formatRupiah(s.baki_debet) }}</td>
            <td>{{ s.jangka_waktu ?? '-' }}</td>
            <td class="money">{{ formatRupiah(s.angsuran) }}</td>
            <td>{{ s.kolektibilitas ?? '-' }}</td>
            <td class="money">{{ formatRupiah(s.tunggakan) }}</td>
            <td>{{ s.keterangan || '-' }}</td>
          </tr>
        </tbody>
        <tfoot>
          <tr>
            <th>Total</th>
            <th class="money">{{ formatRupiah(data.slik.total_baki_debet) }}</th>
            <th></th>
            <th class="money">{{ formatRupiah(data.slik.total_angsuran) }}</th>
            <th></th>
            <th class="money">{{ formatRupiah(data.slik.total_tunggakan) }}</th>
            <th></th>
          </tr>
        </tfoot>
      </table>
    </div>
  </div>

  <div class="panel stack">
    <h2>6. Penyimpangan / Deviasi Kebijakan</h2>
    <p v-if="data.deviasi.length === 0">Tidak ada penyimpangan / deviasi kebijakan.</p>
    <table v-else class="table">
      <thead>
        <tr><th>Penyimpangan</th><th>Ketentuan</th><th>Dasar Pertimbangan</th></tr>
      </thead>
      <tbody>
        <tr v-for="(d, i) in data.deviasi" :key="i">
          <td>{{ d.penyimpangan }}</td>
          <td>{{ d.ketentuan }}</td>
          <td>{{ d.dasar_pertimbangan }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
