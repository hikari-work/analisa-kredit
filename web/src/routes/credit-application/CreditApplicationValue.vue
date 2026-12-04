<script setup>
import { formatRupiah, formatDate } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';
import DateInput from '../../components/DateInput.vue';

defineProps({
  f: { type: Object, required: true },
  calc: { type: Object, required: true }
});
</script>

<template>
  <div class="panel">
    <h2>Nilai</h2>
    <div class="grid cols-2">
      <div class="field">
        <label for="pm-plafon">Plafon</label>
        <MoneyInput id="pm-plafon" v-model="f.plafon" required />
      </div>
      <div class="field">
        <label for="pm-jw">Jangka Waktu (bulan)</label>
        <input id="pm-jw" type="number" min="1" max="600" v-model="f.jangka_waktu" required />
      </div>
      <div class="field">
        <label for="pm-bunga">Suku Bunga (%)</label>
        <input id="pm-bunga" type="number" min="0" max="100" step="any" v-model="f.suku_bunga" required />
      </div>
      <div class="field">
        <label for="pm-provisi">Provisi (%)</label>
        <input id="pm-provisi" type="number" min="0" max="100" step="any" v-model="f.provisi" required />
      </div>
      <div class="field">
        <label for="pm-np">Nominal Provisi</label>
        <input id="pm-np" :value="formatRupiah(calc.nominal_provisi)" readonly class="money" />
      </div>
      <div class="field">
        <label for="pm-real">Tgl. Realisasi</label>
        <DateInput id="pm-real" v-model="f.realisasi" />
      </div>
      <div class="field">
        <label for="pm-jt">Tgl. Jth. Tempo</label>
        <input id="pm-jt" :value="formatDate(calc.jatuh_tempo)" readonly />
      </div>
      <div class="field">
        <label for="pm-ba">By. Administrasi</label>
        <MoneyInput id="pm-ba" v-model="f.biaya_administrasi" />
      </div>
      <div class="field">
        <label for="pm-ab">Angsuran Bunga</label>
        <input id="pm-ab" :value="formatRupiah(calc.angsuran_bunga)" readonly class="money" />
      </div>
      <div class="field">
        <label for="pm-ap">Angsuran Pokok</label>
        <input id="pm-ap" :value="formatRupiah(calc.angsuran_pokok)" readonly class="money" />
      </div>
      <div class="field">
        <label for="pm-ja">Jumlah Angsuran</label>
        <input id="pm-ja" :value="formatRupiah(calc.jumlah_angsuran)" readonly class="money" />
      </div>
    </div>
  </div>
</template>
