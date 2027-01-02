# Build and run

## Windows (x86_64)
cargo build --release -p holocron-app
.\target\release\holocron-app.exe

## Raspberry Pi (aarch64-unknown-linux-gnu)
# Install the cross toolchain first (aarch64-linux-gnu-gcc), then:
rustup target add aarch64-unknown-linux-gnu
cargo build --release -p holocron-app --target aarch64-unknown-linux-gnu

### Cross-compilation (aarch64-unknown-linux-gnu) notes
- `rusqlite` uses the `bundled` feature, which compiles the C SQLite library during the build. That is why `aarch64-linux-gnu-gcc` is required for aarch64 cross-compilation; native Windows/Linux x86_64 builds are unaffected because they use the host toolchain.
- Debian/Ubuntu: `apt install gcc-aarch64-linux-gnu`
- Fedora: `dnf install aarch64-linux-gnu-gcc`
- Alternative: use `cross` (`cargo install cross`), which bundles the toolchain:
  `cross build --release -p holocron-app --target aarch64-unknown-linux-gnu`

## Tests
cargo test -p holocron-core