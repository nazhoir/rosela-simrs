-- SPDX-License-Identifier: AGPL-3.0-or-later
-- A small, self-made sample in the table layout of a SIMRS-Khanza
-- database: only the tables and columns the importer reads, with made-up
-- patients and people. It is not taken from SIMRS-Khanza and holds no real
-- data. Used by the importer's tests and for trying a dry run.

SET NAMES utf8mb4;

CREATE TABLE propinsi (kd_prop int PRIMARY KEY, nm_prop varchar(30) NOT NULL);
CREATE TABLE kabupaten (kd_kab int PRIMARY KEY, nm_kab varchar(60) NOT NULL);
CREATE TABLE kecamatan (kd_kec int PRIMARY KEY, nm_kec varchar(60) NOT NULL);
CREATE TABLE kelurahan (kd_kel int PRIMARY KEY, nm_kel varchar(60) NOT NULL);

CREATE TABLE penjab (
    kd_pj char(3) PRIMARY KEY,
    png_jawab varchar(30) NOT NULL
);

CREATE TABLE poliklinik (
    kd_poli char(5) PRIMARY KEY,
    nm_poli varchar(50) NOT NULL,
    registrasi double NOT NULL DEFAULT 0,
    registrasilama double NOT NULL DEFAULT 0,
    status enum('0','1') NOT NULL DEFAULT '1'
);

CREATE TABLE spesialis (kd_sps char(5) PRIMARY KEY, nm_sps varchar(50) NOT NULL);

CREATE TABLE dokter (
    kd_dokter varchar(20) PRIMARY KEY,
    nm_dokter varchar(50) NOT NULL,
    jk enum('L','P'),
    kd_sps char(5),
    no_ijn_praktek varchar(120),
    status enum('0','1') NOT NULL DEFAULT '1'
);

CREATE TABLE pegawai (nik varchar(20) PRIMARY KEY, nama varchar(50) NOT NULL);

CREATE TABLE pasien (
    no_rkm_medis varchar(15) PRIMARY KEY,
    nm_pasien varchar(40) NOT NULL,
    no_ktp varchar(20),
    jk enum('L','P') NOT NULL,
    tmp_lahir varchar(15),
    tgl_lahir date,
    nm_ibu varchar(40),
    alamat varchar(200),
    pekerjaan varchar(60),
    stts_nikah enum('BELUM MENIKAH','MENIKAH','JANDA','DUDHA','JOMBLO'),
    agama varchar(12),
    tgl_daftar date,
    no_tlp varchar(40),
    pnd enum('TS','TK','SD','SMP','SMA','SLTA/SEDERAJAT','D1','D2','D3','D4','S1','S2','S3','-'),
    keluarga varchar(20),
    namakeluarga varchar(50),
    kd_pj char(3),
    no_peserta varchar(25),
    kd_kel int,
    kd_kec int,
    kd_kab int,
    kd_prop int
);

CREATE TABLE reg_periksa (
    no_reg varchar(8),
    no_rawat varchar(17) PRIMARY KEY,
    tgl_registrasi date NOT NULL,
    jam_reg time NOT NULL,
    kd_dokter varchar(20),
    no_rkm_medis varchar(15) NOT NULL,
    kd_poli char(5) NOT NULL,
    stts enum('Belum','Sudah','Batal','Berkas Diterima','Dirujuk','Meninggal','Dirawat','Pulang Paksa'),
    stts_daftar enum('-','Lama','Baru'),
    status_lanjut enum('Ralan','Ranap'),
    kd_pj char(3)
);

CREATE TABLE penyakit (kd_penyakit varchar(10) PRIMARY KEY, nm_penyakit varchar(100));

CREATE TABLE diagnosa_pasien (
    no_rawat varchar(17) NOT NULL,
    kd_penyakit varchar(10) NOT NULL,
    status enum('Ralan','Ranap') NOT NULL,
    prioritas tinyint NOT NULL,
    status_penyakit enum('Lama','Baru'),
    PRIMARY KEY (no_rawat, kd_penyakit, status)
);

CREATE TABLE pemeriksaan_ralan (
    no_rawat varchar(17) NOT NULL,
    tgl_perawatan date NOT NULL,
    jam_rawat time NOT NULL,
    suhu_tubuh varchar(5),
    tensi varchar(8),
    nadi varchar(3),
    respirasi varchar(3),
    tinggi varchar(5),
    berat varchar(5),
    spo2 varchar(3),
    keluhan varchar(2000),
    pemeriksaan varchar(2000),
    alergi varchar(80),
    penilaian varchar(2000),
    rtl varchar(2000),
    instruksi varchar(2000),
    nip varchar(20),
    PRIMARY KEY (no_rawat, tgl_perawatan, jam_rawat)
);

