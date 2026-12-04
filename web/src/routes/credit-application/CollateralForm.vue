<script setup>
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue';
import { api, qs } from '../../lib/api.js';
import { showError, showToast } from '../../lib/toast.js';
import { can } from '../../lib/session.js';
import { formatRupiah } from '../../lib/format.js';
import MoneyInput from '../../components/MoneyInput.vue';
import Region from '../../components/Region.vue';
import DateInput from '../../components/DateInput.vue';

const props = defineProps({
  creditId: { type: String, default: '' },
  onClose: { type: Function, default: () => {} }
});

const SHAPES = [
  ['TANAH_BANGUNAN', 'Tanah & Bangunan'],
  ['KENDARAAN', 'Kendaraan'],
  ['KIOS', 'Kios / Los / Bangsal'],
  ['SK', 'SK / SPH'],
  ['TABUNGAN_DEPOSITO', 'Tabungan / Deposito'],
  ['IJAZAH', 'Ijazah']
];
const BINDINGS = [
  ['01', 'Hidup'],
  ['02', 'APHT'],
  ['03', 'Fidusia'],
  ['04', 'Hipotik'],
  ['05', 'Lainnya']
];
const REQUIRES_BINDING = ['01', '03', '04', '05'];

const step = ref(1);
const kinds = ref([]);
const kindQuery = ref('');
const kindCode = ref('');
const schema = ref(null);
const detail = reactive({});
const options = reactive({});
const relation = reactive({
  nilai_diagunkan: null,
  pengikatan: '',
  peringkat: '',
  nilai_pengikatan: null,
  notaris: '',
  id_penjamin: ''
});
const errs = ref({});
const busy = ref(false);

const guarantorQuery = ref('');
const guarantorOptions = ref([]);
const guarantorName = ref('');
let guarantorSeq = 0;
let guarantorTimer = null;

const canSave = computed(() => can(['AO']));
const requiresBinding = computed(() => REQUIRES_BINDING.includes(relation.pengikatan));
const groups = computed(() => {
  const q = kindQuery.value.trim().toLowerCase();
  const matches = (j) => !q || j.nama.toLowerCase().includes(q) || j.kode.includes(q);
  const known = new Set(SHAPES.map(([k]) => k));
  const out = SHAPES.map(([k, label]) => [label, kinds.value.filter((j) => j.bentuk === k && matches(j))]);
  const other = kinds.value.filter((j) => !known.has(j.bentuk) && matches(j));
  if (other.length) out.push(['Lainnya', other]);
  return out.filter(([, list]) => list.length);
});

const bankValue = computed(() => {
  if (!schema.value) return null;
  if (schema.value.bentuk === 'TANAH_BANGUNAN') {
    const marketValue = Number(detail.nilai_pasar_tanah || 0) + (detail.ada_bangunan ? Number(detail.nilai_pasar_bangunan || 0) : 0);
    const computedValue = Math.round(marketValue * 0.8 * 100) / 100;
    return computedValue > 0 ? computedValue : null;
  }
  return detail.nilai_bank === '' ? null : (detail.nilai_bank ?? null);
});

onMounted(async () => {
  try {
    kinds.value = await api.get('/agunan/jenis');
  } catch (e) {
    showError(e);
  }
});

onUnmounted(() => clearTimeout(guarantorTimer));

function resetRelation() {
  relation.nilai_diagunkan = null;
  relation.pengikatan = '';
  relation.peringkat = '';
  relation.nilai_pengikatan = null;
  relation.notaris = '';
  relation.id_penjamin = '';
}

