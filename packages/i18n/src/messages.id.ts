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
		'Ada beberapa kata sandi salah untuk akun Anda, jadi akun dikunci sementara.',
	'security.notice.password_changed':
		'Kata sandi akun Anda diganti. Perangkat lain sudah dikeluarkan.',
	'security.notice.password_reset':
		'Admin mengatur kata sandi sementara untuk akun Anda. Semua perangkat dikeluarkan.',

	// Errors: users and roles
	'auth.current_password_invalid': 'Kata sandi saat ini salah.',
	'auth.password_change_required':
		'Ganti dulu kata sandi sementara dari admin sebelum menambah cara masuk lain.',
	'auth.password_unchanged': 'Kata sandi baru harus berbeda dari kata sandi saat ini.',
	'iam.cannot_change_self':
		'Anda tidak dapat mengubah peran, menonaktifkan atau mengatur ulang kata sandi akun Anda sendiri dari sini.',
	'iam.last_admin':
		'Harus tetap ada setidaknya satu pengguna aktif yang dapat mengelola pengguna dan peran di fasyankes ini.',
	'iam.permission_unknown': 'Ada izin yang tidak dikenal.',
	'iam.permissions_required': 'Pilih setidaknya satu izin.',
	'iam.role_in_use': 'Peran ini masih dipakai pengguna. Lepaskan dulu dari semua pengguna.',
	'iam.role_is_system': 'Peran bawaan tidak dapat diubah atau dihapus.',
	'iam.role_not_found': 'Peran tidak ditemukan.',
	'iam.roles_required': 'Pilih setidaknya satu peran.',

	// Navigation groups and the header
	'nav.group.services': 'Pelayanan',
	'nav.group.support': 'Penunjang',
	'nav.group.admin': 'Administrasi',
	'nav.users': 'Pengguna',
	'nav.roles': 'Peran',
	'nav.menu': 'Menu',
	'nav.close_menu': 'Tutup menu',
	'header.notices': 'Pemberitahuan keamanan',
	'header.notices_new': 'Pemberitahuan keamanan, {count} baru',
	'header.account': 'Akun',
	'header.no_facility': 'Akun ini belum punya peran di fasyankes mana pun. Hubungi admin.',

	// Users
	'users.title': 'Pengguna',
	'users.help':
		'Akun pengguna dan perannya di fasyankes ini. Akun baru memakai kata sandi sementara yang wajib diganti saat pertama masuk.',
	'users.add': 'Tambah pengguna',
	'users.username': 'Nama pengguna',
	'users.display_name': 'Nama tampilan',
	'users.temporary_password': 'Kata sandi sementara',
	'users.temporary_password_help':
		'Minimal 12 karakter. Berikan langsung kepada pengguna, jangan lewat pesan.',
	'users.roles': 'Peran di fasyankes ini',
	'users.status': 'Status',
	'users.active': 'Aktif',
	'users.inactive': 'Nonaktif',
	'users.must_change': 'Belum ganti kata sandi',
	'users.mfa_on': 'Verifikasi dua langkah aktif',
	'users.mfa_off': 'Tanpa verifikasi dua langkah',
	'users.last_login': 'Terakhir masuk',
	'users.never': 'Belum pernah',
	'users.empty': 'Belum ada pengguna lain.',
	'users.edit': 'Ubah',
	'users.deactivate': 'Nonaktifkan',
	'users.activate': 'Aktifkan',
	'users.reset_password': 'Atur ulang kata sandi',
	'users.reset_help':
		'Pengguna dikeluarkan dari semua perangkat dan wajib mengganti kata sandi saat masuk lagi.',
	'users.remove_help': 'Kosongkan semua peran untuk mengeluarkan pengguna dari fasyankes ini.',
	'users.created': 'Pengguna {name} dibuat.',
	'users.saved': 'Perubahan disimpan.',
	'users.removed': 'Pengguna dikeluarkan dari fasyankes ini.',
	'users.password_was_reset': 'Kata sandi sementara diatur. Berikan kepada pengguna.',
	'users.confirm_deactivate':
		'Nonaktifkan {name}? Pengguna langsung dikeluarkan dari semua perangkat.',
	'users.you': 'Anda',

	// Roles
	'roles.title': 'Peran',
	'roles.help':
		'Peran mengelompokkan izin. Peran bawaan berlaku di semua fasyankes; peran buatan hanya di fasyankes ini.',
	'roles.add': 'Tambah peran',
	'roles.name': 'Nama peran',
	'roles.permissions': 'Izin',
	'roles.system': 'Bawaan',
	'roles.custom': 'Buatan fasyankes',
	'roles.users': '{count} pengguna',
	'roles.edit': 'Ubah',
	'roles.delete': 'Hapus',
	'roles.confirm_delete': 'Hapus peran {name}?',
	'roles.created': 'Peran {name} dibuat.',
	'roles.saved': 'Peran disimpan.',
	'roles.deleted': 'Peran dihapus.',
	'roles.not_yours': 'Izin yang tidak Anda miliki tidak dapat diberikan, jadi tidak dapat dipilih.',

	// Permission names (the API's descriptions are English)
	'permission.core.facility.read': 'Melihat data fasyankes',
	'permission.core.facility.create': 'Membuat fasyankes baru di instalasi ini',
	'permission.core.unit.read': 'Melihat unit',
	'permission.core.unit.manage': 'Membuat dan mengubah unit',
	'permission.core.employee.read': 'Melihat pegawai',
	'permission.core.employee.manage': 'Membuat dan mengubah pegawai',
	'permission.core.tariff.read': 'Melihat tarif',
	'permission.core.tariff.manage': 'Membuat dan mengubah tarif',
	'permission.iam.user.read': 'Melihat pengguna dan peran',
	'permission.iam.user.manage': 'Membuat pengguna dan memberi peran',
	'permission.iam.role.manage': 'Membuat dan mengubah peran fasyankes',
	'permission.audit.event.read': 'Melihat log audit',
	'permission.terminology.code.read': 'Mencari kode klinis (ICD-10)',
	'permission.telemetry.setting.manage': 'Mengubah pengaturan registri dan statistik',

	// Password change
	'password.title': 'Ganti kata sandi',
	'password.required_title': 'Ganti kata sandi sementara',
	'password.required_help':
		'Akun Anda memakai kata sandi sementara dari admin. Buat kata sandi baru sebelum melanjutkan.',
	'password.current': 'Kata sandi saat ini',
	'password.new': 'Kata sandi baru',
	'password.confirm': 'Ulangi kata sandi baru',
	'password.mismatch': 'Kedua kata sandi baru tidak sama.',
	'password.help': 'Minimal 12 karakter. Perangkat lain akan dikeluarkan.',
	'password.changed': 'Kata sandi diganti. Perangkat lain sudah dikeluarkan.',

	// Single sign-on
	'auth.sso_cancelled': 'Masuk lewat SSO dibatalkan.',
	'auth.sso_failed': 'Masuk lewat SSO gagal atau sudah kedaluwarsa. Coba lagi.',
	'auth.sso_not_configured': 'SSO belum diatur di instalasi ini.',
	'auth.sso_not_linked':
		'Akun SSO ini belum terhubung ke akun Rosela. Masuk dengan kata sandi, lalu hubungkan di Keamanan akun.',
	'auth.sso_taken': 'Akun SSO ini sudah terhubung ke akun Rosela lain.',
	'login.sso': 'Masuk dengan {label}',
	'login.or': 'atau',
	'security.sso.title': 'Masuk dengan SSO',
	'security.sso.help':
		'Hubungkan akun {label} agar bisa masuk tanpa kata sandi Rosela. Verifikasi dua langkah tetap diminta.',
	'security.sso.link': 'Hubungkan akun {label}',
	'security.sso.unlink': 'Putuskan',
	'security.sso.linked': 'Akun {label} sudah terhubung.',
	'security.sso.none': 'Belum ada akun SSO yang terhubung.',

	// Devices (kiosk and queue display)
	'device.invalid': 'Perangkat ini belum dihubungkan atau sudah dicabut.',
	'device.pairing_code_invalid':
		'Kode tidak cocok atau sudah kedaluwarsa. Minta kode baru ke admin.',
	'iam.device_not_found': 'Perangkat tidak ditemukan.',
	'nav.devices': 'Perangkat',
	'devices.title': 'Perangkat kiosk dan layar antrean',
	'devices.help':
		'Anjungan mandiri dan layar panggil masuk sebagai perangkat, bukan memakai akun petugas. Tambahkan perangkat, lalu ketik kodenya di perangkat itu dalam 15 menit.',
	'devices.add': 'Tambah perangkat',
	'devices.name': 'Nama perangkat',
	'devices.kind': 'Jenis',
	'devices.kind.kiosk': 'Anjungan mandiri (APM)',
	'devices.kind.queue_display': 'Layar panggil antrean',
	'devices.status.waiting': 'Menunggu kode',
	'devices.status.paired': 'Terhubung',
	'devices.status.revoked': 'Dicabut',
	'devices.code': 'Kode untuk perangkat {name}',
	'devices.code_help': 'Ketik kode ini di perangkat sebelum {time}. Kode hanya tampil sekali.',
	'devices.new_code': 'Buat kode baru',
	'devices.revoke': 'Cabut',
	'devices.confirm_revoke': 'Cabut {name}? Perangkat langsung tidak bisa dipakai.',
	'devices.last_seen': 'Terakhir aktif',
	'devices.empty': 'Belum ada perangkat.',
	'permission.iam.device.manage': 'Menghubungkan dan mencabut perangkat kiosk',
	'kiosk.pair.title': 'Hubungkan perangkat',
	'kiosk.pair.help':
		'Minta admin menambahkan perangkat ini di Rosela (Administrasi, Perangkat), lalu ketik kode yang muncul.',
	'kiosk.pair.code': 'Kode perangkat',
	'kiosk.pair.submit': 'Hubungkan',
	'password.change_on_web':
		'Akun Anda memakai kata sandi sementara. Ganti dulu lewat Rosela di peramban, lalu masuk lagi di sini.'
} as const;

export type MessageCode = keyof typeof messages;
