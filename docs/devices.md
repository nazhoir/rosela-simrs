# Desktop counter, kiosk and their devices

The desktop app (`apps/desktop`, Tauri 2) is the web app with access to the counter's devices.
It connects to the hospital's server, or runs the whole installation on one computer (see
[single-pc.md](single-pc.md)).
The kiosk app (`apps/kiosk`) runs the self-service machine (APM) and the queue display.

## Receipt and ticket printer

Both apps print on thermal receipt printers that speak ESC/POS (58 or 80 mm), through
`crates/escpos`:

- **Network printer**: raw TCP, usually port 9100.
- **Device or share**: a printer the operating system exposes as a file, for example
  `/dev/usb/lp0` on Linux (the user needs write access, usually the `lp` group), or a shared
  printer such as `\\localhost\POS58` on Windows (share the printer, set it to raw printing).

On the desktop app, set the printer under **Printer loket** (Administrasi); it is kept on that
computer, with a test page button. What is printed:

- the queue ticket at registration (facility, polyclinic, big queue number, record number, doctor,
  payer, date);
- the patient card (name and record number as a CODE128 barcode);
- the cashier's receipt (lines, total, method, cash given and change).

No NIK or diagnosis is printed. In a browser the same buttons open the print dialog.

On the kiosk there is no settings screen. Put `printer.json` in the app's configuration directory
(on Linux `~/.config/id.rosela.simrs.kiosk/`, on Windows
`%APPDATA%\id.rosela.simrs.kiosk\`):

```json
{ "target": { "kind": "network", "host": "192.168.1.50", "port": 9100 }, "paper": "mm80", "cut": true }
```

or `{ "target": { "kind": "device", "path": "/dev/usb/lp0" }, "paper": "mm58", "cut": false }`.
Without it the kiosk opens the print dialog in a browser, and in the kiosk app the ticket stays on
the screen.

## Barcode scanner

USB barcode scanners need no setup: they type like a keyboard and end with Enter. On the
registration page, a scan anywhere outside a field (a patient card, a BPJS card) fills the search
and looks the patient up. A scan into a field works as typing.

Staff can also clock in with the barcode of a card at a paired **attendance station**, see
[attendance-devices.md](attendance-devices.md).

## Where a kiosk or display stands

Under **Perangkat** (Administrasi) an admin chooses, for each kiosk and queue display, the units it
serves, when adding it or later with **Atur unit**:

- A **queue display** shows and calls only the numbers of its units: a display at the dental
  clinic shows Poli Gigi alone. It hears no calls of other units.
- A **kiosk** offers only its units, and refuses a number for any other unit.
- With no unit chosen, the device serves every unit of the facility, as before.

A queue display also has a **mode**:

- **Layar dan suara** (default): shows the calls and says them.
- **Layar saja**: shows the calls without sound; the voice pack is not even loaded.
- **Suara saja**: says the calls; the screen stays black with the device's name, whether sound is
  on, and the last call in small print. The board and the bed counts are never loaded, so a small
  PC or a TV stick with a speaker is enough. Put such a device where hearing the call is enough,
  for example the corridor of a polyclinic.

A change takes effect at once: a display reads its settings again as soon as the admin saves; a
kiosk does so when it goes back to its start screen. Only queue displays have a mode; a kiosk always
shows its screen.

## Queue numbers of the cashier, pharmacy and laboratory

Units of kind cashier (kasir), pharmacy (farmasi) and laboratory have queue numbers of their own,
for example K-001 for the cashier, with the unit's queue prefix (set under **Unit**) and counted
per day:

- **At a kiosk** placed at the unit (Perangkat, **Atur unit**): the start screen shows **Antrean
  Kasir** and the patient takes a printed number with one touch, without typing a record number.
  A kiosk placed at both a polyclinic and the cashier shows both. A kiosk prints at most 30 such
  numbers a minute.
- **By staff**, with **Nomor baru** on **Antrean layanan**, for example for a patient at the counter.
  Through the API a number can belong to a visit; the display then shows the patient's initials.

On **Antrean layanan** (Pelayanan) the counter chooses the unit and types its **Loket** number once
(kept on that computer). **Panggil berikutnya** calls the first waiting number to that counter:
the display and the voice say "Nomor antrean K satu, silakan ke Kasir Loket dua". Two counters
pressing at the same moment get two different numbers. **Panggil ulang** calls again,
**Tidak datang** sets a number aside (it can still be called later) and **Selesai** ends it. Staff
need the permission to give and call these numbers, which cashiers, pharmacists and laboratory
analysts have.

A queue display placed at the unit shows its numbers like a polyclinic's; the unit's
**Suara panggilan** chooses whether the display or the counter's computer says the call.

## Calls said by a staff computer

Not every room needs a queue display. Under **Unit**, **Suara panggilan** chooses who says the
calls of a polyclinic, the cashier, the pharmacy or the laboratory out loud:

- **Layar antrean** (default): the queue displays that serve the unit.
- **Komputer petugas**: a computer in the unit that already runs Rosela, for example the PC on the
  doctor's desk. Displays still show the call, but do not say it.
- **Layar dan komputer petugas**: both.

On the computer that should speak, open **Antrean** (or **Antrean layanan**), choose the unit and tick **Bunyikan panggilan
... di komputer ini**. The choice is kept on that computer only; tick it on one computer per room,
so a call is not heard twice. From then on the computer says every call of that unit, whoever
makes it (the doctor, a nurse at triage), on any page of Rosela, as long as Rosela is open there.
Browsers play sound only after the page is clicked: after each start Rosela shows **Aktifkan
suara** until someone clicks anywhere on the page. The desktop app uses the same voice pack as the
displays.

## Queue display voice

The queue display says each call out loud, for example "Nomor antrean P D lima belas, silakan ke
Poli Penyakit Dalam", after a two-tone chime. A call made again with **Panggil ulang** is said
again.

The voice is a small pack in `packages/voice/pack/`, built into the kiosk app and the web app: one
`manifest.json` and one audio file (Opus, with MP3 for devices that cannot play Opus) that holds
about 125 short clips back to back: the fixed phrases, the letters, the numbers 0 to 11 with the
number words (belas, puluh, ratus, ribu) and the common words of unit names (poli, loket, gigi,
penyakit dalam, rawat jalan, ...). Every call is put together from these clips, so the pack never
grows with the number of patients or units. The display fetches and decodes the pack once
(about 240 KB to download, about 7 MB of memory); after that a call needs no network and no
decoding, only a few slices of the same buffer. The chime is made by the device, without a file.

How a unit name is said:

- words and phrases in the pack, the longest that fits ("penyakit dalam" before "penyakit");
- numbers ("Loket 2") with the number clips;
- short capitals that are not words ("THT", "KIA", "IGD") letter by letter;
- anything else (for example "Ruang Melati") with the device's own Indonesian voice when it has
  one; otherwise the call ends with "silakan menuju ruangan yang tertera di layar", and the unit
  name stays on the screen.

Browsers only play sound after a touch or click, so the display shows **Aktifkan suara** until
someone taps it once after each start; it then says "Suara panggilan aktif". The kiosk app, and
Chrome started with `--autoplay-policy=no-user-gesture-required`, turn sound on by themselves.

### Changing the voice

The default clips were generated with ElevenLabs, with the Voice Library voice "Kalila - Clear
Indonesian Female" and the `eleven_multilingual_v2` model (see NOTICE for the terms). Each batch
was spoken as a list of clips separated by one-second breaks and cut at the silences, one file per
clip; then the pack was built from those files with
`--source "ElevenLabs, voice Kalila - Clear Indonesian Female (Vlt4jqnoS3W7eyQdofEJ), model eleven_multilingual_v2"`.

To use another voice (a staff member, a voice actor, another synthetic voice), record or generate
one file per clip and rebuild the pack. You need ffmpeg; [eSpeak NG](https://github.com/espeak-ng/espeak-ng)
is only needed to fill clips you have not recorded, and running the build without `--from` makes a
whole pack with eSpeak NG (it sounds synthetic, but needs no account).

```sh
cd packages/voice
bun run voice:build -- --list > clips.tsv     # id and text of every clip
# record each line as <id>.wav (or .mp3, .m4a, .ogg) into one folder, for example
#   call_number.wav "Nomor antrean", letter_p.wav "pe", n5.wav "lima", w_poli.wav "poli"
bun run voice:build -- --from ~/rekaman-suara --source "Recorded by ..."
# then rebuild the kiosk app and the web app
```

Tips for recording: a quiet room, the same distance from the microphone for every clip, each clip
said on its own in a steady, neutral tone (not rising as in a question). Edges and levels are
trimmed and evened out by the build. To add a word of a unit name, add a file `w_<word>.wav`
(`w_melati.wav`, or `w_rawat_jalan.wav` for a phrase); it is used for every unit name that has the
word. A phrase clip covers up to three words and is preferred over its single words. An
abbreviation can be recorded as one clip too, so it is not spelled from separate letters:
`w_tht.wav` saying "Te, Ha, Te" is used for "Poli THT". Add new words to `WORDS` in `packages/voice/src/voice-clips.ts` too, so they stay in the list
the next time the pack is built. Options for eSpeak NG clips: `--voice id+f3` (an eSpeak NG voice)
and `--speed 140` (words per minute).

To serve a pack from somewhere else, build the kiosk app and the web app with
`VITE_ROSELA_VOICE_URL` set to the URL of its `manifest.json` (its audio files next to it).

Make sure you have the right to use a recording in the hospital and to share it if you publish
your pack.
