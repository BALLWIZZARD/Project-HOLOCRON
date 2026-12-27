# Project Holocron â€” Master Audit Report

Audit rules for all phases: no rebuild-from-scratch, no UI redesign, no
removed functionality, no mocks replacing real behavior, no unnecessary
crypto changes, no unnecessary dependencies, preserve the retro-futuristic
identity, fix root causes, never claim a test passed unless it ran.

---

## PHASE 1 â€” PROJECT INSPECTION (2026-12-13)

### Architecture map

- **App:** Tauri v2 + React 18 + TypeScript + Vite (pnpm workspace, root +
  `src/renderer`), Rust backend in `src-tauri` (lib `project_holocron_lib`,
  bin `project_holocron`), SQLite via `rusqlite` (bundled), single window
  `main`, NSIS installer target.
- **Frontend entry:** `src/renderer/src/main.tsx` â†’ `App.tsx` â†’
  `MainLayout` (Sidebar + Header + routed page + Footer).
  Routing: React Router (`/dashboard`, `/evidence`, `/timeline`, `/gaps`,
  `/redaction`, `/dossier`, `/verify`, `/settings`, `/demo`), driven by
  `useUIStore.activeWorkspace` sync from the sidebar.
- **State:** zustand stores in `src/state/index.ts` (project [persisted:
  activeProject only], evidence [persisted whole store], timeline, gaps,
  redaction, dossier, keys, ui [theme, sidebar, notifications]).
  API hooks in `src/hooks/index.ts` wrap `src/api/index.ts` (`invoke`).
- **Rust backend:** `commands/` (10 modules, Tauri commands) â†’
  `engines/` (hashing, hmac, manifest, verification, timeline, gaps,
  redaction, dossier, seal) â†’ `storage/` (`sqlite.rs`, `filesystem.rs`)
  + `crypto/keys.rs` (KeyManager: Argon2id, Ed25519, RSA-PSS, HMAC) +
  `models/` (serde DTOs) + `utils/paths.rs` (app-data dirs, legacy
  project HOLOCRON migration).
- **Storage:** DB `%APPDATA%\ProjectHolocron\project_holocron.db`;
  content-addressed evidence files under app-data evidence dir
  (first2/second2 sharding); 12 tables (projects, evidence, hash_records,
  signatures, custody_entries, redactions, keys, manifests, dossiers,
  gap_reports, redaction_rules, settings), 7 indexes.
- **Export:** `engines/dossier.rs` hand-rolled HTML + PDF 1.4 writer,
  `templates/default_pdf.hbs/.css` embedded via `include_str!`;
  `engines/seal.rs` manifest sealing (SHA-256 / HMAC-SHA256 via Argon2);
  outputs `ProjectHolocron_Dossier.html/.pdf` + `manifest.json`.
- **Build:** root `pnpm build` â†’ renderer `vite build` (no tsc gate);
  `pnpm tauri build` with VS2022 MSVC env; vendored build-script-free
  crates under `vendor/` + `[patch.crates-io]` (Kaspersky workaround);
  capabilities in `src-tauri/capabilities/default.json` (core + dialog
  only, no network permissions).
- **Tests:** Vitest 11 files / 106 tests (crypto + utils â‰¥90% thresholds
  scoped in `vitest.config.ts`; Playwright spec exists but
  `@playwright/test` is not installed, excluded). Rust: 37 `#[test]` in
  `--lib` (engines/crypto/storage). Baseline re-run this phase:
  **Vitest 106/106 pass; `cargo test --lib` exit 0 (pass).**

### Tauri command cross-check (scripted audit)

- Frontend invokes 78 distinct commands; 79 registered in
  `lib.rs generate_handler!`; every invoked command is registered and
  defined. No dangling references.
- Registered but **never invoked by routed frontend code**:
  `compute_hash_for_evidence`, and the trust-anchor trio
  (`list_trust_anchors`, `add_trust_anchor`, `remove_trust_anchor`) â€”
  those are only referenced by the dead `VerificationWorkspace` page.

### Incomplete / placeholder implementations found

