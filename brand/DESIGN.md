# Rosela-SIMRS logo: usage guide

This guide is for anyone (person or AI) placing the Rosela-SIMRS logo in an app, website, document
or print.

## Meaning

The symbol is a roselle flower (*Hibiscus sabdariffa*) with five petals curving in the same
direction, like a flower opening. Its centre is a deep red disc with one yellow pollen dot. The
names used: **Rosela** (bold) and **SIMRS** (smaller, roselle red) as a descriptor. The design is
called "Kelopak berputar" (pinwheel petals).

## Colours

| Name | Hex | Used for |
| --- | --- | --- |
| Roselle red | `#A3123F` | petals on light backgrounds, app icon background, the SIMRS text |
| Deep red | `#5C0A24` | flower core on light backgrounds and in the app icon |
| Pollen yellow | `#F2B233` | pollen dot (the same in every theme) |
| Ink | `#1F1416` | the "Rosela" text on light backgrounds |
| Night red | `#F0547F` | petals and the SIMRS text on dark backgrounds |
| Night core | `#3A1621` | flower core on dark backgrounds |
| Night ink | `#F5EEEF` | the "Rosela" text on dark backgrounds |
| Leaf green | `#1D7A46` | companion colour in the interface, not used in the logo |

These match `packages/tokens/theme.css` (`--primary` light `#A3123F`, dark `#F0547F`).

## Typeface

Plus Jakarta Sans (Tokotype, SIL Open Font License 1.1, licence file at `brand/source/fonts/OFL.txt`).
"Rosela" uses Bold, "SIMRS" uses SemiBold. In every logo file the text is already converted to
outlines (paths), so no font needs to be installed to display it.

## Versions and when to use them

All master files are in `brand/svg/`:

| File | When |
| --- | --- |
| `rosela-logo-horizontal-*.svg` | App headers, websites, letterheads, documents. The default choice. |
| `rosela-logo-stacked-*.svg` | Tall, narrow spaces: sign-in page, splash screen, vertical banners. |
| `rosela-symbol-*.svg` | Small or square spaces, when the name is already written nearby. |
| `rosela-wordmark-*.svg` | Text only, for example in a footer. |
| `rosela-app-icon*.svg` | App icons: `rosela-app-icon` (rounded corners), `-full` (full-bleed square for iOS, Play Store, maskable), `-small` (heavier version for 16–48 px), `-light` (white background). |

Copies already installed in the apps:

| Location | Contents |
| --- | --- |
| `apps/web/static/`, `apps/kiosk/static/` | `favicon.svg` (switches colour in dark mode), `favicon.ico`, `apple-touch-icon.png` (web), symbol and logo in `brand/` |
| `apps/desktop/src-tauri/icons/`, `apps/kiosk/src-tauri/icons/` | Tauri icons, including `icon.ico` and `icon.icns` |
| `apps/mobile/assets/` | Expo icon, Android adaptive icon (background `#A3123F`), splash image, favicon |

Theme suffixes: `-light` for light backgrounds, `-dark` for dark backgrounds, `-black` and `-white`
for single colour (stamps, fax, black and white print, print over photos). In the single-colour
versions the pollen dot becomes a hole.

## Clear space and minimum size

- Leave clear space around the logo at least as wide as the **diameter of the flower core** (the
  deep red disc). No text or other edge may enter it.
- Symbol: at least 24 px on screen. Below 48 px use `rosela-app-icon-small.svg` or
  `web/favicon.svg`, whose petal gaps are wider so they stay legible.
- Horizontal logo: at least 28 px tall on screen, or 8 mm in print.

## Do not

- Change the colours outside the table above, including adding gradients or shadows.
- Rotate, skew, stretch or mirror the symbol (the direction the petals turn is part of the logo).
- Rearrange the text, change the typeface, or write "Rosela-SIMRS" with a hyphen inside the logo.
- Place the colour version over photos or busy backgrounds; use the white or black version.
- Use roselle red petals on a red background; use the app icon (white petals).

## Regenerating

Every file is produced by `brand/source/generate.mjs` (Node 20 or newer):

```
cd brand/source
npm install
node generate.mjs out
```

The output lands in `brand/source/out/` (not committed): `svg/`, `png/`, `web/`, `tauri/`, `expo/`
and `kiosk/` (splash screens at 1920×1080 and 1080×1920). Copy whatever changed to the locations in
the table above.

The petal shape, gaps and colours are set at the top of that file (`STD`, `SMALL`, `W`).
