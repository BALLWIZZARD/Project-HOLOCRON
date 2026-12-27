# Project Holocron

*Preserving Evidence. Protecting Truth.*

**Offline-first, tamper-evident evidence management for Windows** — cryptographic
hashing, signing/sealing, chronological timeline, readiness & gap analysis,
privacy redaction, and one-click dossier export. Everything runs locally in a
single native desktop executable: no localhost/server process, no Python, and
no Node.js required after installation.

## Features

- **Evidence Workspace** — import files/folders, EXIF + document metadata
  extraction, categorization, tags, previews, content-addressable storage
  (Blake3-addressed files under `%APPDATA%\ProjectHolocron\evidence`), SQLite records.
- **Hashing & Signing** — Blake3, SHA-256/512, SHA3-256; HMAC-SHA256/512,
  HMAC-BLAKE3, Ed25519, RSA-PSS (Rust backend + WebCrypto frontend services).
- **Manifests & Sealing** — Merkle-tree manifests (JSON/JSONLines/CSV/XML),
  SHA-256 manifest seal or passphrase HMAC seal (Argon2id-derived key),
  standalone sealed-dossier export/verify.
- **Chronological Timeline** — events sorted by creation, capture (EXIF), or
  document date; grouped by day/week/month/type/evidence/source; visual chart.
- **Readiness & Gap Checker** — missing descriptions/categories, duplicate
  hashes, orphan files, unverified evidence, broken proof chains
  (e.g. receipt without delivery), custody/temporal/sequence checks; score
  0–100 with Excellent / Good / Needs Work / Incomplete risk levels.
- **Privacy Redaction Studio** — local canvas image editor (black-box and blur
  redactions, undo/redo, zoom/pan) saved as *new* evidence — originals are
  never modified — plus text PII rules/detect/apply.
- **Dossier Export** — one click writes `ProjectHolocron_Dossier.html`,
  `ProjectHolocron_Dossier.pdf`, and a sealed `manifest.json` (hashes, seal,
  verification instructions, timeline, readiness/gaps, redaction log).
- **Demo Cases** — built-in *Small Business Equipment Warranty Claim* and
  *Student Innovation Grant Milestone Proof* cases load immediately; a
  default project is created on first launch.

## Architecture

| Layer | Technology |
| --- | --- |
| Desktop shell | Tauri v2 (WebView2 on Windows 10 1809+/11) |
| Frontend | React 18 + TypeScript + Vite + Zustand + TailwindCSS, embedded in the exe (`frontendDist`) |
| Backend | Rust (`src-tauri/`): crypto engines, SQLite (`rusqlite`, bundled), content-addressable filesystem |
| Crypto | `blake3`, `sha2`, `sha3`, `hmac`, `ed25519-dalek`, `rsa` (PSS), `argon2` |
| Tests | Vitest + jsdom + Testing Library (`pnpm test:coverage`) — 106 tests, ≥90% coverage of `src/crypto/**` + `src/utils/**` |

Production launches are **single-click**: the frontend is compiled into the
binary and served by Tauri itself — there is no dev server, no localhost
listener, and no runtime dependency on Node/Python. (`beforeDevCommand` /
Vite on port 1420 exist only for `tauri dev`.)

## Prerequisites (build machine only)

- Windows 10/11 x64 with:
  - [Rust](https://www.rust-lang.org/tools/install) stable MSVC toolchain
    (`rustup default stable-x86_64-pc-windows-msvc`)
  - Visual Studio 2022 Build Tools with the **Desktop development with C++**
    workload (MSVC linker + Windows SDK)
  - Node.js ≥ 20 and pnpm 9 (`npm install -g pnpm`)
  - WebView2 is *not* needed to build; the installer embeds the WebView2
    bootstrapper (`embedBootstrapper`) so installs work fully offline.

## Build instructions

```powershell
cd project-holocron
pnpm install
pnpm tauri:build        # = tauri build (runs `pnpm build` for the frontend first)
```

`pnpm tauri:build` compiles the Rust release binary (LTO, stripped) and the
NSIS installer. Useful variants:

```powershell
pnpm tauri -- build --no-bundle   # executable only, no installer
cargo test --manifest-path src-tauri/Cargo.toml   # Rust unit tests
pnpm --filter project-holocron-renderer test:coverage    # Vitest + coverage gate
```

### Outputs

| Artifact | Path |
| --- | --- |
| Portable executable | `src-tauri\target\release\project_holocron.exe` (product name `ProjectHolocron.exe`) |
| NSIS installer | `src-tauri\target\release\bundle\nsis\Project Holocron_1.0.0_x64-setup.exe` |

For convenience the release step also copies them to the project root as
`ProjectHolocron.exe` and `ProjectHolocron Installer.exe` when built via the documented
command above on a release machine (see “Release machine checklist”).

## Installer instructions (end users)

1. Run **`ProjectHolocron Installer.exe`** (per-user install, no admin rights).
2. Accept the licence → Install. Desktop + Start Menu shortcuts are created
   and the app launches automatically.
3. Double-click the **Project Holocron** shortcut (single-click launch). First run
   creates `%APPDATA%\ProjectHolocron\project_holocron.db` and a *Default Project*; pick a
   built-in demo case from the Demo selector to explore immediately.
4. Uninstall any time from *Settings → Apps → Project Holocron* (per-user NSIS
   uninstaller). Your evidence/data under `%APPDATA%\ProjectHolocron` is preserved
   unless you delete that folder.

No Node.js, Python, or network connection is required at install or runtime.

## Configuration

All bundle behaviour lives in `src-tauri/tauri.conf.json` (NSIS target,
`perUser` install, desktop/Start Menu shortcuts, run-after-install,
embedded WebView2 bootstrapper, strict CSP with only `ipc:`/`ipc.localhost`
connectivity). Native permissions live in
`src-tauri/capabilities/default.json` (core + dialog only — no network,
shell, fs, or http plugin permissions). The application icon and installer
licence are `src-tauri/icon.ico` and `src-tauri/LICENSE.txt`.

> Note: binaries are **not code-signed** unless you supply a certificate —
> configure `bundle.windows.certificateThumbprint` / `timestampUrl` in
> `tauri.conf.json` before public distribution. Unsigned builds trigger the
> usual Windows SmartScreen prompt.

## Release machine checklist

```powershell
# 0. Toolchain: rustup MSVC default + VS2022 Build Tools (C++ workload) + Node ≥20 + pnpm 9
cargo --version; rustc --version
# 1. Dependencies + frontend
pnpm install
pnpm --filter project-holocron-renderer test:coverage   # must pass (≥90% gate)
pnpm build                                        # frontend dist only
# 2. Native build + NSIS installer
pnpm tauri:build
# 3. Collect the two deliverables at the project root
Copy-Item src-tauri\target\release\project_holocron.exe .\ProjectHolocron.exe -Force
Copy-Item src-tauri\target\release\bundle\nsis\Project Holocron_1.0.0_x64-setup.exe ".\ProjectHolocron Installer.exe" -Force
# 4. Smoke test: fresh launch -> demo case loads; no localhost listener is opened by the app
```

## Security

- Fully offline/air-gap capable; zero telemetry; no network permissions in
  the Tauri capability file.
- Content-addressable (Blake3) evidence storage + per-file hash records and
  Merkle manifests make any tampering detectable. Image redactions always
  create new evidence items — originals are never overwritten.
- Passphrase sealing uses Argon2id-derived HMAC-SHA256 keys; private keys are
  managed by the Rust `KeyManager` (SQLite-backed).

## License

MIT OR Apache-2.0
