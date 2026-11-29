# Electron to Tauri v2 Migration Plan

## Goal

Migrate Receipt Manager from Electron to Tauri v2 with a TypeScript frontend and Rust backend while preserving receipt files, tax calculations, numbering, UI behavior, and the Windows/Linux product workflows.

This is a cross-framework rewrite of `main.js`/`preload.js`, not a Tauri v1 upgrade.

## Confirmed Decisions

- First Tauri release: version `2.0.0`, feature parity only. No signed auto-update, OCR, attachments, indexing, UI redesign, or new reports.
- Leave the published `v1.2.1` release and tag untouched; do not rewrite release history.
- Frontend: retain the current vanilla DOM application and CSS; convert it to TypeScript and Vite.
- Distribution: Windows single-file portable Tauri EXE plus per-user NSIS installer; Linux AppImage.
- Portable EXE: a single Tauri executable with WebView2 as a documented runtime requirement, not a Chromium-self-contained replacement for the Electron portable EXE.
- NSIS: use the embedded WebView2 bootstrapper so machines without WebView2 can install with an internet connection.
- macOS: source compatibility only; no official macOS packaging in this migration.
- Existing users: attempt automatic migration from Electron `config.json`, but always allow manual folder selection/reconfiguration if migration is not possible.
- `lastCurrency` and `lastTaxRate` use safe Tauri defaults rather than attempting to recover Electron webview `localStorage`; document this intentional limitation.
- Receipt files remain plain JSON with schema version 2 and the existing filename/key rules.
- Update behavior remains “check GitHub, show a notice, open the release page”; no download/install flow.
- Bundle identifier: `io.github.quenkono11.receipt-manager`, with first-run migration from the old Electron app-data identity.curl --proto '=https' --tlsv1.2 https://sh.rustup.rs -sSf | sh

## Current Baseline and Gate Conditions

Resolve these before the main migration:

1. The working tree contains uncommitted changes and untracked `lib/update.js`. Preserve them in a user-approved checkpoint or branch; do not overwrite them.
2. Use `2.0.0` for the first Tauri release across package metadata, Tauri/Cargo metadata, the update check, artifacts, and the new tag. Record the existing `1.2.0` working-tree metadata and published `v1.2.1` tag as historical state; do not rewrite published history.
3. Run the existing test suite and record a known-good Electron build.
4. Create parity fixtures from the current implementation: schema v1/v2 receipts, legacy tax, multiple currencies/rates, discounts, refunds, duplicate keys, invalid files, categories, stores, and renumbering/import cases.
5. Keep the Electron branch/tag and release artifacts available as a rollback path.

## Target Architecture

```text
src/                         TypeScript frontend built by Vite
  main.ts
  api.ts
  types.ts
  format.ts
  i18n.ts
  ui/
  locales/
src-tauri/
  Cargo.toml
  build.rs
  tauri.conf.json
  capabilities/default.json
  src/
    main.rs
    lib.rs
    state.rs
    error.rs
    config.rs
    migration.rs
    watcher.rs
    commands/
      app.rs
      folder.rs
      receipts.rs
      catalogs.rs
      reports.rs
      export.rs
      updates.rs
    domain/
      receipt.rs
      money.rs
      numbering.rs
      report.rs
    storage/
      folder.rs
      json.rs
```

### Responsibility Split

- TypeScript owns rendering, view state, input parsing, `Intl` formatting, translations, and API calls.
- Rust owns all filesystem access, config persistence, validation, tax/report calculations, schema migration, renumbering, import conflict handling, native dialogs, watcher events, and GitHub update checks.
- The webview must not receive generic filesystem, shell, or Node capabilities.
- Use typed DTOs shared from Rust to TypeScript (`ts-rs` or an equivalent checked-in binding generator) and a small typed command wrapper.
- Use serializable structured errors rather than unrestricted strings where practical.

### State and Concurrency

- Managed Tauri state contains configuration, current folder, watcher handle, update cache, and migration status.
- Use async-safe shared ownership (`Arc` plus asynchronous synchronization where needed).
- Serialize receipt mutations to preserve the current renumbering/no-overlap guarantee.
- Do not hold a folder-mutation lock while opening a native dialog.
- Run filesystem, parsing, and network work asynchronously so the UI remains responsive.
- Use a folder generation/token so watcher events and stale preview results from an old folder are ignored.

