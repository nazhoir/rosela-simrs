<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Line icons of the approved design (24 px grid, 1.8 stroke). -->
<script lang="ts" module>
	export const icons = {
		home: 'M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z',
		registration:
			'M15 19c0-2.8-2.7-5-6-5s-6 2.2-6 5M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM19 8v6M16 11h6',
		visits: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
		queue: 'M4 5h10M4 10h10M4 15h6M17 13v8M14 18l3 3 3-3',
		emergency: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 8v8M8 12h8',
		inpatient: 'M3 7v13M3 14h18v6M21 14v-2a3 3 0 0 0-3-3h-7v5M7 11.5a1.5 1.5 0 1 0 0-.01',
		finance: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
		claim: 'M14 3H6v18h12V7zM14 3v4h4M9 13l2 2 4-4',
		bank: 'M3 10h18L12 4zM5 10v8M9 10v8M15 10v8M19 10v8M3 21h18',
		nutrition: 'M4 11h16a8 8 0 0 1-16 0zM8 7c0-2 2-2 2-4M12 7c0-2 2-2 2-4M9 19v2h6v-2',
		surgery: 'M14 4l6 6-9 9H5v-6zM12 6l6 6M4 21h7',
		wards: 'M3 21h18M4 21V5h10v16M14 9h6v12M7 9h4M7 13h4M17 13h1M17 17h1',
		schedules: 'M4 6h16v14H4zM4 10h16M8 3v4M16 3v4M8 14h3',
		satusehat:
			'M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5L18 18M6 18l2.5-2.5M15.5 8.5L18 6',
		cashier: 'M3 7h18v12H3zM3 7l3-4h12l3 4M16 13h2',
		payable: 'M4 4h16v16H4zM8 9h8M8 13h5M15 15l4 4M19 15l-4 4',
		fee: 'M12 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21a8 8 0 0 1 16 0M12 15v4M10 17h4',
		cashbook: 'M5 3h14v18H5zM9 3v18M12 8h4M12 12h4M12 16h2',
		receivable: 'M4 4h16v16H4zM8 9h8M8 13h5M16 16l2 2 3-4',
		statistics: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
		hr: 'M16 11a4 4 0 1 0-8 0M4 21a8 8 0 0 1 16 0',
		clock: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0',
		report: 'M6 3h9l3 3v15H6zM9 9h6M9 13h6M9 17h4',
		printer: 'M6 9V3h12v6M6 18H4v-7h16v7h-2M8 14h8v7H8z',
		database:
			'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3',
		bpjs: 'M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6zM12 8v8M8 12h8',
		pharmacy: 'M7 3h10v4H7zM6 7h12v14H6zM10 14h4M12 12v4',
		clock_devices: 'M4 5v14M8 5v14M11 5v14M15 5v14M18 5v14M20 5v14',
		letters: 'M4 6h16v12H4zM4 7l8 6 8-6',
		paper_records: 'M3 6h6l2 2h10v11H3zM3 11h18',
		parking: 'M5 3h14v18H5zM10 17V8h3a2.5 2.5 0 0 1 0 5h-3',
		water: 'M3 8c3-3 6 3 9 0s6 3 9 0M3 13c3-3 6 3 9 0s6 3 9 0M3 18c3-3 6 3 9 0s6 3 9 0',
		blood: 'M12 3s6.5 7 6.5 11.5a6.5 6.5 0 0 1-13 0C5.5 10 12 3 12 3Z',
		laboratory: 'M9 3h6M10 3v6l-5 9a2 2 0 0 0 1.7 3h10.6a2 2 0 0 0 1.7-3l-5-9V3M7.5 15h9',
		radiology: 'M4 4h16v16H4zM12 7v10M9 9h6M8.5 12h7M9 15h6',
		stock: 'M3 8l9-5 9 5v8l-9 5-9-5zM3 8l9 5 9-5M12 13v8',
		drugs: 'M10.5 20.5a5 5 0 0 1-7-7l7-7a5 5 0 0 1 7 7zM7 10l7 7',
		units: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
		employees:
			'M9 11.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM3 20c0-3 2.7-5.5 6-5.5s6 2.5 6 5.5M16 4.5a3.5 3.5 0 0 1 0 7M18 14.8c1.8.8 3 2.6 3 5.2',
		tariffs: 'M20.6 13.4l-7.2 7.2a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8zM7.5 7.5h.01',
		icd10:
			'M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5zM4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5',
		users: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c0-4 3.6-7 8-7s8 3 8 7',
		roles: 'M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6zM9 12l2 2 4-4',
		audit:
			'M9 4h6v3H9zM9 5.5H6a1 1 0 0 0-1 1V20a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V6.5a1 1 0 0 0-1-1h-3M9 12h6M9 16h4',
		registry:
			'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1',
		update: 'M12 4v10M8 10.5l4 4 4-4M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3',
		key: 'M15 7a4 4 0 1 1-3.5 6L5 19.5V21h3v-2h2v-2h2l1.4-1.4A4 4 0 0 1 15 7zM16 10h.01',
		security: 'M6 11V8a6 6 0 0 1 12 0v3M5 11h14v10H5zM12 15v2',
		devices: 'M4 4h16v11H4zM9 19h6M12 15v4',
		screening: 'M9 4h6v3H9zM9 5.5H5V21h14V5.5h-4M8.5 14l2.5 2.5 4.5-5',
		help: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.5v.7M12 17h.01',
		bell: 'M6 8a6 6 0 0 1 12 0c0 7 3 8 3 8H3s3-1 3-8M10 20a2 2 0 0 0 4 0',
		building: 'M3 21h18M5 21V7l7-4 7 4v14M9 21v-6h6v6',
		menu: 'M4 6h16M4 12h16M4 18h16',
		close: 'M6 6l12 12M18 6L6 18',
		logout: 'M15 4h4a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-4M10 17l5-5-5-5M15 12H3'
	} as const;
	export type IconName = keyof typeof icons;
</script>

<script lang="ts">
	let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg
	width={size}
	height={size}
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width="1.8"
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"
	class="shrink-0"
>
	<path d={icons[name]} />
</svg>
