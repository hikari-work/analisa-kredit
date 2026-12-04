<script setup>
import { formatRupiah } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';

defineProps({
  n: { type: Object, required: true },
  editable: Boolean,
  balanceSheet: { type: Object, default: null }
});
</script>

<template>
  <div class="grid cols-2">
    <div class="panel">
      <table class="table">
        <thead>
          <tr><th>Aktiva</th><th class="money">Nominal</th></tr>
        </thead>
        <tbody>
          <tr><td><label for="ak-kas">Kas</label></td><td><MoneyInput id="ak-kas" v-model="n.aktiva_kas" :disabled="!editable" /></td></tr>
          <tr><td><label for="ak-bank">Simpanan di Bank</label></td><td><MoneyInput id="ak-bank" v-model="n.aktiva_simpanan_di_bank" :disabled="!editable" /></td></tr>
          <tr><td><label for="ak-piutang">Piutang</label></td><td><MoneyInput id="ak-piutang" v-model="n.aktiva_piutang" :disabled="!editable" /></td></tr>
          <tr><td><label for="ak-persediaan">Persediaan</label></td><td><MoneyInput id="ak-persediaan" v-model="n.aktiva_persediaan" :disabled="!editable" /></td></tr>
          <tr><td><label for="ak-lainnya">Lainnya</label></td><td><MoneyInput id="ak-lainnya" v-model="n.aktiva_lainnya" :disabled="!editable" /></td></tr>
          <tr><td>Total Aktiva Lancar</td><td class="money">{{ formatRupiah(balanceSheet?.aktiva?.lancar_total) }}</td></tr>
          <tr><td><label for="ak-aset">Aset Tetap</label></td><td><MoneyInput id="ak-aset" v-model="n.aktiva_aset_tetap" :disabled="!editable" /></td></tr>
          <tr><td><label for="ak-penyusutan">Penyusutan</label></td><td><MoneyInput id="ak-penyusutan" v-model="n.aktiva_aset_tetap_penyusutan" :disabled="!editable" /></td></tr>
          <tr><td>Total Aktiva Tetap</td><td class="money">{{ formatRupiah(balanceSheet?.aktiva?.aset_tetap_total) }}</td></tr>
          <tr><td><strong>Total Aktiva</strong></td><td class="money"><strong>{{ formatRupiah(balanceSheet?.aktiva?.total) }}</strong></td></tr>
        </tbody>
      </table>
    </div>
    <div class="panel">
      <table class="table">
        <thead>
          <tr><th>Pasiva</th><th class="money">Nominal</th></tr>
        </thead>
        <tbody>
          <tr><td><label for="pv-usaha">Hutang Usaha</label></td><td><MoneyInput id="pv-usaha" v-model="n.pasiva_hutang_usaha" :disabled="!editable" /></td></tr>
          <tr><td><label for="pv-bank">Pinjaman di Bank</label></td><td><MoneyInput id="pv-bank" v-model="n.pasiva_hutang_bank" :disabled="!editable" /></td></tr>
          <tr><td>Total Hutang</td><td class="money">{{ formatRupiah(balanceSheet?.pasiva?.total_hutang) }}</td></tr>
          <tr><td><label for="pv-modal">Modal</label></td><td><MoneyInput id="pv-modal" v-model="n.pasiva_modal" :disabled="!editable" /></td></tr>
          <tr><td><label for="pv-rugi">Laba/Rugi (Tahun Sebelumnya)</label></td><td><MoneyInput id="pv-rugi" v-model="n.pasiva_rugi_laba_tahun_sebelumnya" :disabled="!editable" /></td></tr>
          <tr><td>Laba/Rugi Berjalan</td><td class="money">{{ formatRupiah(balanceSheet?.pasiva?.laba_rugi_tahun_berjalan) }}</td></tr>
          <tr><td>Total Modal</td><td class="money">{{ formatRupiah(balanceSheet?.pasiva?.total_modal) }}</td></tr>
          <tr><td><strong>Total Pasiva</strong></td><td class="money"><strong>{{ formatRupiah(balanceSheet?.pasiva?.total) }}</strong></td></tr>
          <tr>
            <td><strong>Selisih</strong></td>
            <td class="money">
              <span v-if="balanceSheet && Number(balanceSheet.selisih) !== 0" class="field-error">{{ formatRupiah(balanceSheet.selisih) }}</span>
              <template v-else>{{ formatRupiah(balanceSheet?.selisih) }}</template>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
