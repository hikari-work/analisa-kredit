<script setup>
import { ref, computed, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can } from '../../lib/session.js';
import { formatRupiah, formatPercent, formatDate, formatIsoDatesInText } from '../../lib/format.js';
import CollateralForm from './CollateralForm.vue';
import CollateralPhoto from './CollateralPhoto.vue';

const DATE_FIELDS = new Set([
  'tanggal_sertifikat',
  'tanggal_ukur',
  'tanggal_penilaian_kjpp',
  'masa_berlaku_stnk',
  'tanggal',
  'jatuh_tempo',
  'tanggal_terbit',
  'tanggal_blokir',
  'sk_tanggal'
]);

function displayDetail(key, value) {
  if (Array.isArray(value)) return value.join(', ');
  if (DATE_FIELDS.has(key)) return formatDate(value) || String(value);
  return String(value);
}

const props = defineProps({ creditId: { type: String, default: '' } });

const items = ref([]);
const totals = ref(null);
const loading = ref(true);
const adding = ref(false);
const photoId = ref('');
const detailId = ref('');
const detail = ref(null);
const detailFailed = ref(false);

const canEdit = computed(() => can(['AO']));
const hasDeviation = computed(() => totals.value?.deviasi_ltv === true);

watch(
  () => props.creditId,
  (id) => {
    if (id) load();
  },
  { immediate: true }
);

async function load() {
  loading.value = true;
  try {
    const r = await api.get(
      `/permohonan/${encodeURIComponent(props.creditId)}/agunan` + qs({ per_page: 200 })
    );
    items.value = r.items || [];
    totals.value = r;
  } catch (e) {
    showError(e);
  } finally {
    loading.value = false;
  }
}

async function toggleDetail(row) {
  if (detailId.value === row.id_agunan) {
    detailId.value = '';
    detail.value = null;
    return;
  }
  detailId.value = row.id_agunan;
  detail.value = null;
  detailFailed.value = false;
  try {
    detail.value = await api.get('/agunan/' + encodeURIComponent(row.id_agunan));
  } catch (e) {
    detailFailed.value = true;
    showError(e);
  }
}

async function unlink(row) {
  if (!confirm(`Lepas agunan ${row.id_agunan} dari kredit ini?`)) return;
  try {
    await api.del(
      `/permohonan/${encodeURIComponent(props.creditId)}/agunan/${encodeURIComponent(row.id_agunan)}`
    );
    showToast('Relasi diputus.');
    load();
  } catch (e) {
    showError(e);
  }
}

async function deleteCollateral(row) {
  if (!confirm(`Hapus agunan ${row.id_agunan}?`)) return;
  try {
    await api.del('/agunan/' + encodeURIComponent(row.id_agunan));
    showToast('Agunan dihapus.');
    detailId.value = '';
    detail.value = null;
    load();
  } catch (e) {
    if (e.status === 409) showToast('Hapus relasi terlebih dahulu.', 'error', 6000);
    else showError(e);
  }
}

function finishedAdding() {
  adding.value = false;
  load();
}
</script>

