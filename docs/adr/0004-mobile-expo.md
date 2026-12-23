# ADR 0004: Mobile with Expo, desktop and kiosk with Tauri 2

Status: accepted (23 Dec 2026)

The mobile app uses Expo (React Native) because its device modules are mature. Desktop and kiosk
use Tauri 2 wrapping the static web build. The layers below the UI (API client, validation, text,
design tokens) are shared by every client; the mobile UI components are written separately.