async function selectKind(code) {
  kindCode.value = code;
  step.value = 2;
  schema.value = null;
  for (const k of Object.keys(detail)) delete detail[k];
  errs.value = {};
  resetRelation();
  guarantorName.value = '';
  guarantorOptions.value = [];
  try {
    const s = await api.get('/agunan/form-schema/' + encodeURIComponent(code));
    const d = {};
    const domains = new Set();
    for (const sec of s.sections) {
      for (const f of sec.fields) {
        d[f.name] = f.tipe === 'checkbox' ? false : f.tipe === 'multiselect' || f.name === 'fasilitas' ? [] : '';
        if (f.opsi_domain) domains.add(f.opsi_domain);
      }
    }
    Object.assign(detail, d);
    schema.value = s;
    await Promise.all(
      [...domains].map(async (dom) => {
        try {
          const r = await api.get('/ref/opsi/' + encodeURIComponent(dom));
          options[dom] = r.items || [];
        } catch {
          options[dom] = [];
        }
      })
    );
  } catch (e) {
    showError(e);
    step.value = 1;
  }
}

function optionsFor(f) {
  if (f.opsi) return f.opsi;
  if (f.opsi_domain) return options[f.opsi_domain] || [];
  return [];
}

function toggleValue(name, code, on) {
  const cur = Array.isArray(detail[name]) ? detail[name] : [];
  detail[name] = on ? [...cur, code] : cur.filter((k) => k !== code);
}

function searchGuarantors(v) {
  guarantorQuery.value = v;
  clearTimeout(guarantorTimer);
  const term = v.trim();
  if (term.length < 2) {
    guarantorOptions.value = [];
    return;
  }
  guarantorTimer = setTimeout(async () => {
    const my = ++guarantorSeq;
    try {
      const r = await api.get('/penjamin' + qs({ q: term, limit: 20 }));
      if (my === guarantorSeq) guarantorOptions.value = r.items || [];
    } catch {
      if (my === guarantorSeq) guarantorOptions.value = [];
    }
  }, 250);
}

function selectGuarantor(it) {
  relation.id_penjamin = it.id;
  guarantorName.value = it.text;
  guarantorQuery.value = '';
  guarantorOptions.value = [];
  errs.value = { ...errs.value, id_penjamin: undefined };
}

function detailBody() {
  const out = {};
  for (const [k, v] of Object.entries(detail)) out[k] = v === '' || v === undefined ? null : v;
  return out;
}