CREATE TABLE kodesatuan (kode_sat char(4) PRIMARY KEY, satuan varchar(30));

CREATE TABLE databarang (
    kode_brng varchar(15) PRIMARY KEY,
    nama_brng varchar(80) NOT NULL,
    kode_sat char(4),
    ralan double,
    status enum('0','1') NOT NULL DEFAULT '1'
);

CREATE TABLE deteksi_dini_corona (
    no_rawat varchar(17) PRIMARY KEY,
    tanggal date NOT NULL,
    nip varchar(20),
    gejala_demam enum('Ya','Tidak'),
    gejala_batuk enum('Ya','Tidak'),
    gejala_sesak enum('Ya','Tidak'),
    gejala_tanggal_pertama date,
    gejala_riwayat_sakit varchar(50),
    gejala_riwayat_periksa varchar(50),
    faktor_riwayat_perjalanan enum('Ya','Tidak') NOT NULL,
    faktor_asal_daerah varchar(50) NOT NULL,
    faktor_tanggal_kedatangan date NOT NULL,
    faktor_paparan_kontakpositif enum('Ya','Tidak') NOT NULL,
    faktor_paparan_kontakpdp enum('Ya','Tidak') NOT NULL,
    faktor_paparan_faskespositif enum('Ya','Tidak') NOT NULL,
    faktor_paparan_perjalananln enum('Ya','Tidak') NOT NULL,
    faktor_paparan_pasarhewan enum('Ya','Tidak') NOT NULL,
    kesimpulan enum('ODP','PDP','OTG','Bukan ketiganya') NOT NULL,
    tindak_lanjut enum('Rujuk','Rawat Inap','Rawat Jalan') NOT NULL
);

CREATE TABLE pasien_corona (
    no_pengenal varchar(20),
    no_rkm_medis varchar(15) PRIMARY KEY,
    inisial varchar(15),
    tgl_masuk date,
    nama_kewarganegaraan varchar(25),
    sumber_penularan varchar(40),
    nm_kelurahan varchar(20),
    nm_kecamatan varchar(20),
    nm_kabupaten varchar(20),
    nm_propinsi varchar(20),
    tgl_keluar date,
    nama_statuskeluar varchar(40),
    tgl_lapor datetime,
    nama_statusrawat varchar(40),
    nama_statusisolasi varchar(100),
    email varchar(50),
    notelp varchar(40),
    sebab_kematian varchar(60),
    nama_jenis_pasien varchar(40) NOT NULL
);

CREATE TABLE diagnosa_corona (
    no_rkm_medis varchar(15) NOT NULL,
    kode_icd varchar(10) NOT NULL,
    nama_penyakit varchar(200),
    status enum('Primer','Sekunder'),
    PRIMARY KEY (no_rkm_medis, kode_icd)
);

CREATE TABLE perawatan_corona (
    no_rawat varchar(17) PRIMARY KEY,
    pemulasaraan_jenazah enum('Tidak','Ya'),
    kantong_jenazah enum('Tidak','Ya'),
    peti_jenazah enum('Tidak','Ya'),
    plastik_erat enum('Tidak','Ya'),
    desinfektan_jenazah enum('Tidak','Ya'),
    mobil_jenazah enum('Tidak','Ya'),
    desinfektan_mobil_jenazah enum('Tidak','Ya'),
    covid19_status_cd enum('ODP','PDP','Positif'),
    nomor_kartu_t varchar(30),
    episodes1 int,
    episodes2 int,
    episodes3 int,
    episodes4 int,
    episodes5 int,
    episodes6 int,
    covid19_cc_ind enum('Tidak','Ya')
);

CREATE TABLE inacbg_noklaim_corona (no_rawat varchar(17) PRIMARY KEY, no_klaim varchar(40));

CREATE TABLE surat_keterangan_covid (
    no_surat varchar(17) PRIMARY KEY,
    no_rawat varchar(17),
    kd_dokter varchar(20),
    nip varchar(20),
    igm enum('REAKTIF','NON REAKTIF'),
    igg enum('REAKTIF','NON REAKTIF'),
    sehat enum('X','V'),
    tidaksehat enum('X','V'),
    berlakumulai date,
    berlakuselsai date
);

