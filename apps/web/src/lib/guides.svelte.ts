// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Step-by-step guides for the three kinds of users: the admin who sets the
 * facility up, the doctor who examines patients, and the staff at the
 * counters (registration, nurses, cashier, pharmacy). Each step can open the
 * page where it is done. A step with `perm` is only shown to users who may
 * open that page; `device:desktop` and `device:local` mean the desktop app
 * and its single-PC mode.
 */
export type GuideId = 'admin' | 'doctor' | 'staff';

export type GuideStep = {
	/** Stable key for the progress kept on this computer. */
	id: string;
	title: string;
	body: string;
	/** The page where the step is done, as a route of the app. */
	route?: string;
	/** The text of the button that opens it. */
	action?: string;
	perm?: string;
};

export type GuideSection = { title: string; perm?: string; steps: GuideStep[] };

export type Guide = {
	id: GuideId;
	/** Tab label. */
	label: string;
	title: string;
	summary: string;
	sections: GuideSection[];
};

const security: GuideStep = {
	id: 'security',
	title: 'Amankan akun Anda',
	body: 'Ganti kata sandi sementara dari admin, lalu daftarkan passkey atau aktifkan verifikasi dua langkah. Akun dengan akses rekam medis wajib dijaga dari orang lain.',
	route: '/(app)/settings/security',
	action: 'Buka Keamanan akun'
};

