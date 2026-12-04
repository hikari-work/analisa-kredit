<script setup>
import { reactive, ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { api, qs } from '../../lib/api.js';
import { isAdmin } from '../../lib/session.js';
import { showError, showToast } from '../../lib/toast.js';
import { formatDate } from '../../lib/format.js';
import CreditApplicationValue from './CreditApplicationValue.vue';
import MoneyInput from '../../components/MoneyInput.vue';
import SearchSelect from '../../components/SearchSelect.vue';
import DateInput from '../../components/DateInput.vue';

const props = defineProps({
  initial: { type: Object, default: null },
  onDone: { type: Function, default: () => {} },
  onCancel: { type: Function, default: () => {} }
});

const editing = computed(() => !!props.initial);
const DOMAINS = [
  'status_pinjaman',
  'sistem_angsuran',
  'tipe_kredit',
  'jenis_penggunaan',
  'angsuran_via',
  'kewenangan',
  'agunan_ltv',
  'kode_linkage'
];

function s(v) {
  return v === null || v === undefined ? '' : String(v);
}

const f = reactive({
  id_debitur: props.initial?.cif || '',
  status_pinjaman: s(props.initial?.status_pinjaman) || '1',
  kredit_ke: props.initial?.kredit_ke ?? 1,
  fasilitas_ke: props.initial?.fasilitas_ke ?? 1,
  sistem_angsuran: props.initial?.sistem_angsuran || 'flat',
  nominal_ajuan: props.initial?.nominal_ajuan ?? null,
  tipe_kredit: s(props.initial?.tipe_kredit) || '1',
  harga_pertanggungan: props.initial?.harga_pertanggungan ?? null,
  jenis_penggunaan: s(props.initial?.jenis_penggunaan) || '10',
  tujuan_penggunaan: props.initial?.tujuan_penggunaan || '',
  plafon: props.initial?.plafon ?? null,
  jangka_waktu: props.initial?.jangka_waktu ?? 12,
  suku_bunga: props.initial?.suku_bunga ?? 0,
  provisi: props.initial?.provisi ?? 0,
  realisasi: props.initial?.realisasi || '',
  biaya_administrasi: props.initial?.biaya_administrasi ?? null,
  ao: props.initial?.ao || '',
  angsuran_via: s(props.initial?.angsuran_via) || '1',
  nomor_rekening: props.initial?.nomor_rekening || '',
  nomor_unit: props.initial?.nomor_unit || '',
  tanggal_pensiun: props.initial?.tanggal_pensiun || '',
  kode_linkage: props.initial?.kode_linkage || '',
  kode_obligor: props.initial?.kode_obligor || '',
  agunan_ltv: s(props.initial?.agunan_ltv),
  sumber_dana_pelunasan: props.initial?.sumber_dana_pelunasan || '',
  asuransi_jiwa: props.initial?.asuransi_jiwa ?? 0,
  pengadilan_negeri: props.initial?.pengadilan_negeri || '',
  kewenangan: s(props.initial?.kewenangan) || '10',
  nomor_persetujuan_kredit: props.initial?.nomor_persetujuan_kredit || '',
  tanggal_persetujuan_kredit: props.initial?.tanggal_persetujuan_kredit || '',
  kode_kantor: ''
});

const refs = ref({});
const aoList = ref([]);
const unitList = ref([]);
const officeList = ref([]);
const busy = ref(false);

const calc = reactive({
  nominal_provisi: props.initial?.nominal_provisi ?? null,
  angsuran_bunga: props.initial?.angsuran_bunga ?? null,
  angsuran_pokok: props.initial?.angsuran_pokok ?? null,
  jumlah_angsuran: props.initial?.jumlah_angsuran ?? null,
  jatuh_tempo: props.initial?.jatuh_tempo ?? null
});

const debtorLabel = ref(props.initial?.cif || '');

const typeNumber = computed(() => Number(f.tipe_kredit));
const showPrice = computed(
  () =>
    typeNumber.value === 4 ||
    typeNumber.value === 5 ||
    (typeNumber.value === 7 && f.status_pinjaman !== '1' && f.status_pinjaman !== '5')
);
const priceLabel = computed(() => (typeNumber.value === 7 ? 'Nominal Penerimaan' : 'Harga Pertanggungan'));
const via = computed(() => Number(f.angsuran_via));
const sdpRequired = computed(() => f.sistem_angsuran === 'bt' || f.sistem_angsuran === 'rc');

function ltvOptions() {
  const all = refs.value.agunan_ltv || [];
  if (typeNumber.value === 2) return all.filter((o) => o.kode === '1' || o.kode === '2');
  if (typeNumber.value === 3) return all.filter((o) => o.kode === '3');
  if (typeNumber.value === 7) return all.filter((o) => o.kode === '4');
  return all;
}

function aoOptions() {
  if (f.ao && !aoList.value.some((o) => o.id === f.ao)) return [{ id: f.ao, nama: f.ao }, ...aoList.value];
  return aoList.value;
}

function unitOptions() {
  if (f.nomor_unit && !unitList.value.some((o) => o.id === f.nomor_unit))
    return [{ id: f.nomor_unit, nama: f.nomor_unit }, ...unitList.value];
  return unitList.value;
}

function onType(e) {
  f.tipe_kredit = e.target.value;
  if (f.agunan_ltv && !ltvOptions().some((o) => o.kode === f.agunan_ltv)) f.agunan_ltv = '';
}

onMounted(async () => {
  const results = await Promise.allSettled(DOMAINS.map((d) => api.get('/ref/opsi/' + d)));
  const next = {};
  results.forEach((r, i) => {
    next[DOMAINS[i]] = r.status === 'fulfilled' ? r.value.items || [] : [];
  });
  refs.value = next;

  const [ao, unit] = await Promise.allSettled([api.get('/ref/ao'), api.get('/ref/unit')]);
  if (ao.status === 'fulfilled') aoList.value = ao.value || [];
  if (unit.status === 'fulfilled') unitList.value = unit.value || [];

  if (!editing.value && isAdmin()) {
    try {
      const officeResponse = await api.get('/ref/kantor');
      officeList.value = officeResponse.items || [];
    } catch {
      officeList.value = [];
    }
  }
});

function searchDebtors(term) {
  return api.get('/debitur' + qs({ format: 'select2', q: term }));
}

function selectDebtor(d) {
  f.id_debitur = d.id;
  debtorLabel.value = d.text;
}

let timer = null;
let seq = 0;

function scheduleCalc() {
  const creditLimit = f.plafon;
  const provision = f.provisi;
  const termMonths = f.jangka_waktu;
  const interestRate = f.suku_bunga;
  const system = f.sistem_angsuran;
  const disbursement = f.realisasi;
  clearTimeout(timer);
  const my = ++seq;
  timer = setTimeout(async () => {
    const creditLimitValue = Number(creditLimit);
    const termValue = Number(termMonths);
    const interestValue = Number(interestRate);
    const jobs = [];
    if (creditLimitValue > 0) {
      jobs.push(
        api
          .get('/permohonan/kalkulasi/provisi' + qs({ plafon: creditLimitValue, provisi: Number(provision) || 0 }))
          .then((r) => ({ k: 'provision', r }))
          .catch(() => null)
      );
    }
    if (creditLimitValue > 0 && termValue >= 1 && termValue <= 600 && interestValue >= 0 && interestValue <= 100 && system) {
      jobs.push(
        api
          .get(
            '/permohonan/kalkulasi/angsuran' +
              qs({ plafon: creditLimitValue, jangka_waktu: termValue, suku_bunga: interestValue, sistem_angsuran: system })
          )
          .then((r) => ({ k: 'installment', r }))
          .catch(() => null)
      );
    }
    if (disbursement && termValue >= 1 && termValue <= 600) {
      jobs.push(
        api
          .get('/permohonan/kalkulasi/jatuh-tempo' + qs({ realisasi: disbursement, jangka_waktu: termValue }))
          .then((r) => ({ k: 'dueDate', r }))
          .catch(() => null)
      );
    }
    const out = await Promise.all(jobs);
    if (my !== seq) return;
    for (const o of out) {
      if (!o) continue;
      if (o.k === 'provision') calc.nominal_provisi = o.r.nominal_provisi;
      if (o.k === 'installment') {
        calc.angsuran_bunga = o.r.angsuran_bunga;
        calc.angsuran_pokok = o.r.angsuran_pokok;
        calc.jumlah_angsuran = o.r.jumlah_angsuran;
      }
      if (o.k === 'dueDate') calc.jatuh_tempo = o.r.jatuh_tempo;
    }
  }, 350);
}

watch(
  () => [f.plafon, f.provisi, f.jangka_waktu, f.suku_bunga, f.sistem_angsuran, f.realisasi],
  scheduleCalc,
  { immediate: true }
);

onUnmounted(() => clearTimeout(timer));

function text(v) {
  const t = (v || '').trim();
  return t === '' ? null : t;
}

function body() {
  const b = {
    id_debitur: f.id_debitur.trim(),
    status_pinjaman: Number(f.status_pinjaman),
    kredit_ke: Number(f.kredit_ke),
    fasilitas_ke: Number(f.fasilitas_ke),
    sistem_angsuran: f.sistem_angsuran,
    nominal_ajuan: f.nominal_ajuan,
    tipe_kredit: Number(f.tipe_kredit),
    harga_pertanggungan: showPrice.value ? (f.harga_pertanggungan ?? null) : null,
    jenis_penggunaan: Number(f.jenis_penggunaan),
    tujuan_penggunaan: f.tujuan_penggunaan.trim(),
    plafon: f.plafon,
    jangka_waktu: Number(f.jangka_waktu),
    suku_bunga: Number(f.suku_bunga),
    provisi: Number(f.provisi),
    realisasi: f.realisasi || null,
    biaya_administrasi: f.biaya_administrasi ?? 0,
    ao: f.ao,
    angsuran_via: Number(f.angsuran_via),
    nomor_rekening: via.value === 2 ? text(f.nomor_rekening) : null,
    nomor_unit: via.value === 3 ? text(f.nomor_unit) : null,
    tanggal_pensiun: via.value === 3 ? f.tanggal_pensiun || null : null,
    kode_linkage: f.kode_linkage || null,
    kode_obligor: text(f.kode_obligor),
    agunan_ltv: f.agunan_ltv === '' ? null : Number(f.agunan_ltv),
    sumber_dana_pelunasan: sdpRequired.value ? text(f.sumber_dana_pelunasan) : null,
    asuransi_jiwa: Number(f.asuransi_jiwa),
    pengadilan_negeri: text(f.pengadilan_negeri),
    kewenangan: Number(f.kewenangan),
    nomor_persetujuan_kredit: text(f.nomor_persetujuan_kredit),
    tanggal_persetujuan_kredit: f.tanggal_persetujuan_kredit || null
  };
  if (!editing.value && isAdmin() && f.kode_kantor) b.kode_kantor = f.kode_kantor;
  return b;
}

async function submit(e) {
  if (e) e.preventDefault();
  if (!f.id_debitur.trim()) {
    showError({ message: 'Debitur wajib dipilih.' });
    return;
  }
  busy.value = true;
  try {
    const res = editing.value
      ? await api.patch('/permohonan/' + encodeURIComponent(props.initial.id_kredit), body())
      : await api.post('/permohonan', body());
    showToast('Permohonan disimpan.');
    props.onDone(res);
  } catch (err) {
    showError(err);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="grid cols-2" style="align-items: start">
    <div class="panel">
      <h2>Kredit</h2>

      <div class="field">
        <template v-if="f.id_debitur">
          <label>Debitur</label>
          <div class="row">
            <strong>{{ debtorLabel || f.id_debitur }}</strong>
            <div class="spacer"></div>
            <a data-link :href="'/debitur/' + f.id_debitur">Profil</a>
            <button type="button" @click="f.id_debitur = ''; debtorLabel = ''">Ganti</button>
          </div>
        </template>
        <SearchSelect
          v-else
          id="pm-debitur"
          label="Debitur"
          placeholder="Cari nama / CIF debitur (min. 2 karakter)"
          :search="searchDebtors"
          :on-select="selectDebtor"
        />
      </div>

      <div v-if="editing" class="grid cols-2">
        <div class="field">
          <label for="pm-id">No. Aplikasi</label>
          <input id="pm-id" :value="initial.id_kredit" readonly />
        </div>
        <div class="field">
          <label for="pm-tgl">Tgl. Ajuan</label>
          <input id="pm-tgl" :value="formatDate(initial.tanggal_ajuan)" readonly />
        </div>
      </div>

      <div class="grid cols-2">
        <div class="field">
          <label for="pm-sp">Status Pinjaman</label>
          <select id="pm-sp" v-model="f.status_pinjaman" required>
            <option v-for="o in refs.status_pinjaman || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="pm-sa">Sistem Angsuran</label>
          <select id="pm-sa" v-model="f.sistem_angsuran" required>
            <option v-for="o in refs.sistem_angsuran || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="pm-kk">Kredit ke</label>
          <input id="pm-kk" type="number" min="1" v-model="f.kredit_ke" required />
        </div>
        <div class="field">
          <label for="pm-fk">Fasilitas ke</label>
          <input id="pm-fk" type="number" min="1" v-model="f.fasilitas_ke" required />
        </div>
        <div class="field">
          <label for="pm-na">Nominal Ajuan</label>
          <MoneyInput id="pm-na" v-model="f.nominal_ajuan" required />
        </div>
        <div class="field">
          <label for="pm-tk">Tipe Kredit</label>
          <select id="pm-tk" :value="f.tipe_kredit" @change="onType" required>
            <option v-for="o in refs.tipe_kredit || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div v-if="showPrice" class="field">
          <label for="pm-hp">{{ priceLabel }}</label>
          <MoneyInput id="pm-hp" v-model="f.harga_pertanggungan" />
        </div>
        <div class="field">
          <label for="pm-jp">Jenis Penggunaan</label>
          <select id="pm-jp" v-model="f.jenis_penggunaan" required>
            <option v-for="o in refs.jenis_penggunaan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
      </div>

      <div class="field">
        <label for="pm-tp">Tujuan Penggunaan</label>
        <textarea id="pm-tp" rows="2" v-model="f.tujuan_penggunaan" required></textarea>
      </div>
    </div>

    <CreditApplicationValue :f="f" :calc="calc" />
    <div class="panel" style="grid-column: 1 / -1">
      <h2>Pelaksanaan</h2>
      <div class="grid cols-3">
        <div class="field">
          <label for="pm-ao">Account Officer</label>
          <select id="pm-ao" v-model="f.ao" required>
            <option value="">-- Pilih --</option>
            <option v-for="o in aoOptions()" :key="o.id" :value="o.id">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="pm-via">Angsuran Via</label>
          <select id="pm-via" v-model="f.angsuran_via" required>
            <option v-for="o in refs.angsuran_via || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div v-if="via === 2" class="field">
          <label for="pm-rek">Nomor Rekening</label>
          <input id="pm-rek" v-model="f.nomor_rekening" required />
        </div>
        <template v-if="via === 3">
          <div class="field">
            <label for="pm-unit">Kantor Dinas</label>
            <select id="pm-unit" v-model="f.nomor_unit" required>
              <option value="">-- Pilih --</option>
              <option v-for="o in unitOptions()" :key="o.id" :value="o.id">{{ o.id }} - {{ o.nama }}</option>
            </select>
          </div>
          <div class="field">
            <label for="pm-pensiun">Tanggal Pensiun</label>
            <DateInput id="pm-pensiun" v-model="f.tanggal_pensiun" required />
          </div>
        </template>
        <div class="field">
          <label for="pm-link">Kode Linkage</label>
          <select id="pm-link" v-model="f.kode_linkage">
            <option value="">-- Tidak ada --</option>
            <option v-for="o in refs.kode_linkage || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="pm-obligor">Kode Obligor</label>
          <input id="pm-obligor" v-model="f.kode_obligor" />
        </div>
        <div class="field">
          <label for="pm-ltv">Agunan (+LTV)</label>
          <select id="pm-ltv" v-model="f.agunan_ltv">
            <option value="">-- Tidak ada --</option>
            <option v-for="o in ltvOptions()" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div v-if="sdpRequired" class="field" style="grid-column: 1 / -1">
          <label for="pm-sdp">Sumber Dana Pelunasan</label>
          <textarea id="pm-sdp" rows="2" v-model="f.sumber_dana_pelunasan" required></textarea>
        </div>
        <div class="field">
          <label for="pm-asuransi">Asuransi Jiwa/Kredit (bulan)</label>
          <input id="pm-asuransi" type="number" min="0" v-model="f.asuransi_jiwa" required />
        </div>
        <div class="field">
          <label for="pm-pn">Pengadilan Negeri</label>
          <input id="pm-pn" v-model="f.pengadilan_negeri" />
        </div>
        <div class="field">
          <label for="pm-kew">Kewenangan</label>
          <select id="pm-kew" v-model="f.kewenangan" required>
            <option v-for="o in refs.kewenangan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="pm-sp3k">Nomor SP3K</label>
          <input id="pm-sp3k" v-model="f.nomor_persetujuan_kredit" />
        </div>
        <div class="field">
          <label for="pm-tsp3k">Tanggal SP3K</label>
          <DateInput id="pm-tsp3k" v-model="f.tanggal_persetujuan_kredit" />
        </div>
        <div v-if="!editing && isAdmin()" class="field">
          <label for="pm-kantor">Kantor</label>
          <select id="pm-kantor" v-model="f.kode_kantor" required>
            <option value="">-- Pilih --</option>
            <option v-for="k in officeList" :key="k.kode" :value="k.kode">{{ k.kode }} - {{ k.nama }}</option>
          </select>
        </div>
      </div>

      <div class="row" style="margin-top: 0.6rem">
        <button class="primary" :disabled="busy" @click="submit">{{ busy ? 'Menyimpan…' : 'SIMPAN' }}</button>
        <button :disabled="busy" @click="onCancel">Batal</button>
      </div>
    </div>
  </div>
</template>