INSERT INTO propinsi VALUES (33, 'JAWA TENGAH');
INSERT INTO kabupaten VALUES (3301, 'KABUPATEN CONTOH');
INSERT INTO kecamatan VALUES (330101, 'KECAMATAN CONTOH');
INSERT INTO kelurahan VALUES (3301011, 'DESA CONTOH');

INSERT INTO penjab VALUES ('UMU', 'UMUM'), ('BPJ', 'BPJS KESEHATAN'), ('ASR', 'ASURANSI CONTOH');

INSERT INTO poliklinik VALUES
    ('INT', 'Poli Penyakit Dalam', 50000, 30000, '1'),
    ('ANA', 'Poli Anak', 50000, 30000, '1'),
    ('LAMA', 'Poli Lama Tutup', 0, 0, '0');

INSERT INTO spesialis VALUES ('UMUM', 'Dokter Umum'), ('SPPD', 'Spesialis Penyakit Dalam'),
    ('GIGI', 'Dokter Gigi');

INSERT INTO dokter VALUES
    ('D001', 'dr. Contoh Satu, Sp.PD', 'L', 'SPPD', 'SIP-001', '1'),
    ('D002', 'dr. Contoh Dua', 'P', 'UMUM', 'SIP-002', '1'),
    ('D003', 'drg. Contoh Tiga', 'P', 'GIGI', NULL, '0');

INSERT INTO pegawai VALUES ('P001', 'Ns. Perawat Contoh'), ('D001', 'dr. Contoh Satu, Sp.PD');

INSERT INTO pasien VALUES
    ('000001', 'BUDI CONTOH', '3301010101700001', 'L', 'KOTA CONTOH', '1970-01-01', 'IBU BUDI',
     'JL. CONTOH NO. 1', 'WIRASWASTA', 'MENIKAH', 'ISLAM', '2020-01-05', '081200000001', 'SMA',
     'ISTRI', 'SITI CONTOH', 'UMU', '', 3301011, 330101, 3301, 33),
    ('000002', 'SITI CONTOH', '3301014101750002', 'P', 'KOTA CONTOH', '1975-01-01', 'IBU SITI',
     'JL. CONTOH NO. 1', 'GURU', 'MENIKAH', 'KRISTEN', '2020-02-10', '', 'S1',
     'SUAMI', 'BUDI CONTOH', 'BPJ', '0001234567890', 3301011, 330101, 3301, 33),
    -- No valid NIK in the old record.
    ('000003', 'ANAK CONTOH', '-', 'L', 'KOTA CONTOH', '2018-06-15', 'SITI CONTOH',
     'JL. CONTOH NO. 1', 'PELAJAR', 'BELUM MENIKAH', 'ISLAM', '2021-03-01', '-', 'TK',
     'AYAH', 'BUDI CONTOH', 'UMU', '', 3301011, 330101, 3301, 33),
    -- The same NIK as 000001: rejected as a duplicate.
    ('000004', 'BUDI CONTOH DUPLIKAT', '3301010101700001', 'L', 'KOTA CONTOH', '1970-01-01', '',
     '', '', 'MENIKAH', 'ISLAM', '2022-01-01', '', '-', '', '', 'UMU', '', NULL, NULL, NULL, NULL),
    -- No birth date: rejected.
    ('000005', 'TANPA TANGGAL LAHIR', '', 'P', '', NULL, '', '', '', NULL, '', '2022-01-01', '',
     '-', '', '', 'UMU', '', NULL, NULL, NULL, NULL);

INSERT INTO reg_periksa VALUES
    ('001', '2024/05/02/000001', '2024-05-02', '08:15:00', 'D001', '000001', 'INT', 'Sudah', 'Lama', 'Ralan', 'UMU'),
    ('002', '2024/05/02/000002', '2024-05-02', '08:30:00', 'D001', '000002', 'INT', 'Sudah', 'Lama', 'Ralan', 'BPJ'),
    ('001', '2024/05/03/000001', '2024-05-03', '09:00:00', 'D002', '000003', 'ANA', 'Batal', 'Baru', 'Ralan', 'ASR'),
    -- A patient that was rejected: the visit is rejected too.
    ('003', '2024/05/02/000003', '2024-05-02', '09:10:00', 'D001', '000005', 'INT', 'Sudah', 'Baru', 'Ralan', 'UMU'),
    -- Inpatient stays are not imported yet.
    ('004', '2024/05/02/000004', '2024-05-02', '10:00:00', 'D001', '000001', 'INT', 'Dirawat', 'Lama', 'Ranap', 'UMU');