<template>
  <CollateralForm v-if="adding" :credit-id="creditId" :on-close="finishedAdding" />

  <div class="panel">
    <div class="row">
      <h2>DAFTAR AGUNAN</h2>
      <span class="spacer"></span>
      <button v-if="canEdit" class="primary" type="button" @click="adding = true">+ Tambah Agunan</button>
    </div>

    <div v-if="totals" class="grid cols-4" style="margin: 0.75rem 0">
      <div>
        <div class="muted lbl">Total Nilai Pasar</div>
        <strong class="money">{{ formatRupiah(totals.total_nilai_pasar) }}</strong>
      </div>
      <div>
        <div class="muted lbl">Total Nilai Bank</div>
        <strong class="money">{{ formatRupiah(totals.total_nilai_bank) }}</strong>
      </div>
      <div>
        <div class="muted lbl">Total Diagunkan</div>
        <strong class="money">{{ formatRupiah(totals.total_nilai_diagunkan) }}</strong>
      </div>
      <div>
        <div class="muted lbl">Plafon</div>
        <strong class="money">{{ formatRupiah(totals.plafon) }}</strong>
      </div>
      <div>
        <div class="muted lbl">LTV</div>
        <strong>{{ formatPercent(totals.ltv) }}</strong>
        <span v-if="hasDeviation" class="badge danger">DEVIASI LTV</span>
      </div>
    </div>

    <p v-if="loading" class="muted">Memuat…</p>
    <p v-else-if="items.length === 0" class="muted">Belum ada agunan.</p>
    <table v-else class="table">
      <thead>
        <tr>
          <th>#</th>
          <th>Agunan</th>
          <th class="money">Nilai BSY Pasar-Bank</th>
          <th class="money">Appraisal Pasar-Likuidasi</th>
          <th class="money">Diagunkan</th>
          <th>Paripasu</th>
          <th>Foto</th>
          <th>Aksi</th>
        </tr>
      </thead>
      <tbody>
        <template v-for="(row, i) in items" :key="row.id_agunan">
          <tr>
            <td>{{ i + 1 }}</td>
            <td>
              <strong>{{ row.nama_jenis }}</strong>
              <div class="muted lbl">{{ row.id_agunan }}</div>
              <div class="muted">{{ formatIsoDatesInText(row.ringkasan) }}</div>
            </td>
            <td class="money">{{ formatRupiah(row.nilai_pasar) }} / {{ formatRupiah(row.nilai_bank) }}</td>
            <td class="money">
              {{ formatRupiah(row.nilai_appraisal_pasar) }} / {{ formatRupiah(row.nilai_appraisal_likuidasi) }}
            </td>
            <td class="money">{{ formatRupiah(row.nilai_diagunkan) }}</td>
            <td>
              <span v-if="row.paripasu" class="badge warn">YA</span><template v-else>Tidak</template>
            </td>
            <td><span class="badge">Foto ({{ row.jumlah_foto }})</span></td>
            <td>
              <button type="button" @click="toggleDetail(row)">{{ detailId === row.id_agunan ? 'Tutup' : 'Detail' }}</button>
              <button type="button" @click="photoId = photoId === row.id_agunan ? '' : row.id_agunan">
                {{ photoId === row.id_agunan ? 'Tutup Foto' : 'Foto' }}
              </button>
              <template v-if="canEdit">
                <button type="button" @click="unlink(row)">Lepas</button>
                <button type="button" class="danger" @click="deleteCollateral(row)">Hapus</button>
              </template>
            </td>
          </tr>
          <tr v-if="detailId === row.id_agunan">
            <td colspan="8">
              <p v-if="detailFailed" class="muted">Gagal memuat detail agunan.</p>
              <div v-else-if="detail" class="grid cols-2">
                <div>
                  <h3>Detail Agunan</h3>
                  <table class="table">
                    <tbody>
                      <template v-for="[k, v] in Object.entries(detail.detail || {})" :key="k">
                        <tr v-if="v !== null && v !== '' && !(Array.isArray(v) && v.length === 0)">
                          <td class="muted">{{ k.replaceAll('_', ' ') }}</td>
                          <td>{{ displayDetail(k, v) }}</td>
                        </tr>
                      </template>
                    </tbody>
                  </table>
                </div>
                <div>
                  <h3>Relasi</h3>
                  <table class="table">
                    <tbody>
                      <template v-for="r in detail.relasi || []" :key="r.id_kredit">
                        <tr><td class="muted">Kredit</td><td>{{ r.id_kredit }}</td></tr>
                        <tr><td class="muted">Nilai diagunkan</td><td class="money">{{ formatRupiah(r.nilai_diagunkan) }}</td></tr>
                        <tr><td class="muted">Pengikatan</td><td>{{ r.pengikatan }}</td></tr>
                        <tr><td class="muted">Peringkat</td><td>{{ r.peringkat ?? '—' }}</td></tr>
                        <tr><td class="muted">Nilai pengikatan</td><td class="money">{{ formatRupiah(r.nilai_pengikatan) }}</td></tr>
                        <tr><td class="muted">Notaris</td><td>{{ r.notaris || '—' }}</td></tr>
                        <tr><td class="muted">Penjamin</td><td>{{ r.id_penjamin || '—' }}</td></tr>
                      </template>
                    </tbody>
                  </table>
                </div>
              </div>
              <p v-else class="muted">Memuat…</p>
            </td>
          </tr>
        </template>
      </tbody>
    </table>
  </div>

  <CollateralPhoto v-if="photoId" :credit-id="creditId" :collateral-id="photoId" :on-close="() => (photoId = '')" />
</template>

<style scoped>
.lbl {
  font-size: 0.8rem;
}
</style>
