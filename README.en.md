# MegaCompress

[Español](README.md) | **English**

![Rust](https://img.shields.io/badge/rust-1.89%2B-orange)
![License](https://img.shields.io/badge/license-MIT-blue)

Repackages a large ZIP into a more efficient container. One screen, dark mode:
**select ZIP → choose mode → COMPRESS**.

| Mode | Algorithm | Output |
|---|---|---|
| **Fast** | Multithreaded Zstandard (`zstdmt`, per-frame checksum) | `.tar.zst` |
| **Maximum** | Solid LZMA2 (`sevenz-rust2`, pure Rust) | `.7z` |

The output **is not a `.zip`**. The original ZIP is opened read-only and is **never modified or
deleted**. **Compression is not guaranteed**. A distributed sample weighted by size and original
method recommends Fast for precompressed content or a small estimated advantage, and Maximum
for a clear estimated improvement. The user can always change the mode.

![MegaCompress UI](docs/ui-window.png)

## Table of contents

- [Status](#status)
- [Download and build](#download-and-build)
- [Requirements](#requirements)
- [How it works](#how-it-works)
- [Security](#security)
- [Tests](#tests)
- [Known limitations](#known-limitations)
- [Project structure](#project-structure)
- [Manual measurements](#manual-measurements)
- [License](#license)

## Status

Built and tested on **Windows 11** with `rustc`/`cargo` **1.100.0** (`x86_64-pc-windows-msvc`).
Status: **ADDITIONAL VALIDATION REQUIRED**, especially UI/DPI interaction and large real archives.

| Command | Result |
|---|---|
| `cargo fmt --check` | OK |
| Unit tests and 9 explicit integration suites, sequentially | **111 passed, 0 failed, 3 ignored** |
| Two explicit release measurements | **2 passed** |
| `cargo clippy --locked --all-targets -- -D warnings` | OK |
| `cargo build --locked --release` | OK |

The executable is in `dist/MegaCompress.exe`. Startup and responsiveness were checked at 1014×718.
`docs/ui-window.png` is a historical screenshot, not visual evidence for this update.
A complete manual control walkthrough remains pending.

What is **not** tested: real tens-of-GB ZIPs, a real full disk, ZIP64 >4 GiB, Linux/macOS, and peak
RSS for large archives. PeakWorkingSet was measured for test processes using a moderate synthetic
ZIP, not for the GUI alone. The RAM numbers in `mode.rs` and the UI's estimated sizes/times are still
estimates. See [`AUDIT.md`](AUDIT.md) for the honest details.

## Download and build

Binary included in the repository:

- [`dist/MegaCompress.exe`](dist/MegaCompress.exe): 6,955,520 bytes
- SHA-256: `A303DE8FFB8C75646FB8D65177A974CA2BBE2D653EFF14D2670A47309847858A`
- MSVC build; imported DLLs were not audited in this update.
- **Not code-signed**: Windows SmartScreen may show a warning.

Build it yourself:

```powershell
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_PROFILE_DEV_DEBUG = "0"
cargo fmt --check
cargo test --locked --lib -- --test-threads=1
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
# Copy the executable to dist first; then run cargo clean.
```

See `docs/CLOSING.md` for explicit integration suites and measurements.
Do not run stress tests on storage-constrained machines.

The binary is written to `target/release/` (`megacompress.exe` on Windows).

## Requirements

- **Rust ≥ 1.89** (`rustup`): `std::fs::File::try_lock` is used to lock temporary files.
- **Windows:** MSVC toolchain (Visual Studio Build Tools, "Desktop development with C++") or GNU.
  This release was built with `x86_64-pc-windows-msvc`. `zstd` and `bzip2` compile C code;
  `sevenz-rust2` does not need C.
- **Linux:** C compiler, `pkg-config`, and GTK3 for the file dialog (`libgtk-3-dev` on
  Debian/Ubuntu), plus the usual eframe libraries (X11/Wayland, OpenGL). **Not tested in this
  release.**
- **macOS:** Xcode Command Line Tools. **Not tested in this release.**
- Font: a system font is loaded at startup (Segoe UI on Windows); if unavailable, egui's default
  font is used.

## How it works

```text
ZIP reader (1 thread) → CheckedReader (CRC32, size, cancellation, progress)
                      → Sink → close → full verification → publish
```

- **UI:** sidebar (source, destination, mode, COMPRESS/CANCEL) and main area (statistics, progress
  in three stages, console). Drag and drop a ZIP anywhere in the window. Multiple files,
  folders, empty files and inaccessible files receive specific messages.
- **Result:** right-click “Abrir carpeta” to open the output or copy its path.
  `Ctrl+Shift+O` and `Ctrl+Shift+C` are available while a result is displayed.
- **Fast:** streaming TAR → `zstd::Encoder` (level and workers based on RAM/cores).
- **Maximum:** small entries are grouped into solid LZMA2 blocks (64/128/256 MB depending on RAM);
  an entry larger than the block is streamed as its own block.
- **Zero-byte files:** recorded without a stream in 7z (`has_stream = false`, `size = 0`) and
  verified separately. Tested with two empty files around a non-empty one.
- **Verification (both modes, always, before publishing):** the whole result is decompressed and
  each file's CRC32 and size are compared with the **original ZIP**. On any mismatch, nothing is
  published.
- **Progress:** 0–80 % compression (decompressed bytes delivered to the Sink); during finalization
  the bar stays at 80 % and the real step is shown (no invented percentage); 90–99.5 %
  verification; 100 % only appears after the result has been published.
- **Space:** mode-specific sample estimate plus metadata and margin; the temporary file is not
  counted twice. Without a sample, the original compressed size is advisory and only the metadata
  minimum blocks the job. Space is checked again before writing. A full disk is detected by
  **system error code** (not by text), everything stops, and the temporary file is deleted (original
  untouched).
- **Temporary files:** each operation creates `*.megacompress.lock` (locked by the OS) and
  `*.megacompress.tmp`. Two instances do not collide; cleanup never deletes an active temporary and
  recovers files from dead processes.
- **Publishing:** the final name is reserved with `create_new`; it never overwrites. If the name
  exists, it uses `file (1).ext`, `file (2).ext`, etc.
- **Engine panic:** caught and converted into a visible UI error; the interface never hangs.
- **Technical log:** `%APPDATA%\MegaCompress\logs\megacompress.log` on Windows;
  `~/.local/share/MegaCompress/logs/` on Linux/macOS.

## Security

- Rejects `..`, absolute/UNC paths, drive letters, `:` (ADS), names ending in `.` or space, invalid
  characters (`<>"|?*` and control characters), and Windows reserved names (`CON`, `NUL`, `COM1`…,
  `LPT9`, `CONIN$`, `CONOUT$`) with or without an extension.
- Rejects **real duplicates**, including those the `zip` crate would collapse: the raw central
  directory is scanned before opening the ZIP with the crate.
- Rejects case-insensitive collisions, `a//b` vs. `a/b`, and collisions after **NFC** normalization.
- **Symlinks:** detected via Unix mode `0o120000`, **not reproduced** (their target could escape the
  tree), counted, and the UI warns before and after. The whole ZIP is not rejected, to avoid blocking
  legitimate archives.
- Rejects encryption, multi-volume archives, and Deflate64/LZMA/PPMd/XZ methods.
- **Anti ZIP bomb:** 100 GiB uncompressed, 1000:1 ratio, and 1,000,000 entries by default. Adjustable
  with `MEGACOMPRESS_MAX_UNCOMPRESSED_GB`, `MEGACOMPRESS_MAX_RATIO`, `MEGACOMPRESS_MAX_ENTRIES`, and
  `MEGACOMPRESS_RATIO_MIN_MB`.
- The original ZIP is opened with `File::open` (read-only) and is never deleted.

## Tests

Explicit suites: **111 passed, 0 failed, 3 ignored** (stability helper and two measurements).
Both measurements ran separately in release and passed. The six stress tests were not run.

| Group | Where | How |
|---|---|---|
| Unit tests | `src/**` (`#[cfg(test)]`) | `cargo test --lib` |
| Integration | `tests/integration_*.rs` (security, integrity, stability, cancellation, corruption, fast round-trip, forced Zip64) | `cargo test` |
| Stress | `tests/stress.rs` (`#[ignore]`: 1/5/10/20 GB ZIPs, one huge file, 900,000 entries, real Zip64 >4 GiB, real full disk) | `cargo test --release --test stress -- --ignored --nocapture --test-threads=1` (see the file header) |
| Manual | table below, with real ZIPs | by hand |

Normal `cargo test` **does not** generate tens of GB. Stress tests only print timings; they do not
assert performance.

Notes:

- Fixture "images" are synthetic noise.
- Zip64 in `integration_zip64.rs` only forces Zip64 headers on small files; the real >4 GiB case is
  `stress_real_zip64_over_4gib`.
- The unexpected-exit test launches a real child process and kills it.
- The fast round-trip test compresses a small ZIP, extracts the `.tar.zst`, compares bytes and CRC32,
  and checks that the original ZIP is unchanged and no temporary files remain.

## Known limitations

- ZIP symlinks are **omitted** (with a warning).
- Full verification adds one decompression pass of the result (slow for 7z, like LZMA2; not
  measured).
- Legitimate ZIPs containing `:`, `?`, `*`… or names ending in a dot are rejected for security.
- Huge, nearly empty files (≈1000:1) hit the default anti-bomb limit (configurable).
- The ZIP DOS timestamp is interpreted as UTC.
- In **Maximum** mode, solid compression is **per block** (up to `block_bytes`); an entry larger than
  the block is streamed as its own block. `sevenz-rust2` does not offer whole-archive solid streaming.
  The alternative would be `.tar.xz` with a streaming xz encoder (not implemented).
- In **Maximum** mode, a block already sent to the encoder cannot be interrupted: cancellation may
  take as long as that block.
- A ZIP with millions of entries keeps the expected CRC map in RAM for verification.
- The log does not rotate.
- Maximum-mode time estimate is a ~10 MB sample × a **heuristic** thread factor.
- Measured PeakWorkingSet: 120.63 MiB Fast and 180.44 MiB Maximum, including fixture, analysis
  and output checks in test processes. This does not establish peak memory for large ZIPs.
- The budget uses available memory and an estimated per-entry reserve; it cannot guarantee
  memory availability or bound arbitrarily long names.
- Sampling reads distributed entry prefixes, not whole giant files. Below 512 KiB it does not
  extrapolate. No same-fixture timing of the previous analysis was recorded, so no speedup is claimed.
- The `.exe` is not code-signed.

## Project structure

```text
src/
  engine/      pipeline, ZIP reader, .tar.zst/.7z sinks, orchestrator, progress
  fs/          safe paths, atomic publishing, free space
  ui/          eframe/egui interface
  verify/      CRC32, .tar.zst and .7z verification
  app_state.rs, error.rs, logging.rs, main.rs
tests/         integration_*.rs and stress.rs
docs/          UI screenshot
dist/          MegaCompress.exe
```

## Manual measurements

**No data yet**; fill in when measuring with real ZIPs:

| ZIP size | Mode | Time | Max RAM | Result | Reduction |
|---|---|---|---|---|---|
| 1 GB | Fast | — | — | — | — |
| 1 GB | Maximum | — | — | — | — |
| 5 GB | Fast | — | — | — | — |
| 5 GB | Maximum | — | — | — | — |
| 10 GB | Fast | — | — | — | — |
| 10 GB | Maximum | — | — | — | — |
| 20 GB | Fast | — | — | — | — |
| 20 GB | Maximum | — | — | — | — |

## License

MIT. See the license file in the repository.
