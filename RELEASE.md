# Project Holocron — Release Workflow

This document describes the 3-step process for cutting a release of Project Holocron
that is consumable by the built-in auto-updater (`tauri-plugin-updater`).

## Prerequisites

1. **Update signing keypair** — Generate an Ed25519 keypair once per release signing
   identity. The private key signs release assets; the public key is embedded in the
   app so it can verify updates.

   ```bash
   # Install tauri CLI (if not already installed)
   cargo install tauri-cli --version ^2.0

   # Generate signer keys into src-tauri/tauri-updater-keys/
   tauri signer generate --output-dir src-tauri/tauri-updater-keys
   ```

   This creates `private.key` and `public.key`. The **public key** is base64-encoded
   and goes into `tauri.conf.json` under `updater.pubkey`. The **private key** must
   never be committed — it is already ignored by `.gitignore`.

2. **GitHub repository** — Releases are published to
   `https://github.com/project-holocron/project-holocron/releases`. The updater
   polls `https://raw.githubusercontent.com/project-holocron/project-holocron/main/update.json`.

---

## Step 1 — Build and sign the release

From the project root:

```bash
# Configure (only needed if tauri.conf.json changed)
& "C:\Dev\mingw64\bin\cmake.exe" -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release

# Build the Tauri application (produces MSI/NSIS installer in src-tauri/target/release/bundle)
& "C:\Dev\mingw64\bin\cmake.exe" --build build
```

The Tauri CLI produces installer artifacts (e.g. `Project Holocron Setup 1.1.0.exe`)
under `src-tauri/target/release/bundle/nsis/` (or `msi/`).

Sign the installer artifacts:

```bash
# Sign each artifact with the private key
tauri signer sign --private-key src-tauri/tauri-updater-keys/private.key \
  "src-tauri/target/release/bundle/nsis/Project Holocron Setup 1.1.0.exe"
```

This produces a `.sig` file next to each artifact.

---

## Step 2 — Publish the release on GitHub

1. Go to **Releases** in the GitHub repository.
2. Click **Draft a new release**.
3. Tag: `v1.1.0` (match the version in `Cargo.toml` / `package.json`).
4. Title: `Project Holocron v1.1.0`.
5. Write release notes describing changes.
6. Attach the signed installer(s) and their `.sig` files as release assets.
7. Click **Publish release**.

---

## Step 3 — Publish the update manifest

The auto-updater polls `update.json` from the repo's `main` branch. Create or update
`update.json` at the repository root:

```json
{
  "version": "1.1.0",
  "notes": "See GitHub release notes for details.",
  "date": "2026-12-27T00:00:00Z",
  "pubkey": "BASE64_ENCODED_PUBLIC_KEY",
  "platforms": {
    "windows-x86_64": {
      "url": "https://github.com/project-holocron/project-holocron/releases/download/v1.1.0/Project Holocron Setup 1.1.0.exe",
      "signature": "BASE64_ENCODED_SIGNATURE"
    }
  }
}
```

- `version` must match the Tauri app version (semver).
- `signature` is the base64-encoded Ed25519 signature from Step 1.
- Commit and push `update.json` to `main`.

Once pushed, the app's silent startup check (and the manual "Check for Updates"
button in Settings) will detect the new version and offer to download it.

---

## Versioning

Project Holocron follows [semantic versioning](https://semver.org/). The version
field in `Cargo.toml` and `package.json` must match the Git release tag (`vMAJOR.MINOR.PATCH`).

## Offline behavior

If the machine is offline or GitHub is unreachable, the update check fails silently.
No error is shown to the user. The next online startup retries automatically.
