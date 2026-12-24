# Desktop counter, kiosk and their devices

The desktop app (`apps/desktop`, Tauri 2) is the web app with access to the counter's devices.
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