### IPC Surface

Provide commands corresponding to the current bridge:

- App: `getState`, `setLanguage`, `setTheme`, `setCheckUpdates`.
- Folder: `chooseFolder`, `openFolder`.
- Receipts: `list`, `save`, `delete`, `import`, `previewTotals`.
- Stores/categories: list, upsert, delete.
- Reports/export: build the current report and save CSV.
- Updates: open the validated release URL.

Additional design constraints:

- `import` and CSV export open their native dialogs in Rust; the frontend must not provide an arbitrary output path.
- `previewTotals` is asynchronous. Assign each keystroke a generation number and ignore out-of-order responses.
- Rust emits only small invalidation/update events such as `data:changed` and `update:info`; receipt/report data is fetched through commands.
- Register event listeners before initial state loading, as in the current renderer.

## Ordered Implementation Tasks

### 1. Preserve Baseline and Generate Parity Fixtures

- Inspect/commit or otherwise preserve the current uncommitted implementation with user authorization.
- Reconcile version metadata to `2.0.0` in the migration branch without rewriting the published `v1.2.1` history.
- Add a fixture corpus and expected outputs generated by the current Electron logic.
- Add cases for rounding halves, negative amounts, item-before-receipt discounts, included/excluded tax, legacy tax, multiple tax rates, zero-decimal currencies, malformed JSON, duplicate keys, schema migration, import newer/stale/conflicting files, and annual renumbering.
- Exit criterion: current tests pass and fixtures can be regenerated deterministically.

### 2. Scaffold Tauri and Vite

- Add Tauri v2 CLI, Rust crate, Vite, TypeScript, strict compiler settings, and formatter/linter configuration.
- Pin compatible Tauri/plugin/Rust versions in lockfiles and CI.
- Move the existing renderer into the Vite source tree without redesigning it.
- Add development scripts and build scripts while leaving Electron scripts available until parity is proven.
- Add a single no-op command to verify Rust invocation, generated types, and event delivery.
- Exit criterion: Tauri development shell launches the current UI on Windows and Linux.

### 3. Port Domain Logic to Rust

Port and test these behaviors from `lib/receipts.js`:

- Integer minor-unit storage and the existing half-away-from-zero rounding sequence.
- Item discount, receipt discount, tax grouping, included/excluded tax, legacy fixed tax, and totals.
- Validation and sanitization.
- Stable 8-character keys and deterministic schema v1 migration.
- Annual numbering and file naming.
- Store/category handling and category normalization at the appropriate boundary.

Port `lib/folder.js`:

- Root-only JSON scanning and problem reporting.
- Deduplication by stable key with newest `updatedAt` winning.
- Migration/renumbering with write-before-delete recovery behavior.
- Atomic temporary-file writes with platform-safe replacement.
- Save, delete, import, and “move/copy/leave” folder-switch behavior.

Port `renderer/reports.js` and authoritative calculations from `renderer/format.js`:

- Day/week/month/quarter/year ranges and ISO-week behavior.
- Bucket, store, category, previous-period, and average calculations.
- CSV escaping and German/English formatting.
- Remove duplicate frontend tax/report calculations after backend parity is demonstrated.

Exit criterion: Rust tests match the Electron fixture outputs, including exact JSON data and file names.

### 4. Implement Configuration and First-Run Migration

- Add the stable Tauri bundle identifier `io.github.quenkono11.receipt-manager` and resolve `app_data_dir()` for the new `config.json`.
- On first launch, resolve the old Electron `userData` directory using platform conventions (Windows `%APPDATA%/receipt-manager`, Linux `$XDG_CONFIG_HOME/receipt-manager` with `~/.config/receipt-manager` fallback, and the macOS equivalent if source-compatible testing is performed). Read `config.json` only from those candidates.
- Copy—not move—valid settings: folder, language, theme, and update-check preference. Validate each value against the current config schema before persistence; malformed JSON or an invalid value counts as failed migration and leaves the Electron file untouched.
- Write the new config atomically and preserve unknown/future fields where reasonable.
- Never delete or rewrite the Electron configuration.
- Return a migration result to the frontend:
  - migrated;
  - already configured;
  - no previous configuration/manual setup;
  - migration failed.
