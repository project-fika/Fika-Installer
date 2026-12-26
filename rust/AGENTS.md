# AGENTS.md — Fika-Installer (Rust)

This directory (`rust/`) contains the cross-platform Rust rewrite of **Fika-Installer** (v2.0.0, Edition 2024). The original Windows-only C# project remains alongside it at the repository root; unless explicitly asked, make changes only inside `rust/`.

## Build & Test Commands

Run from `rust/` (or pass `--manifest-path rust/Cargo.toml`):

```bash
# Run unit tests
cargo test

# Debug run (interactive UI or CLI)
cargo run
cargo run -- help

# Release build (native OS)
cargo build --release
# Windows output: target/release/Fika-Installer.exe
# Linux output:   target/release/Fika-Installer

# Cross-compile Windows -> Linux (requires zig + cargo-zigbuild)
rustup target add x86_64-unknown-linux-gnu
cargo zigbuild --release --target x86_64-unknown-linux-gnu

# Cross-compile Linux -> Windows (requires mingw-w64)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Dependencies include C-backed crates (`zstd-sys`, `liblzma-sys`, `ring`, `blake3`), so cross-compiling locally requires a C cross-compiler/linker. Native builds on Windows and Linux work directly with MSVC or `gcc`/`clang` + `pkg-config`.

## Directory Structure

```text
src/
├── main.rs                    # Windows System32 winhttp.dll preload, panic hook, logger init, CLI/UI dispatch
├── cli.rs                     # CLI parser + internal elevated subcommands
├── globals.rs                 # VERSION_STRING (from CARGO_PKG_VERSION), paths, GitHub release URLs, constants
├── github.rs                  # GitHub Releases API client (returns Vec<GitHubRelease>)
├── logger.rs                  # FileLogger (fika-installer.log) + PageLogger (console)
├── fika/
│   ├── fika_installer.rs      # EFT-version release matching, archive download/extract, uninstall
│   ├── fika_headless.rs       # Headless profile creation, fika.jsonc updates, HeadlessConfig.json copy
│   └── fika_request_handler.rs# Self-signed HTTPS client for SPT/Fika API (/fika/api/*)
├── models/
│   ├── enums/                 # FikaPingResult, InstallMethod
│   ├── fika/                  # FikaRelease, FikaPingResponse, CreateHeadlessProfileResponse
│   ├── github/                # GitHubRelease (includes draft/prerelease), GitHubAsset
│   └── spt/                   # SptProfile
├── spt/
│   ├── spt_installer.rs       # HardCopy/Symlink install, HDiffPatch .delta patching, shortcuts, EFT cleanup
│   ├── spt_instance.rs        # SPT profile & launcher config.json management
│   ├── spt_server.rs          # SPT server process lifecycle (native Linux +x / Wine fallback / Windows hidden)
│   └── spt_utils.rs           # SPT_Runtime / SPT / root layout & server binary detection
├── ui/
│   ├── header.rs, menu.rs, menu_choice.rs, menu_factory.rs, page.rs, progress_bar.rs
│   └── pages/                 # Install, Update, Uninstall, Browse & Firewall pages + PageFunctions
└── utils/
    ├── con_utils.rs           # crossterm colors, cursor control, keypress input, terminal restore
    ├── file_utils.rs          # Folder picker, copy, HTTP download, zip/tar.gz extract, symlinks, .lnk shortcuts
    ├── fw_utils.rs            # Native Windows Firewall COM API (no-op on Linux)
    ├── http_utils.rs          # ureq + rustls (ring provider) standard & insecure TLS agents
    ├── json_utils.rs          # Order-preserving JSON & JSONC (comments + trailing commas) reader/writer
    ├── pe_utils.rs            # Cross-platform PE FileVersion parser (pelite)
    ├── proc_utils.rs          # Process execution, UAC elevation (ShellExecuteExW), running-process checks
    └── sec_utils.rs           # Admin / root elevation check