Searches run: `TODO|FIXME|HACK|XXX|placeholder|not implemented|stub|mock|
fake|dummy|coming soon|would download|todo!|unimplemented!|panic!` across
frontend + Rust; empty `onClick={() => {}}`; empty `catch` blocks;
`ts-ignore` (0 found).

| # | Finding | Location | Severity |
|---|---------|----------|----------|
| F1 | Trust anchors are silent no-ops: list always `[]`, add/remove return `Ok(())` without persisting anything | `src-tauri/src/commands/verification.rs:55-76` | Medium â€” fake success |
| F2 | Verify page Export button only shows a notification (â€œwould download hereâ€); no export occurs | `pages/VerifyWorkspace.tsx:92` | Medium â€” fake functionality |
| F3 | Dashboard Search and Filter icon buttons have empty `onClick={() => {}}` | `pages/Dashboard.tsx:93,96` | Low â€” dead controls |
| F4 | Header user-menu items (Settings, Help & Documentation, Sign Out) have **no onClick at all** | `layouts/Header.tsx` user dropdown | Low â€” dead controls |
| F5 | `VerificationWorkspace.tsx` (698 lines) is a dead duplicate of the routed `VerifyWorkspace` â€” unrouted, unexported, unimported; still inflates command/maintenance surface | `pages/VerificationWorkspace.tsx` | Medium â€” dead code hazard |
| F6 | `App.tsx renderWorkspace()` is dead (Routes render pages directly); its `gaps` case and the `/gaps` route have **no navigation entry** â€” Gaps page unreachable from UI | `App.tsx`, `layouts/Sidebar.tsx` | Low |
| F7 | Entire frontend `src/crypto/*` (hashing, signing, verification, seal, manifest) has **zero runtime importers** â€” only tests exercise it. Dual crypto implementations (e.g. frontend PBKDF2 seal vs Rust Argon2 seal) risk silent drift | `src/crypto/*` | Medium â€” drift risk |
| F8 | Stray `import` statements at EOF in 6 files (Modal, Header, Dashboard, RedactionWorkspace, Settings, VerifyWorkspace) + `types/redaction.ts` â€” hoisting makes it build, but causes most of the **151 current `tsc --noEmit` errors** (duplicate identifiers, unused imports). Full typecheck fails; `pnpm build` bypasses tsc | multiple | Medium â€” typecheck gate broken |
| F9 | DemoCaseSelector injects synthetic evidence directly into the persisted zustand evidence store (`addItems`), bypassing backend/SQLite â€” demo items are inconsistent with backend-backed lists and are overwritten on next `loadEvidence` | `components/DemoCaseSelector.tsx:77-118` | Low |
| F10 | `export_key` command and `list_keys` return full `KeyRecord` including `key_data` (private key material) to the frontend layer, which never needs it (signing happens in Rust) | `commands/signing.rs`, `models/key.rs`, `crypto/keys.rs` | Medium â€” key exposure surface |
| F11 | Panic-prone indexing in Rust: `keys.rs` slices `[..32]`/`[..64]` on stored key/signature bytes (corrupt DB row â‡’ panic in command instead of `Err`); `lib.rs` startup `expect()` chain crashes without diagnostics; `evidence.rs` `file_name().unwrap()` Ã—2, `parent().unwrap()` Ã—2 (low risk) | `crypto/keys.rs:170,212-213`, `lib.rs:31,42,155-170`, `commands/evidence.rs:85,96,332` | Medium (keys) / Low |
| F12 | `compute_hash_for_evidence` registered command is dead surface (frontend uses `compute_hash`/`compute_hash_bytes`) | `lib.rs` handler list | Info |

No `TODO`/`FIXME` markers exist in the codebase â€” the placeholders above
are unmarked, which is itself a maintainability finding.

### Notes carried into later phases

- Architecture is sound at the command layer (78/79 wiring clean); defects
  concentrate in dead/placeholder UI paths, the broken typecheck gate, and
  a few Rust panic spots.
- Previous fixes this session (collapsed sidebar, delete-project) are in
  the baseline above: delete flow verified end-to-end on the packaged exe.
- Test baselines to hold: Vitest 106/106, cargo test --lib pass,
  `tsc --noEmit` = 151 errors (all pre-existing; do not regress).