async function save(e) {
  e.preventDefault();
  errs.value = {};
  if (!relation.id_penjamin) {
    errs.value = { id_penjamin: 'Wajib diisi' };
    showError({ message: 'Penjamin wajib dipilih.' });
    return;
  }
  const rank =
    relation.pengikatan === '01' && relation.peringkat !== '' && relation.peringkat !== null ? Number(relation.peringkat) : null;
  const body = {
    id_kredit: props.creditId,
    kode_jenis: kindCode.value,
    detail: detailBody(),
    relasi: {
      nilai_diagunkan: relation.nilai_diagunkan ?? bankValue.value,
      pengikatan: relation.pengikatan,
      peringkat: rank,
      nilai_pengikatan: requiresBinding.value ? relation.nilai_pengikatan : null,
      notaris: requiresBinding.value ? relation.notaris || null : null,
      id_penjamin: relation.id_penjamin
    }
  };
  busy.value = true;
  try {
    await api.post('/agunan', body);
    showToast('Agunan disimpan.');
    props.onClose();
  } catch (err) {
    if (err.fields) errs.value = err.fields;
    showError(err);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="overlay">
    <div class="panel modal" role="dialog" aria-modal="true" aria-labelledby="agunan-title">
      <div class="row">
        <h2 id="agunan-title">Tambah Agunan</h2>
        <span class="spacer"></span>
        <button type="button" @click="onClose">Tutup</button>
      </div>

      <template v-if="step === 1">
        <p class="muted">Pilih jenis agunan.</p>
        <div class="field">
          <label for="agunan-cari">Cari jenis</label>
          <input id="agunan-cari" placeholder="kode / nama" v-model="kindQuery" />
        </div>
        <template v-for="[label, list] in groups" :key="label">
          <h3>{{ label }}</h3>
          <div class="jenis-grid">
            <button v-for="j in list" :key="j.kode" type="button" @click="selectKind(j.kode)">
              {{ j.kode }} — {{ j.nama }}
            </button>
          </div>
        </template>
      </template>

      <template v-else>
        <div class="row" style="margin-bottom: 0.5rem">
          <span class="badge">{{ kindCode }}</span>
          <strong>{{ schema ? schema.nama : 'Memuat…' }}</strong>
          <span class="spacer"></span>
          <button type="button" @click="step = 1">Ganti Jenis</button>
        </div>

        <p v-if="!schema" class="muted">Memuat form…</p>
        <form v-else @submit="save">
          <fieldset v-for="sec in schema.sections" :key="sec.judul">
            <legend>{{ sec.judul }}</legend>
            <div class="grid cols-2">
              <template v-for="fld in sec.fields" :key="fld.name">
                <div v-if="fld.tipe === 'wilayah'">
                  <div v-if="fld.name === 'kode_provinsi'" class="field span-2">
                    <Region
                      v-model:province-code="detail.kode_provinsi"
                      v-model:regency-code="detail.kode_kabupaten"
                      v-model:district-code="detail.kode_kecamatan"
                      v-model:village-code="detail.kode_desa"
                      required
                    />
                  </div>
                </div>
                <div v-else class="field" :class="{ wajib: fld.wajib }">
                  <label :for="`f-${fld.name}`">{{ fld.label }}{{ fld.wajib ? ' *' : '' }}</label>
                  <MoneyInput
                    v-if="fld.tipe === 'money'"
                    :id="`f-${fld.name}`"
                    v-model="detail[fld.name]"
                    :required="fld.wajib"
                  />
                  <input
                    v-else-if="fld.tipe === 'number'"
                    :id="`f-${fld.name}`"
                    type="number"
                    step="any"
                    :min="fld.min"
                    :max="fld.max"
                    :required="fld.wajib"
                    v-model="detail[fld.name]"
                  />
                  <DateInput v-else-if="fld.tipe === 'date'" :id="`f-${fld.name}`" :required="fld.wajib" v-model="detail[fld.name]" />
                  <div v-else-if="fld.tipe === 'multiselect' || fld.name === 'fasilitas'" class="checklist">
                    <label v-for="o in optionsFor(fld)" :key="o.kode">
                      <input
                        type="checkbox"
                        :checked="(detail[fld.name] || []).includes(o.kode)"
                        @change="toggleValue(fld.name, o.kode, $event.target.checked)"
                      />
                      {{ o.nama }}
                    </label>
                  </div>
                  <select v-else-if="fld.tipe === 'select'" :id="`f-${fld.name}`" :required="fld.wajib" v-model="detail[fld.name]">
                    <option value="">-- Pilih --</option>
                    <option v-for="o in optionsFor(fld)" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
                  </select>
                  <textarea
                    v-else-if="fld.tipe === 'textarea'"
                    :id="`f-${fld.name}`"
                    rows="2"
                    :required="fld.wajib"
                    v-model="detail[fld.name]"
                  ></textarea>
                  <label v-else-if="fld.tipe === 'checkbox'" class="inline">
                    <input :id="`f-${fld.name}`" type="checkbox" v-model="detail[fld.name]" />
                    Ya
                  </label>
                  <input v-else :id="`f-${fld.name}`" :required="fld.wajib" v-model="detail[fld.name]" />
                  <div v-if="errs[fld.name]" class="field-error">{{ errs[fld.name] }}</div>
                </div>
              </template>
            </div>
          </fieldset>

          <fieldset>
            <legend>Relasi Agunan</legend>
            <div class="grid cols-2">
              <div class="field">
                <label for="rel-nilai">Nilai Diagunkan *</label>
                <MoneyInput id="rel-nilai" v-model="relation.nilai_diagunkan" />
                <div class="muted" style="font-size: 0.78rem">
                  Default nilai bank: {{ formatRupiah(bankValue) || '—' }}
                </div>
                <div v-if="errs.nilai_diagunkan" class="field-error">{{ errs.nilai_diagunkan }}</div>
              </div>
              <div class="field">
                <label for="rel-ikat">Pengikatan *</label>
                <select id="rel-ikat" v-model="relation.pengikatan" required>
                  <option value="">-- Pilih --</option>
                  <option v-for="[k, label] in BINDINGS" :key="k" :value="k">{{ label }}</option>
                </select>
                <div v-if="errs.pengikatan" class="field-error">{{ errs.pengikatan }}</div>
              </div>
              <div v-if="relation.pengikatan === '01'" class="field">
                <label for="rel-peringkat">Peringkat *</label>
                <input id="rel-peringkat" type="number" min="1" step="1" required v-model="relation.peringkat" />
                <div v-if="errs.peringkat" class="field-error">{{ errs.peringkat }}</div>
              </div>
              <template v-if="requiresBinding">
                <div class="field">
                  <label for="rel-np">Nilai Pengikatan *</label>
                  <MoneyInput id="rel-np" v-model="relation.nilai_pengikatan" required />
                  <div v-if="errs.nilai_pengikatan" class="field-error">{{ errs.nilai_pengikatan }}</div>
                </div>
                <div class="field">
                  <label for="rel-notaris">Notaris *</label>
                  <input id="rel-notaris" v-model="relation.notaris" required />
                  <div v-if="errs.notaris" class="field-error">{{ errs.notaris }}</div>
                </div>
              </template>
              <div class="field">
                <label for="pen-q">Pemilik Agunan / Penjamin *</label>
                <template v-if="relation.id_penjamin">
                  <div class="row">
                    <span>{{ guarantorName || relation.id_penjamin }}</span>
                    <span class="spacer"></span>
                    <button type="button" @click="relation.id_penjamin = ''; guarantorName = ''">Ganti</button>
                  </div>
                </template>
                <template v-else>
                  <input id="pen-q" placeholder="cari nama / ID penjamin" :value="guarantorQuery" @input="searchGuarantors($event.target.value)" />
                  <div v-if="guarantorOptions.length" class="opsi-list">
                    <button v-for="o in guarantorOptions" :key="o.id" type="button" @click="selectGuarantor(o)">
                      {{ o.text }}
                      <span v-if="o.detail" class="muted"> — {{ o.detail }}</span>
                    </button>
                  </div>
                </template>
                <div v-if="errs.id_penjamin" class="field-error">{{ errs.id_penjamin }}</div>
              </div>
            </div>
          </fieldset>

          <div class="row">
            <button class="primary" type="submit" :disabled="busy || !canSave">
              {{ busy ? 'Menyimpan…' : 'SIMPAN' }}
            </button>
            <button type="button" @click="onClose">Batal</button>
          </div>
        </form>
      </template>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.35);
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding: 1.5rem;
  z-index: 40;
  overflow-y: auto;
}
.modal {
  width: 100%;
  max-width: 900px;
}
fieldset {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  margin: 0 0 1rem;
  padding: 0.6rem 0.8rem;
}
legend {
  font-weight: 600;
  padding: 0 0.3rem;
}
.jenis-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 0.4rem;
  margin-bottom: 0.8rem;
}
.span-2 {
  grid-column: 1 / -1;
}
.checklist {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 0.2rem 0.6rem;
  margin-top: 0.2rem;
}
.checklist label,
label.inline {
  display: flex;
  align-items: center;
  gap: 0.35rem;
  color: var(--text);
  font-size: 0.88rem;
  margin: 0;
}
.checklist input,
label.inline input {
  width: auto;
}
.opsi-list {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  margin-top: 0.25rem;
  max-height: 180px;
  overflow-y: auto;
}
.opsi-list button {
  text-align: left;
  border: none;
  border-radius: 0;
  border-bottom: 1px solid var(--border);
}
</style>
