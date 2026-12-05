<script setup>
import { formatRupiah } from '../../lib/format.js';
import Region from '../../components/Region.vue';
import DateInput from '../../components/DateInput.vue';

defineProps({
  form: { type: Object, required: true },
  profile: { type: Object, default: null },
  options: { type: Object, default: () => ({}) },
  sectors: { type: Array, default: () => [] },
  edit: { type: Boolean, default: false },
  busy: { type: Boolean, default: false }
});
</script>

<template>
    <section class="panel" style="margin-bottom: 1rem">
      <h2>Identitas</h2>
      <div class="grid cols-3">
        <div class="field">
          <label for="d-nama-id">Nama Sesuai Identitas</label>
          <input id="d-nama-id" v-model="form.nama_sesuai_id" v-titlecase :disabled="!edit || busy" required />
        </div>
        <div class="field">
          <label for="d-cif">CIF</label>
          <input id="d-cif" :value="profile.cif" disabled />
        </div>
        <div class="field">
          <label for="d-nik">NIK</label>
          <input id="d-nik" v-model="form.nik" maxlength="16" pattern="\d{16}" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-jenis-id">Jenis Identitas</label>
          <select id="d-jenis-id" v-model="form.jenis_id" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.jenis_id || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-nama-lengkap">Nama Lengkap</label>
          <input id="d-nama-lengkap" v-model="form.nama_lengkap" v-titlecase :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-panggilan">Nama Panggilan</label>
          <input id="d-panggilan" v-model="form.nama_panggilan" v-titlecase :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-jk">Jenis Kelamin</label>
          <select id="d-jk" v-model="form.jenis_kelamin" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.jenis_kelamin || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-tempat-lahir">Tempat Lahir</label>
          <input id="d-tempat-lahir" v-model="form.tempat_lahir" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-tgl-lahir">Tanggal Lahir</label>
          <DateInput id="d-tgl-lahir" v-model="form.tanggal_lahir" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-umur">Umur (tahun)</label>
          <input id="d-umur" :value="profile.umur ?? ''" disabled />
        </div>
        <div class="field">
          <label for="d-status-kawin">Status Perkawinan</label>
          <select id="d-status-kawin" v-model="form.status_perkawinan" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.status_perkawinan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-agama">Agama</label>
          <select id="d-agama" v-model="form.agama" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.agama || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-pendidikan">Pendidikan</label>
          <select id="d-pendidikan" v-model="form.pendidikan" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.pendidikan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div v-if="Number(form.pendidikan) > 5" class="field">
          <label for="d-gelar">Gelar</label>
          <input id="d-gelar" v-model="form.gelar" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-hobi">Hobi</label>
          <input id="d-hobi" v-model="form.hobi" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-npwp">NPWP</label>
          <input id="d-npwp" v-model="form.npwp" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-email">Email</label>
          <input id="d-email" type="email" v-model="form.email" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-hp">No. HP</label>
          <input id="d-hp" v-model="form.nomor_hp" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-telp">No. Telepon</label>
          <input id="d-telp" v-model="form.nomor_telepon" :disabled="!edit || busy" />
        </div>
      </div>
    </section>

    <section class="panel" style="margin-bottom: 1rem">
      <h2>Alamat</h2>
      <div class="grid cols-3">
        <div class="field">
          <label for="d-alamat">Dukuh/Dusun/Jalan</label>
          <input id="d-alamat" v-model="form.alamat" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-rt">RT</label>
          <input id="d-rt" v-model="form.rt" maxlength="3" pattern="\d{3}" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-rw">RW</label>
          <input id="d-rw" v-model="form.rw" maxlength="3" pattern="\d{3}" :disabled="!edit || busy" />
        </div>
      </div>
      <fieldset class="plain" :disabled="!edit || busy">
        <Region
          v-model:province-code="form.kode_provinsi"
          v-model:regency-code="form.kode_kabupaten"
          v-model:district-code="form.kode_kecamatan"
          v-model:village-code="form.kode_desa"
          idPrefix="d-wil"
        />
      </fieldset>
      <div class="grid cols-3" style="margin-top: 0.75rem">
        <div class="field">
          <label for="d-kodepos">Kode Pos</label>
          <input id="d-kodepos" v-model="form.kode_pos" maxlength="5" pattern="\d{5}" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-status-tinggal">Status Tempat Tinggal</label>
          <select id="d-status-tinggal" v-model="form.status_tempat_tinggal" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.status_tempat_tinggal || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-tahun-tinggal">Lama Tinggal (tahun)</label>
          <input id="d-tahun-tinggal" type="number" min="0" v-model="form.tahun_tinggal" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-alamat-tt">Alamat Tempat Tinggal</label>
          <input id="d-alamat-tt" v-model="form.alamat_tempat_tinggal" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-alamat-sebelum">Alamat Sebelumnya</label>
          <input id="d-alamat-sebelum" v-model="form.alamat_sebelumnya" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-lat">Latitude</label>
          <input id="d-lat" type="number" step="any" v-model="form.latitude" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-lng">Longitude</label>
          <input id="d-lng" type="number" step="any" v-model="form.longitude" :disabled="!edit || busy" />
        </div>
      </div>
    </section>

    <section class="panel" style="margin-bottom: 1rem">
      <h2>Pekerjaan</h2>
      <div class="grid cols-3">
        <div class="field">
          <label for="d-sektor">Sektor Ekonomi</label>
          <select id="d-sektor" v-model="form.kode_sektor_ekonomi" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="s in sectors" :key="s.kode" :value="s.kode">{{ s.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-pekerjaan">Pekerjaan</label>
          <select id="d-pekerjaan" v-model="form.pekerjaan" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.pekerjaan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-detail-pekerjaan">Detail Pekerjaan</label>
          <input id="d-detail-pekerjaan" v-model="form.detail_pekerjaan" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-lama-kerja">Lama Bekerja (tahun)</label>
          <input id="d-lama-kerja" type="number" min="0" v-model="form.lama_bekerja_tahun" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-tempat-kerja">Tempat Bekerja</label>
          <input id="d-tempat-kerja" v-model="form.tempat_bekerja" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-alamat-kerja">Alamat Tempat Bekerja</label>
          <input id="d-alamat-kerja" v-model="form.alamat_tempat_bekerja" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-sumber">Sumber Penghasilan</label>
          <select id="d-sumber" v-model="form.sumber_penghasilan" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.sumber_penghasilan || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-penghasilan-kotor">Penghasilan Kotor</label>
          <input id="d-penghasilan-kotor" :value="formatRupiah(profile.penghasilan_kotor)" disabled />
        </div>
        <div class="field">
          <label for="d-penghasilan-bersih">Penghasilan Bersih</label>
          <input id="d-penghasilan-bersih" :value="formatRupiah(profile.penghasilan_bersih)" disabled />
        </div>
        <template v-if="String(form.sumber_penghasilan) === '22'">
          <div class="field">
            <label for="d-cara-beli">Cara Pembelian</label>
            <input id="d-cara-beli" v-model="form.cara_pembelian" :disabled="!edit || busy" />
          </div>
          <div class="field">
            <label for="d-cara-pasar">Cara Pemasaran</label>
            <input id="d-cara-pasar" v-model="form.cara_pemasaran" :disabled="!edit || busy" />
          </div>
          <div class="field">
            <label for="d-pelanggan">Nama Pelanggan</label>
            <input id="d-pelanggan" v-model="form.pelanggan" :disabled="!edit || busy" />
          </div>
        </template>
        <div class="field">
          <label for="d-ibu">Nama Gadis Ibu Kandung</label>
          <input id="d-ibu" v-model="form.nama_ibu_kandung" v-titlecase :disabled="!edit || busy" />
        </div>
      </div>
    </section>

    <section class="panel" style="margin-bottom: 1rem">
      <h2>Bank</h2>
      <div class="grid cols-3">
        <div class="field">
          <label for="d-hubungan">Hubungan Dengan Bank</label>
          <select id="d-hubungan" v-model="form.hubungan_dengan_bank" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.hubungan_dengan_bank || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-golongan">Golongan Debitur</label>
          <select id="d-golongan" v-model="form.golongan_debitur" :disabled="!edit || busy">
            <option value="">-- Pilih --</option>
            <option v-for="o in options.golongan_debitur || []" :key="o.kode" :value="o.kode">{{ o.nama }}</option>
          </select>
        </div>
        <div class="field">
          <label for="d-pisah">Perjanjian Pisah Harta</label>
          <select id="d-pisah" v-model="form.pisah_harta" :disabled="!edit || busy">
            <option value="n">Tidak</option>
            <option value="y">Iya</option>
          </select>
        </div>
        <div class="field">
          <label for="d-anak">Jumlah Anak</label>
          <input id="d-anak" type="number" min="0" v-model="form.jumlah_anak" :disabled="!edit || busy" />
        </div>
        <div class="field">
          <label for="d-tanggungan">Jumlah Tanggungan</label>
          <input id="d-tanggungan" type="number" min="0" v-model="form.jumlah_tanggungan" :disabled="!edit || busy" />
        </div>
      </div>
    </section>
</template>

<style scoped>
.plain {
  border: 0;
  padding: 0;
  margin: 0;
  min-width: 0;
}
</style>
