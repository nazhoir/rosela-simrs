// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Indonesian text for every API error code and shared UI label. The API
 * sends codes (`auth.invalid_credentials`); clients show the text here.
 * `scripts/check-i18n.ts` fails CI when the Rust code uses an error code
 * that has no entry.
 */
export const messages = {
	// Errors: common
	'common.internal': 'Terjadi kesalahan di server. Coba lagi sebentar lagi.',
	'common.required': 'Kolom ini wajib diisi.',
	'common.too_long': 'Isian terlalu panjang.',
	'common.duplicate': 'Data dengan kode yang sama sudah ada.',
	'common.code_invalid':
		'Kode hanya boleh huruf besar, angka dan tanda hubung, 2 sampai 32 karakter.',
	'common.email_invalid': 'Alamat email tidak valid.',
	'common.network': 'Tidak dapat terhubung ke server Rosela. Periksa jaringan.',
	'common.body_too_large': 'Data yang dikirim terlalu besar.',
	'common.idempotency_in_progress':
		'Permintaan yang sama masih diproses. Tunggu sebentar lalu muat ulang halaman.',
	'common.idempotency_key_reused':
		'Permintaan ini bertabrakan dengan permintaan sebelumnya. Muat ulang halaman lalu coba lagi.',
	'common.idempotency_unknown':
		'Permintaan sebelumnya terputus sebelum selesai. Muat ulang halaman untuk melihat apakah datanya sudah tersimpan.',
	'common.idempotency_key_invalid': 'Permintaan tidak valid. Muat ulang halaman lalu coba lagi.',
	// Errors: auth
	'auth.invalid_credentials': 'Nama pengguna atau kata sandi salah.',
	'auth.rate_limited': 'Terlalu banyak percobaan. Tunggu 15 menit lalu coba lagi.',
	'auth.session_missing': 'Silakan masuk terlebih dahulu.',
	'auth.session_invalid': 'Sesi Anda sudah berakhir. Silakan masuk lagi.',
	'auth.forbidden': 'Anda tidak punya izin untuk tindakan ini.',
	'auth.mfa_invalid': 'Kode verifikasi salah atau sudah kedaluwarsa.',
	'auth.mfa_already_enabled': 'Verifikasi dua langkah sudah aktif.',
	'auth.mfa_not_started': 'Mulai pengaturan verifikasi dua langkah terlebih dahulu.',
	'auth.user_not_found': 'Akun tidak ditemukan.',
	'auth.username_invalid':
		'Nama pengguna 3 sampai 64 karakter: huruf kecil, angka, titik, garis bawah atau tanda hubung.',
	'auth.password_too_short': 'Kata sandi minimal 12 karakter.',
	'auth.password_too_long': 'Kata sandi maksimal 128 karakter.',
	'auth.password_breached': 'Kata sandi ini terlalu umum dan mudah ditebak. Pilih yang lain.',
	'auth.password_is_username': 'Kata sandi tidak boleh sama dengan nama pengguna.',
	'auth.locked':
		'Terlalu banyak kata sandi salah. Akun dikunci sementara, coba lagi dalam {minutes} menit.',
	'auth.session_not_found': 'Sesi itu sudah berakhir.',
	'auth.passkey_unavailable': 'Passkey belum diaktifkan di instalasi ini. Hubungi admin.',
	'auth.passkey_invalid': 'Passkey tidak dapat diverifikasi. Coba lagi.',
	'auth.passkey_ceremony_expired': 'Waktu untuk passkey sudah habis. Ulangi dari awal.',
	'auth.passkey_last_factor':
		'Passkey ini satu-satunya cara verifikasi dua langkah Anda. Tambahkan passkey lain atau aplikasi autentikator dulu.',
	'auth.passkey_not_found': 'Passkey tidak ditemukan.',
	'auth.passkey_none': 'Akun ini belum punya passkey.',
	// Errors: setup
	'setup.token_invalid': 'Token pemasangan salah. Lihat log API saat pertama kali dijalankan.',
	'setup.already_done': 'Pemasangan awal sudah selesai.',
	// Errors: modules
	'core.facility_not_found': 'Fasyankes tidak ditemukan.',
	'terminology.query_too_short': 'Ketik minimal 2 karakter untuk mencari.',
	'billing.amount_invalid': 'Nominal harus angka positif dengan paling banyak 2 angka desimal.',
	'patient.nik_invalid': 'NIK harus 16 digit angka.',

	// Labels
	'app.name': 'Rosela-SIMRS',
	'nav.home': 'Beranda',
	'nav.units': 'Unit',
	'nav.employees': 'Pegawai',
	'nav.tariffs': 'Tarif',
	'nav.icd10': 'ICD-10',
	'nav.audit': 'Log audit',
	'nav.settings': 'Pengaturan',
	'nav.registry': 'Registri dan statistik',
	'nav.security': 'Keamanan akun',
	'action.save': 'Simpan',
	'action.add': 'Tambah',
	'action.cancel': 'Batal',
	'action.next': 'Lanjut',
	'action.back': 'Kembali',
	'action.login': 'Masuk',
	'action.logout': 'Keluar',
	'action.search': 'Cari',
	'action.preview': 'Lihat contoh data',
	'facility.switch': 'Fasyankes aktif',
	'facility.kind.clinic': 'Klinik',
	'facility.kind.hospital_a': 'RS tipe A',
	'facility.kind.hospital_b': 'RS tipe B',
	'facility.kind.hospital_c': 'RS tipe C',
	'facility.kind.hospital_d': 'RS tipe D',
	'facility.kind.other': 'Lainnya',
	'unit.kind.registration': 'Pendaftaran',
	'unit.kind.outpatient': 'Rawat jalan',
	'unit.kind.inpatient': 'Rawat inap',
	'unit.kind.emergency': 'IGD',
	'unit.kind.pharmacy': 'Farmasi',
	'unit.kind.laboratory': 'Laboratorium',
	'unit.kind.radiology': 'Radiologi',
	'unit.kind.cashier': 'Kasir',
	'unit.kind.administration': 'Administrasi',
	'unit.kind.other': 'Lainnya',
	'form.password_mismatch': 'Kata sandi tidak sama.',

	// Account security: passkeys
	'security.passkeys.title': 'Passkey',
	'security.passkeys.help':
		'Cara paling aman untuk verifikasi dua langkah: sidik jari, wajah atau PIN perangkat, tanpa kode untuk diketik.',
	'security.passkeys.empty': 'Belum ada passkey.',
	'security.passkeys.name': 'Nama passkey',
	'security.passkeys.name_hint': 'Misalnya Laptop poli atau Ponsel pribadi.',
	'security.passkeys.add': 'Tambah passkey',
	'security.passkeys.added': 'Passkey {name} sudah ditambahkan.',
	'security.passkeys.remove': 'Hapus',
	'security.passkeys.created': 'Ditambahkan {time}',
	'security.passkeys.last_used': 'terakhir dipakai {time}',
	'security.passkeys.unsupported': 'Peramban ini tidak mendukung passkey.',
	'security.passkeys.cancelled': 'Passkey dibatalkan atau tidak tersedia di perangkat ini.',
	'login.passkey': 'Masuk dengan passkey',
	'login.session_ended':
		'Sesi Anda diakhiri dari perangkat lain atau sudah habis. Silakan masuk lagi.',
	'login.use_code': 'Pakai kode verifikasi',
	'login.passkey_help': 'Gunakan passkey di perangkat ini atau kunci keamanan Anda.',

	// Account security: sessions and notices
	'security.sessions.title': 'Perangkat yang sedang masuk',
	'security.sessions.help':
		'Keluarkan perangkat yang tidak Anda kenali, lalu ganti kata sandi Anda.',
	'security.sessions.current': 'Perangkat ini',
	'security.sessions.browser': 'Peramban',
	'security.sessions.native': 'Aplikasi',
	'security.sessions.last_seen': 'Terakhir aktif {time}',
	'security.sessions.signed_in': 'Masuk {time}',
	'security.sessions.revoke': 'Keluarkan',
	'security.sessions.revoke_others': 'Keluarkan semua perangkat lain',
	'security.sessions.revoked_others': '{count} perangkat lain sudah dikeluarkan.',
	'security.sessions.unknown_device': 'Perangkat tidak dikenal',
	'security.notices.title': 'Pemberitahuan keamanan',
	'security.notices.empty': 'Tidak ada pemberitahuan keamanan.',
	'security.notices.mark_read': 'Tandai sudah dibaca',
	'security.notices.mark_all_read': 'Tandai semua sudah dibaca',
	'security.notices.unread': '{count} pemberitahuan keamanan belum dibaca',
	'security.notice.new_device_login': 'Akun Anda masuk dari perangkat baru: {device}.',
	'security.notice.refresh_token_reused':
		'Token masuk sebuah aplikasi dipakai dua kali, jadi perangkat itu dikeluarkan. Bila bukan Anda, ganti kata sandi.',
	'security.notice.account_locked':
		'Ada beberapa kata sandi salah untuk akun Anda, jadi akun dikunci sementara.'
} as const;

export type MessageCode = keyof typeof messages;
