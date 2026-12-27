# Vendored crates (build-script-free)

`constant_time_eq-0.6.2`, `num-bigint-dig-0.8.6`, `tauri-runtime-2.13.0`,
`tauri-runtime-wry-2.13.0`, `rfd-0.18.0` and `windows_x86_64_msvc-0.48.5` are
vendored from crates.io with their trivial
`build.rs` scripts removed (the `[patch.crates-io]` entries in
`src-tauri/Cargo.toml` point here):

- `constant_time_eq` / `num-bigint-dig`: cfg-printer build scripts removed; the
  crates use their portable fallback paths (`inline_asm_is_stable` / `has_i128`
  cfgs unset) — functionally identical, marginally slower.
- `tauri-runtime` / `tauri-runtime-wry`: build scripts only emitted
  `desktop`/`mobile` cfg aliases; replaced in-source with `target_os` cfg
  expressions (identical semantics: mobile = iOS/Android).
- `rfd`: build script only emitted the `rfd_unixlike` cfg (Linux/BSD family);
  replaced in-source with the equivalent `target_os` list.
- `windows_x86_64_msvc`: build script only emitted a `rustc-link-search` path
  to its bundled `lib/windows.0.48.5.lib`; `src-tauri/build.rs` now prints the
  same line pointing at `vendor/windows_x86_64_msvc/lib`.

This exists because some endpoint security products (observed: Kaspersky)
quarantine these build-script executables by content, which otherwise makes
`cargo build` impossible on affected machines. Upstream sources:
https://crates.io/crates/constant_time_eq,
https://crates.io/crates/num-bigint-dig,
https://crates.io/crates/tauri-runtime,
https://crates.io/crates/tauri-runtime-wry,
https://crates.io/crates/rfd and
https://crates.io/crates/windows_x86_64_msvc (see each crate's LICENSE files).
To un-vendor, delete these directories and the `[patch.crates-io]` entries.