- If migration fails, show a non-blocking explanation that distinguishes a failed automatic import from no previous installation and from a damaged receipt folder; do not expose raw paths or stack traces. Show the normal manual folder chooser, and keep manual reconfiguration available in Settings.
- If the configured folder is missing/read-only, retain the existing banner/recovery behavior.
- Form-only `lastCurrency` and `lastTaxRate` currently live in Electron webview `localStorage`; Tauri starts with safe defaults rather than relying on undocumented LevelDB internals. Document that these two hints are intentionally not migrated.
- Replace `nativeTheme` with explicit `data-theme` plus the existing system color-scheme fallback.
- Determine initial language from the OS/webview locale, then apply the persisted override.

### 5. Implement Rust Commands and Application State

- Add command handlers for the full current API and map errors to typed responses.
- Add managed state, mutation serialization, and folder-generation checks.
- Implement `previewTotals` without allowing stale asynchronous results to overwrite newer form totals.
- Keep all paths internal to Rust; validate frontend-supplied IDs/keys against existing formats.
- Ensure folder choose/import/save/delete/export cannot accidentally target paths outside the selected receipt folder or chosen native-dialog result.
- Add command-level tests with temporary directories and mock-safe domain/storage functions.

### 6. Connect Native Services

- Add `tauri-plugin-dialog` for the folder/file/save dialogs currently provided by Electron. Retain the existing in-page `confirm()` behavior for delete confirmation during parity; do not substitute native confirmations unless a parity test requires it.
- Add `tauri-plugin-opener` for opening the receipt folder and validated GitHub release URL.
- Replace Chokidar with `notify`:
  - watch only the selected folder, non-recursively;
  - debounce JSON add/change/unlink events to match the current 250 ms signal;
  - ignore temporary files and events caused by the app's own writes to avoid feedback loops;
  - emit only to the main webview;
  - stop/restart the watcher on folder changes and app shutdown.
- Port update checking to Rust:
  - use Cargo package version and repository metadata;
  - ignore drafts/prereleases and older versions;
  - enforce the request timeout;
  - silently ignore network/rate-limit failures;
  - whitelist the GitHub release URL.
- Preserve current startup/maximized-window behavior.

### 7. Convert the Frontend to TypeScript

- Convert `renderer/app.js`, `format.js`, `i18n.js`, locale modules, and report-related frontend code to TypeScript.
- Replace `window.api` with typed command wrappers and typed event subscriptions.
- Preserve current screens, DOM structure, CSS, keyboard behavior, menus, validation, translations, and empty/error states.
- Route list/detail/report calculations through Rust DTOs.
- Keep only presentation/input parsing in TypeScript; do not retain a second authoritative tax implementation.
- Add frontend tests for money/date parsing, locale formatting, view helpers, and mocked API flows.
- Exit criterion: all current UI workflows operate through Tauri with no Electron/Node globals.

### 8. Package Windows and Linux

- Configure `tauri.conf.json` with version `2.0.0`, product name `Receipt Manager`, identifier `io.github.quenkono11.receipt-manager`, per-user NSIS for Windows, AppImage for Linux, and `webviewInstallMode.type = "embedBootstrapper"`.
- Add a portable Windows post-build step:
  - build the Tauri Windows executable;
  - copy it to a predictable `dist/portable/` artifact;
  - sign the artifact if the project’s normal signing workflow is available;
  - smoke-test it from a directory outside the build tree.
- Document that the Tauri portable EXE is not a Chromium-self-contained replacement for the Electron portable EXE: it requires the WebView2 runtime. Test both installed-runtime and missing-runtime behavior rather than implying full binary parity.
- Document that NSIS installation on a machine without WebView2 requires internet access.
- Update `npm run dist` and README with prerequisites, artifact layout, config migration, runtime dependencies, and manual setup fallback.
- Use native Windows/Linux CI runners; cross-compilation is not the primary release path.
- Validate AppImage on a distribution with the required WebKitGTK/WebView dependencies and document supported baseline versions.

### 9. Cutover and Release Hardening

