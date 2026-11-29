Receipt Manager 2.0.0

This release ports Receipt Manager from Electron to Tauri. The app looks and behaves the same, but it now runs on the WebView that ships with your operating system (WebKitGTK on Linux, WebView2 on Windows) with a Rust backend, instead of a bundled Chromium and Node. That makes the app smaller, lighter and quicker to start, and the port is backed by a parity test suite that checks the Rust logic against the recorded Electron results. The jump to 2.0.0 marks the change of app platform; there are no new receipt features in this release.

Highlights

Tauri instead of Electron. The interface is rendered by the system WebView (WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS), so no browser is bundled any more. The backend - receipt maths, numbering, totals, reports, CSV export, folder watching and the update check - is now written in Rust in src-tauri/.

Same features, same data. Receipt files, the folder layout, categories, the overview and the CSV format are unchanged. Existing receipt folders keep working as before.

Automatic settings migration. On first start the app imports your previous Electron settings - chosen folder, language, theme and the update-check preference - so you do not have to set anything up again.

Parity test suite. The Rust logic is tested against recorded Electron fixtures (money, tax, IDs, folder handling, reports, update check), so the port keeps the old behaviour.

Added

- Rust backend (src-tauri/src/): Tauri commands, domain logic (receipt, money, numbering, report), storage, config, migration, filesystem watcher and update modules.
- Parity tests (src-tauri/tests/parity.rs) that run the ported logic against the recorded Electron fixtures.
- Tauri build setup: npm run dev and npm run tauri:build, with a Vite + TypeScript frontend in src/.
- App icons (src-tauri/icons/) for Windows, macOS and Linux.
- The window opens maximized on start, as in 1.2.0.

Changed

- Replaced Electron + electron-builder with Tauri v2. The old main process (main.js, preload.js) and the renderer directory are gone.
- Build and run: npm start -> npm run dev; npm run dist -> npm run tauri:build.
- Windows: an NSIS installer (-setup.exe). Linux: an AppImage. Output is in src-tauri/target/release/bundle/. macOS: run from source with npm run dev (a macOS build has to be made on a Mac).
- The app configuration now lives in the Tauri app-data directory; the old Electron config is read once and migrated automatically.
- The update check reads the repository from src-tauri/Cargo.toml instead of package.json.

Upgrading from 1.2.0

No receipt data migration is required. Your receipt folder and files are untouched.
On first start your previous settings (folder, language, theme, update check) are copied from the old Electron configuration.
The Windows build is now an NSIS installer instead of a single portable file; Linux is still an AppImage.
The app opens maximized, as before.

Languages

English and German.

Full Changelog: v1.2.0...v2.0.0