<script setup>
import { ref, reactive, watch, onMounted } from 'vue';
import { api, qs } from '../lib/api.js';

const props = defineProps({
  provinceCode: { default: null },
  regencyCode: { default: null },
  districtCode: { default: null },
  villageCode: { default: null },
  required: Boolean,
  idPrefix: { type: String, default: 'wil' }
});
const emit = defineEmits([
  'update:provinceCode',
  'update:regencyCode',
  'update:districtCode',
  'update:villageCode'
]);

const provinces = ref([]);
const regencies = ref([]);
const districts = ref([]);
const villages = ref([]);
const loading = reactive({ regencies: false, districts: false, villages: false });

onMounted(async () => {
  try {
    const r = await api.get('/ref/wilayah/provinsi');
    provinces.value = r.items || [];
  } catch {
    provinces.value = [];
  }
});

async function loadRegencies(provinceCode) {
  regencies.value = [];
  if (!provinceCode) return;
  loading.regencies = true;
  try {
    const r = await api.get('/ref/wilayah/kabupaten' + qs({ provinsi: provinceCode }));
    regencies.value = r.items || [];
  } finally {
    loading.regencies = false;
  }
}

async function loadDistricts(regencyCode) {
  districts.value = [];
  if (!regencyCode) return;
  loading.districts = true;
  try {
    const r = await api.get('/ref/wilayah/kecamatan' + qs({ kabupaten: regencyCode }));
    districts.value = r.items || [];
  } finally {
    loading.districts = false;
  }
}

async function loadVillages(districtCode) {
  villages.value = [];
  if (!districtCode) return;
  loading.villages = true;
  try {
    const r = await api.get('/ref/wilayah/desa' + qs({ kecamatan: districtCode, limit: 50 }));
    villages.value = r.items || [];
  } finally {
    loading.villages = false;
  }
}

watch(
  () => props.provinceCode,
  (provinceCode) => {
    districts.value = [];
    villages.value = [];
    loadRegencies(provinceCode);
  },
  { immediate: true }
);
watch(
  () => props.regencyCode,
  (regencyCode) => {
    villages.value = [];
    loadDistricts(regencyCode);
  },
  { immediate: true }
);
watch(
  () => props.districtCode,
  (districtCode) => {
    loadVillages(districtCode);
  },
  { immediate: true }
);

function pickProvince(e) {
  emit('update:provinceCode', e.target.value || null);
  emit('update:regencyCode', null);
  emit('update:districtCode', null);
  emit('update:villageCode', null);
}

function pickRegency(e) {
  emit('update:regencyCode', e.target.value || null);
  emit('update:districtCode', null);
  emit('update:villageCode', null);
}

function pickDistrict(e) {
  emit('update:districtCode', e.target.value || null);
  emit('update:villageCode', null);
}

function pickVillage(e) {
  emit('update:villageCode', e.target.value || null);
}
</script>

<template>
  <div class="grid cols-4">
    <div class="field">
      <label :for="`${idPrefix}-prov`">Propinsi</label>
      <select :id="`${idPrefix}-prov`" :value="provinceCode ?? ''" @change="pickProvince" :required="required">
        <option value="">-- Pilih --</option>
        <option v-for="p in provinces" :key="p.kode" :value="p.kode">{{ p.nama }}</option>
      </select>
    </div>
    <div class="field">
      <label :for="`${idPrefix}-kab`">Kabupaten/Kota</label>
      <select
        :id="`${idPrefix}-kab`"
        :value="regencyCode ?? ''"
        @change="pickRegency"
        :disabled="!provinceCode || loading.regencies"
        :required="required"
      >
        <option value="">-- Pilih --</option>
        <option v-for="k in regencies" :key="k.kode" :value="k.kode">{{ k.nama }}</option>
      </select>
    </div>
    <div class="field">
      <label :for="`${idPrefix}-kec`">Kecamatan</label>
      <select
        :id="`${idPrefix}-kec`"
        :value="districtCode ?? ''"
        @change="pickDistrict"
        :disabled="!regencyCode || loading.districts"
        :required="required"
      >
        <option value="">-- Pilih --</option>
        <option v-for="k in districts" :key="k.kode" :value="k.kode">{{ k.nama }}</option>
      </select>
    </div>
    <div class="field">
      <label :for="`${idPrefix}-desa`">Desa/Kelurahan</label>
      <select
        :id="`${idPrefix}-desa`"
        :value="villageCode ?? ''"
        @change="pickVillage"
        :disabled="!districtCode || loading.villages"
        :required="required"
      >
        <option value="">-- Pilih --</option>
        <option v-for="d in villages" :key="d.kode" :value="d.kode">{{ d.nama }}</option>
      </select>
    </div>
  </div>
</template>