export const guides: Guide[] = [
	{
		id: 'admin',
		label: 'Admin',
		title: 'Panduan admin: menyiapkan fasyankes',
		summary:
			'Urutan menyiapkan Rosela-SIMRS sebelum dipakai pelayanan: akun, unit, pegawai, pengguna, jadwal, tarif dan perangkat.',
		sections: [
			{
				title: 'Data dasar',
				steps: [
					{ ...security, id: 'admin.security' },
					{
						id: 'admin.units',
						title: 'Buat unit layanan',
						body: 'Tambahkan poli, IGD, farmasi, kasir, laboratorium dan unit lain. Isi awalan antrean tiap unit, misalnya A untuk poli umum, karena nomor antrean memakai awalan itu.',
						route: '/(app)/units',
						action: 'Buka Unit',
						perm: 'core.unit.manage'
					},
					{
						id: 'admin.employees',
						title: 'Daftarkan pegawai dan tenaga medis',
						body: 'Isi NIP, nama lengkap dan profesi. Tandai tenaga medis agar bisa dipilih di jadwal praktik. NIK dan ID SATUSEHAT (IHS) dipakai saat data dikirim ke SATUSEHAT.',
						route: '/(app)/employees',
						action: 'Buka Pegawai',
						perm: 'core.employee.manage'
					},
					{
						id: 'admin.users',
						title: 'Buat akun pengguna dan beri peran',
						body: 'Pilih Tambah pengguna, isi nama pengguna dan kata sandi sementara, lalu centang perannya (Dokter, Perawat, Petugas pendaftaran, Kasir, Apoteker, dan lainnya). Pengguna wajib mengganti kata sandi saat pertama masuk.',
						route: '/(app)/users',
						action: 'Buka Pengguna',
						perm: 'iam.user.manage'
					},
					{
						id: 'admin.roles',
						title: 'Sesuaikan peran bila perlu',
						body: 'Peran bawaan sudah berisi izin yang umum. Buat peran baru bila fasyankes Anda membagi tugas dengan cara lain.',
						route: '/(app)/roles',
						action: 'Buka Peran',
						perm: 'iam.role.manage'
					}
				]
			},
			{
				title: 'Pelayanan',
				steps: [
					{
						id: 'admin.schedules',
						title: 'Atur jadwal praktik dokter',
						body: 'Tambahkan jadwal per hari, poli dan tenaga medis, dengan jam mulai, jam selesai dan kuota. Petugas pendaftaran memilih dokter dari jadwal ini.',
						route: '/(app)/schedules',
						action: 'Buka Jadwal praktik',
						perm: 'core.schedule.manage'
					},
					{
						id: 'admin.tariffs',
						title: 'Isi tarif layanan',
						body: 'Tambahkan tarif pendaftaran, jasa medis dan tindakan. Tarif otomatis per poli masuk ke tagihan kasir tanpa diketik ulang.',
						route: '/(app)/tariffs',
						action: 'Buka Tarif',
						perm: 'core.tariff.manage'
					},
					{
						id: 'admin.wards',
						title: 'Siapkan kamar dan tempat tidur',
						body: 'Untuk rawat inap, buat bangsal, kamar dan tempat tidur beserta kelas perawatannya.',
						route: '/(app)/wards',
						action: 'Buka Kamar dan tempat tidur',
						perm: 'inpatient.ward.manage'
					},
					{
						id: 'admin.devices',
						title: 'Pasang kiosk dan layar antrean',
						body: 'Daftarkan setiap kiosk, layar antrean dan komputer loket, lalu pilih unit yang dilayani dan cara suara panggilan diputar.',
						route: '/(app)/devices',
						action: 'Buka Perangkat',
						perm: 'iam.device.manage'
					}
				]
			},
			{
				title: 'Integrasi dan komputer ini',
				steps: [
					{
						id: 'admin.satusehat',
						title: 'Hubungkan SATUSEHAT',
						body: 'Isi Organization ID, Client ID dan Client secret dari platform SATUSEHAT. Setelah tersambung, kunjungan rawat jalan dikirim ke SATUSEHAT.',
						route: '/(app)/satusehat',
						action: 'Buka SATUSEHAT',
						perm: 'integration.satusehat.manage'
					},
					{
						id: 'admin.bpjs',
						title: 'Hubungkan BPJS VClaim dan antrean online',
						body: 'Isi kredensial VClaim dan Antrean Online dari BPJS bila fasyankes melayani pasien JKN.',
						route: '/(app)/bpjs',
						action: 'Buka BPJS VClaim',
						perm: 'integration.bpjs.manage'
					},
					{
						id: 'admin.printer',
						title: 'Atur printer loket',
						body: 'Di aplikasi desktop, pilih printer struk untuk tiket antrean dan kuitansi, lalu cetak halaman uji.',
						route: '/(app)/settings/printer',
						action: 'Buka Printer loket',
						perm: 'device:desktop'
					},
					{
						id: 'admin.backup',
						title: 'Periksa cadangan data',
						body: 'Di mode satu PC, pilih folder cadangan, sebaiknya di diska lain, dan pastikan cadangan harian aktif.',
						route: '/(app)/settings/local-server',
						action: 'Buka Data dan cadangan',
						perm: 'device:local'
					},
					{
						id: 'admin.update',
						title: 'Perbarui Rosela bila ada versi baru',
						body: 'Tekan Periksa pembaruan, baca catatan rilisnya, lalu pilih kapan server berhenti. Pilih jam yang sepi: semua fasyankes di server ini berhenti beberapa menit.',
						route: '/(app)/settings/update',
						action: 'Buka Pembaruan sistem',
						perm: 'core.system.update'
					}
				]
			}
		]
	},
	{
		id: 'doctor',
		label: 'Dokter',
		title: 'Panduan dokter: memeriksa pasien rawat jalan',
		summary:
			'Dari antrean poli sampai rekam medis ditandatangani: memanggil pasien, menulis SOAP, diagnosis, resep dan permintaan penunjang.',
		sections: [
			{
				title: 'Sebelum praktik',
				steps: [
					{ ...security, id: 'doctor.security' },
					{
						id: 'doctor.queue',
						title: 'Buka antrean poli',
						body: 'Pilih poli dan nama Anda. Saring Siap diperiksa untuk pasien yang tanda vitalnya sudah diukur perawat.',
						route: '/(app)/queue',
						action: 'Buka Antrean poli',
						perm: 'visit.visit.read'
					}
				]
			},
			{
				title: 'Memeriksa satu pasien',
				steps: [
					{
						id: 'doctor.call',
						title: 'Panggil pasien',
						body: 'Tekan Panggil berikutnya. Nomor antrean disuarakan di layar antrean. Bila pasien belum datang, pilih Panggil ulang atau Lewati.'
					},
					{
						id: 'doctor.start',
						title: 'Mulai periksa dan buka rekam medis',
						body: 'Setelah pasien masuk, tekan Mulai periksa lalu Buka rekam medis. Riwayat kunjungan, tanda vital dan alergi tampil di bagian atas.'
					},
					{
						id: 'doctor.soap',
						title: 'Tulis CPPT dengan format SOAP',
						body: 'Isi S (Subjective), O (Objective), A (Assessment) dan P (Plan). Catatan tersimpan otomatis sebagai draf selama Anda mengetik.'
					},
					{
						id: 'doctor.allergy',
						title: 'Periksa dan catat alergi',
						body: 'Pastikan daftar alergi benar sebelum meresepkan obat. Alergi tampil juga di farmasi saat resep ditelaah.'
					},
					{
						id: 'doctor.diagnosis',
						title: 'Tambahkan diagnosis ICD-10',
						body: 'Pilih Tambah diagnosis, cari kode atau nama penyakit, lalu tandai satu diagnosis utama. Tindakan dicatat dengan ICD-9-CM.'
					},
					{
						id: 'doctor.prescription',
						title: 'Tulis resep',
						body: 'Pilih Tambah obat, isi dosis, rute, aturan pakai dan jumlah. Untuk racikan pilih Tambah racikan dan isi bahannya. Resep dikirim ke farmasi saat Anda menandatangani dan menyelesaikan pemeriksaan.'
					},
					{
						id: 'doctor.orders',
						title: 'Minta pemeriksaan penunjang bila perlu',
						body: 'Buat permintaan laboratorium atau radiologi dari rekam medis. Hasil tampil setelah divalidasi laboratorium atau ditulis dokter radiologi.'
					},
					{
						id: 'doctor.sign',
						title: 'Tanda tangani dan selesai',
						body: 'Periksa kembali catatan, lalu tekan Tanda tangani dan selesai. Pemeriksaan berakhir, pasien keluar dari antrean, dan resep masuk ke farmasi. Pasien lanjut ke farmasi dan kasir.'
					}
				]
			},
			{
				title: 'Layanan lain',
				steps: [
					{
						id: 'doctor.emergency',
						title: 'Pasien IGD',
						body: 'Pasien IGD tampil menurut tingkat triase. Buka pasien untuk menulis catatan dan menentukan kelanjutan: pulang, rawat inap atau rujuk.',
						route: '/(app)/emergency',
						action: 'Buka IGD',
						perm: 'emergency.arrival.register'
					},
					{
						id: 'doctor.inpatient',
						title: 'Visite rawat inap',
						body: 'Pilih pasien di papan tempat tidur untuk menulis CPPT harian, meminta penunjang dan menyiapkan kepulangan.',
						route: '/(app)/inpatient',
						action: 'Buka Rawat inap',
						perm: 'visit.visit.read'
					}
				]
			}
		]
	},
	{
		id: 'staff',
		label: 'Petugas',
		title: 'Panduan petugas: loket, perawat, kasir dan farmasi',
		summary:
			'Tugas harian di pendaftaran, ruang tunggu, kasir dan farmasi. Bagian yang tampil mengikuti hak akses Anda.',
		sections: [
			{
				title: 'Akun',
				steps: [{ ...security, id: 'staff.security' }]
			},
			{
				title: 'Pendaftaran',
				perm: 'patient.patient.read',
				steps: [
					{
						id: 'staff.search',
						title: 'Cari pasien',
						body: 'Ketik No. RM, NIK atau nama, atau pindai kartu berobat atau kartu BPJS dengan pemindai. Pilih pasien dari hasil pencarian.',
						route: '/(app)/registration',
						action: 'Buka Pendaftaran'
					},
					{
						id: 'staff.new_patient',
						title: 'Daftarkan pasien baru',
						body: 'Bila pasien belum ada, pilih Pasien baru dan isi NIK, nama, jenis kelamin, tanggal lahir dan nomor HP. Nomor rekam medis dibuat otomatis.'
					},
					{
						id: 'staff.visit',
						title: 'Pilih poli, dokter dan penjamin',
						body: 'Pilih poli, lalu jadwal dokter yang masih ada kuotanya. Pilih penjamin: umum atau BPJS. Untuk BPJS, SEP dibuat sesudah nomor antrean keluar, dari rujukan atau surat kontrol pasien.'
					},
					{
						id: 'staff.ticket',
						title: 'Cetak tiket antrean',
						body: 'Setelah pasien didaftarkan, cetak tiket antrean dan kartu berobat untuk pasien baru. Pasien menunggu panggilan di layar antrean.'
					}
				]
			},
			{
				title: 'Perawat',
				perm: 'emr.vital.record',
				steps: [
					{
						id: 'staff.vitals',
						title: 'Ukur tanda vital',
						body: 'Di Antrean poli, pilih Ukur TTV pada pasien yang menunggu: tekanan darah, nadi, napas, suhu, SpO2, berat, tinggi dan skala nyeri. Pasien lalu masuk daftar Siap diperiksa.',
						route: '/(app)/queue',
						action: 'Buka Antrean poli'
					}
				]
			},
			{
				title: 'Kasir',
				perm: 'billing.invoice.read',
				steps: [
					{
						id: 'staff.invoice',
						title: 'Buka tagihan pasien',
						body: 'Pilih pasien di daftar kasir. Tagihan berisi tarif poli, tindakan dan obat yang sudah diserahkan.',
						route: '/(app)/cashier',
						action: 'Buka Kasir'
					},
					{
						id: 'staff.payment',
						title: 'Terima pembayaran',
						body: 'Pilih metode pembayaran. Untuk tunai isi uang diterima; untuk kartu isi kode approval dari struk EDC; untuk transfer bank atau QRIS tunggu pembayaran masuk.'
					},
					{
						id: 'staff.receipt',
						title: 'Cetak kuitansi',
						body: 'Setelah lunas, cetak kuitansi. Tagihan yang salah dibatalkan dengan alasan, bukan dihapus.'
					}
				]
			},
			{
				title: 'Farmasi',
				perm: 'pharmacy.prescription.read',
				steps: [
					{
						id: 'staff.review',
						title: 'Telaah resep',
						body: 'Pilih resep di daftar, periksa alergi, dosis dan stok, lalu simpan telaah. Hubungi dokter bila ada yang perlu diubah.',
						route: '/(app)/pharmacy',
						action: 'Buka Farmasi rawat jalan'
					},
					{
						id: 'staff.dispense',
						title: 'Serahkan obat',
						body: 'Cetak etiket, siapkan obat, lalu pilih Serahkan obat dan catat siapa yang menerima. Stok berkurang dari depo rawat jalan.'
					}
				]
			}
		]
	}
];

/** The guide that fits a user's permissions: admin, doctor, or staff. */
export function guideFor(can: (perm: string) => boolean): GuideId {
	if (can('iam.user.manage')) return 'admin';
	if (can('emr.note.write') && can('emr.diagnosis.write')) return 'doctor';
	return 'staff';
}

/** Steps done on this computer, per user. */
export class GuideProgress {
	#key: string;
	done = $state<Record<string, boolean>>({});

	constructor(userId: string) {
		this.#key = `rosela-guide:${userId}`;
		try {
			this.done = JSON.parse(localStorage.getItem(this.#key) ?? '{}');
		} catch {
			this.done = {};
		}
	}

	set(stepId: string, value: boolean) {
		this.done = { ...this.done, [stepId]: value };
		localStorage.setItem(this.#key, JSON.stringify(this.done));
	}

	reset(stepIds: string[]) {
		const next = { ...this.done };
		for (const id of stepIds) delete next[id];
		this.done = next;
		localStorage.setItem(this.#key, JSON.stringify(this.done));
	}
}