```

## Key Design Rules & Gotchas

### 1. GitHub Release Selection (`fika_installer.rs`, `globals.rs`)
- All four release endpoints query `?per_page=25` instead of `/releases/latest` so both supported SPT lines (e.g. SPT 4.1.7 / EFT `0.16.9.40743` and SPT 5.0.0 / EFT `1.3.5.48982`) are checked.
- `draft` releases are always skipped; non-prerelease exact matches are preferred.
- When a repo's **newest non-draft release** contains `Compatible with EFT <version>` (`Fika-Plugin`, `Fika-Server-CSharp`, `Fika-Headless`), exact matching against `EscapeFromTarkov.exe`'s PE `FileVersion` is strictly enforced.
  - **Never silently fall back to the latest release** if `get_eft_version()` returns `None`—return an error instead so an SPT 5.0 build is never accidentally installed onto an SPT 4.1 client (missing `BepInEx.Core`).
- Repos without EFT version tags (e.g. `Fika-Headless-Manager`) fall back to the newest non-draft release.
- Always log `Detected EFT version: ...` (or warning on failure) and `Selected <package> release: ...` for `fika-installer.log` debugging.

### 2. Symlinking `EscapeFromTarkov_Data/` (`spt_installer.rs`, `file_utils.rs`, `cli.rs`)
- With `InstallMethod::Symlink`, **`EscapeFromTarkov_Data/` is created as a real directory**:
  - Every immediate child inside it is symlinked (`symlink_dir` for directories, `symlink_file` for files on Windows; `std::os::unix::fs::symlink` on Linux).
  - **`EscapeFromTarkov_Data/Managed/` is always hard-copied** (not symlinked) to avoid issues with headless-on-same-PC setups (SPT 4.1 and earlier).
- Remember Rust's argument order is `(original, link)` — the reverse of .NET's `Directory.CreateSymbolicLink(link, target)`.
- On Windows without admin or Developer Mode, symlink creation is batched through a **single** elevated call to `Fika-Installer.exe create-symlink-dir-contents <fromDir> <toDir> Managed` so the user gets at most one UAC prompt.

### 3. Windows Firewall Rules (`fw_utils.rs`)
- Uses the **native Windows Firewall COM API** (`INetFwPolicy2` / `INetFwRules` / `INetFwRule`) via `windows` v0.59 — **do not** shell out to PowerShell.
- Rules created (inbound Allow, `NET_FW_PROFILE2_ALL`):
  - `Fika (SPT) - TCP 6969` → resolved via `SptUtils::resolve_spt_runtime_dir` + `SptUtils::resolve_server_exe` (`SPT_Runtime\SPT.Server.exe`, **not** the legacy `SPT\` folder).
  - `Fika (Core) - UDP 25565` → `EscapeFromTarkov.exe`.
- On Linux, firewall operations are no-ops and the menu entry is hidden behind `#[cfg(windows)]`.

### 4. Linux Support
- **SPT detection & launch:** Supports `SPT_Runtime/`, `SPT/`, or root layouts containing `SPT.Server.Linux` / `SPT.Server` (auto-`chmod +x` before spawning) as well as Wine/Proton `SPT.Server.exe` fallback.
- **Release assets:** Prefers Linux-specific `.tar.gz`/`.tgz`/`.zip` matching the target arch (e.g. `Fika Headless Manager *-linux-x64.tar.gz`) and falls back to platform-agnostic `.zip` mod archives; `.tar.gz` extraction preserves Unix permissions.
- **Folder picker:** Uses `zenity` / `kdialog` when `DISPLAY`/`WAYLAND_DISPLAY` is set, otherwise prompts in the terminal with `~` expansion.
- **PE version reading:** `pe_utils.rs` uses `pelite` so `EscapeFromTarkov.exe` version checking works identically on Linux and Windows.
- **Windows-only features:** `.lnk` shortcuts, `winhttp.dll` preload, and Firewall COM rules are gated behind `#[cfg(windows)]`.

### 5. Dependencies & Quirks
- `hdiffpatch-rs` is pulled from GitHub pinned to a commit `rev` in `Cargo.toml` (not on crates.io). `spt_installer.rs` wraps `HDiff::apply()` in `catch_unwind` to handle malformed deltas without aborting.
- `ureq` v3 uses `rustls` with the `ring` crypto provider (`http_utils.rs`) explicitly so `aws-lc-rs` is not required.
- `serde_json` enables `preserve_order` so editing `fika.jsonc` / `config.json` keeps key ordering intact; `strip_jsonc` handles BOM, `//` and `/* */` comments, and trailing commas.
- `VERSION_STRING` comes directly from `env!("CARGO_PKG_VERSION")` — bump the version only in `rust/Cargo.toml`.

## Conventions
- Keep modules focused; mirror the `fika/`, `spt/`, `models/`, `ui/`, `utils/` layout.
- Keep unit tests in `#[cfg(test)] mod tests` blocks inside the relevant module (they are stripped from release binaries and must run offline without network access).
- Ensure changes compile cleanly with zero warnings on both Windows (`cargo test` / `cargo build --release`) and Linux (`cfg(unix)` / `cfg(not(windows))` branches).