INSERT INTO penyakit VALUES ('I10', 'Essential (primary) hypertension'),
    ('E11.9', 'Type 2 diabetes mellitus without complications'), ('Z99.9', 'Kode tidak dikenal');

INSERT INTO diagnosa_pasien VALUES
    ('2024/05/02/000001', 'I10', 'Ralan', 1, 'Lama'),
    ('2024/05/02/000001', 'E11.9', 'Ralan', 2, 'Baru'),
    ('2024/05/02/000002', 'Z99.9', 'Ralan', 1, 'Baru');

INSERT INTO pemeriksaan_ralan VALUES
    ('2024/05/02/000001', '2024-05-02', '08:40:00', '36,8', '150/95', '88', '20', '168', '72,5', '98',
     'Pusing sejak dua hari', 'Kesadaran baik', 'Amoksisilin', 'Hipertensi tidak terkontrol',
     'Kontrol dua minggu', 'Kurangi garam', 'D001'),
    ('2024/05/02/000002', '2024-05-02', '08:50:00', '37', '-', '', '', '', '', '',
     'Batuk', '', '-', '', '', '', 'P001');

INSERT INTO kodesatuan VALUES ('TAB', 'Tablet'), ('BTL', 'Botol');
INSERT INTO databarang VALUES
    ('B0001', 'Amlodipin 10 mg', 'TAB', 1500, '1'),
    ('B0002', 'Sirup Batuk Contoh', 'BTL', 12000, '1'),
    ('B0003', 'Obat Lama', 'TAB', 500, '0');

INSERT INTO deteksi_dini_corona VALUES
    -- An outpatient visit that is imported.
    ('2024/05/02/000002', '2024-05-02', 'P001', 'Tidak', 'Ya', 'Tidak', '2024-04-30', '-', '',
     'Tidak', '-', '2024-05-02', 'Tidak', 'Tidak', 'Tidak', 'Tidak', 'Tidak', 'ODP', 'Rawat Jalan'),
    -- An inpatient stay, which is not.
    ('2024/05/02/000004', '2024-05-02', 'X999', 'Ya', 'Ya', 'Ya', '2024-04-28', 'Hipertensi', 'Klinik Contoh',
     'Ya', 'Kota Lain', '2024-04-25', 'Ya', 'Tidak', 'Tidak', 'Tidak', 'Tidak', 'PDP', 'Rawat Inap'),
    -- A patient that was rejected.
    ('2024/05/02/000003', '2024-05-02', 'P001', 'Tidak', 'Tidak', 'Tidak', NULL, '', '',
     'Tidak', '', '2024-05-02', 'Tidak', 'Tidak', 'Tidak', 'Tidak', 'Tidak', 'Bukan ketiganya', 'Rawat Jalan');

INSERT INTO pasien_corona VALUES
    ('3301010101700001', '000001', 'B.C.', '2024-05-02', 'WNI', 'Kontak erat', 'DESA CONTOH', 'KECAMATAN CONTOH',
     'KABUPATEN CONTOH', 'JAWA TENGAH', '2024-05-12', 'Meninggal', '2024-05-03 10:30:00', 'Rawat Inap',
     'Ruang isolasi', '', '081200000001', 'Gagal napas', 'Konfirmasi'),
    -- A kind that Rosela does not know, and no registration on that day.
    ('-', '000003', 'A.C.', '2021-03-02', 'WNI', '', '', '', '', '', NULL, '', NULL, '', '', '', '', '', 'Jenis Lain');
INSERT INTO diagnosa_corona VALUES
    ('000001', 'U07.1', 'COVID-19, virus identified', 'Primer'),
    ('000001', 'I10', 'Essential (primary) hypertension', 'Sekunder');

INSERT INTO perawatan_corona VALUES
    ('2024/05/02/000004', 'Ya', 'Ya', 'Ya', 'Ya', 'Ya', 'Tidak', 'Tidak', 'Positif', '3301010101700001',
     3, 0, 0, 7, 0, 0, 'Ya');
INSERT INTO inacbg_noklaim_corona VALUES ('2024/05/02/000004', 'CV-CONTOH-1'),
    -- A claim number alone.
    ('2024/05/02/000001', 'CV-CONTOH-2');

INSERT INTO surat_keterangan_covid VALUES
    ('SKC/2024/05/0001', '2024/05/02/000002', 'D001', 'P001', 'NON REAKTIF', 'REAKTIF', 'V', 'X',
     '2024-05-02', '2024-05-16');