- Run Rust/TypeScript/frontend tests, formatting, linting, and release builds.
- Run the full manual QA matrix against copies of real receipt folders.
- Smoke-test automatic migration, failed-migration fallback, first run, upgrades, and manual reconfiguration.
- Produce both Windows artifacts and the Linux AppImage from the same tagged source.
- Publish a beta/preview release first and retain the Electron release as fallback.
- Remove Electron dependencies, Chokidar, unused Electron Forge configuration, and duplicate frontend domain logic only after all parity and migration acceptance checks pass; do not leave the new and old implementations running side by side.
- Update README and package scripts to make Tauri the default development/build path.

## Validation Plan

Automated:

- Existing Node tests until migrated, then the TypeScript test runner.
- `npm run typecheck`.
- `cargo fmt --check`.
- `cargo clippy --all-targets -- -D warnings`.
- `cargo test`.
- Frontend production build and Tauri release build.
- Rust fixture/differential tests covering every command that reads or mutates receipt data.
- Property/randomized tests for tax arithmetic, numbering, import conflicts, and report totals.
- CI jobs for Windows NSIS/portable and Linux AppImage.

Manual acceptance matrix:

- First run with no prior config.
- First run with valid Electron config and automatic migration.
- Corrupt/inaccessible Electron config and fallback to manual setup.
- Missing or read-only receipt folder.
- Add older/newer receipts, change purchase years, delete receipts, and verify IDs/files.
- Import valid, duplicate, stale, conflicting, and malformed files.
- External JSON add/edit/delete while running.
- Move/copy/leave receipts during folder changes.
- German/English formatting, CSV escaping, currency separation, and tax edge cases.
- Theme/system appearance and persisted language.
- Update check with a newer release, no network, API failure, draft/prerelease, and invalid response.
- Unicode/space paths and interrupted writes/renames.
- Portable EXE, NSIS installation/upgrade/uninstall, and AppImage on clean test environments.
- Portable EXE with WebView2 already installed and on a clean machine where its absence produces a clear runtime failure or guidance.
- NSIS installation on a machine without WebView2 to verify the embedded bootstrapper path.
- Verify that migration failure leaves the Electron config intact and that manual folder selection succeeds without a restart.

Release gate: no receipt loss, no unexplained schema changes, no renumbering regression, `2.0.0` metadata agreement, successful automatic/manual configuration paths, and parity with the generated Electron fixture outputs.

## Risks and Mitigations

- **Tax/rounding differences:** preserve the legacy algorithm first; use fixtures and randomized tests. Do not “improve” rounding during migration.
- **Windows atomic rename:** explicitly test overwrite/interrupted-write behavior; do not assume Unix rename semantics.
- **Watcher races:** generation tokens plus the existing mutation serialization; ignore events from old folders.
- **Portable EXE expectation:** Tauri uses WebView2 rather than bundled Chromium. Treat raw-exe/runtime behavior as an explicit release note and acceptance item.
- **Configuration loss:** copy migration only, retain the Electron config, and always expose manual setup.
- **Async preview ordering:** generation IDs prevent stale totals.
- **Version mismatch:** one release version must flow through Cargo, package scripts, update checks, artifacts, and the tag.
- **Plugin/toolchain compatibility:** pin compatible versions and fail CI on lockfile drift.

## Complexity Assessment

Overall technical difficulty: **medium**. The UI is modest and Tauri fits the app, but receipt-file accounting and recovery behavior are high-risk. The migration must be accepted as a data-integrity project, not merely a UI/build swap.

Highest-risk areas:

1. Rust parity for tax, migrations, deduplication, and annual renumbering.
2. Atomic writes and watcher behavior on Windows.
3. Electron-to-Tauri configuration migration and manual fallback.
4. Windows portable/NSIS packaging and WebView2 runtime expectations.
5. Removing duplicate frontend calculations without changing totals.

## Out of Scope

- Signed in-app updates and download/install UX.
- React/Vue/Svelte or visual redesign.
- macOS packaging/signing/notarization.
- SQLite/FTS indexing, OCR, attachments, cloud sync, and new report types.
- Changing the on-disk JSON schema or existing tax policy.
- Performance optimizations beyond keeping async commands and avoiding unnecessary full reloads.