Saya ingin membuat aplikasi analisa kredit untuk membuat seluruh analisa pengajuan kredit.

Tech :
1. Rust
2. Axum
3. SQLx
4. Postgresql
5. Docker
6. SPA using Vue
7. Bun

Feature :
1. Login dengan username dan password.
2. Semua pertukaran data menggunakan JWT dan expire tiap 5 menit, namun ada refresh tokennya.
3. Fitur permohonan kredit. isinya no aplikasi, CIF (tersentral), status pinjaman (baru, perpanjangan, top up, fasilitas baru), kredit ke (1, 2, 3 dst), fasilitas ke (1, 2 , 3, dst), nominal ajuan, jangka waktu, sistem angsuran (anuitas, bulanan tetap, efektif, flat, rekening koran), data diri (jika cif sudah ada di record maka isi otomatis, isinya No ID, Jenis Identitas (ktp), Nama, Nama panggilan, tempat lahir, tanggal lahir, umur, jenis kelamin,pendidikan terakhir, jumlah anak, jumlah tanggungan, bidang usaha, pekerjaan,  Alamat (format text), RT RW(Format 003, 016, dll), provinsi (seed dari tabel yang diinput admin), kabupaten/Kota (seed dari tabel diinput admin), kecamatan (seed dari tabel yang diinput admin), desa / kelurahan (seed dari yang diinput admin) untuk provisi, kabupaten dll di tabel ada kode nya dan nama daerahnya. no hp, no telepon, pekerjaan, tempat bekerja, alamat bekerja, nama gadis ibu kandung. Lalu ada pendamping dengan isian sama diatas, namun otomatis diisi untuk field alamatnya dan provinsi dll

3. Agunan ada beberapa type, SHM, SHGB, BPKB, LOS PASAR, KIOS.
