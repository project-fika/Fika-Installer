# Fika-Installer (Rust)

A cross-platform Rust rewrite of **Fika-Installer** for installing Fika, Fika-Server, and Fika-Headless on **Windows** and **Linux**.

## Features

* Selects the latest compatible release for your installed Escape From Tarkov version (checks the latest 25 GitHub releases for `Fika.Release`, `Fika.Server`, and `Fika-Headless`).
* Install Fika Headless with profile management (create or use an existing headless profile).
* Full Linux adaptation:
  * Supports native `SPT.Server.Linux` / `SPT.Launcher.Linux` (automatically sets `+x` permissions) as well as Wine/Proton `SPT.Server.exe` setups.
  * Automatically selects Linux `.tar.gz` release assets where published (such as `Fika Headless Manager *-linux-x64.tar.gz`) and falls back to cross-platform `.zip` mod archives.
  * Uses `zenity` / `kdialog` folder dialogs when a Linux GUI session is available, with automatic terminal path input (`~` expansion supported) in headless/SSH sessions.
  * Skips Windows-only `.lnk` shortcuts and Windows Firewall configuration on Linux.
* Update Fika or Fika-Headless.
* Apply SPT `.delta` HDiffPatch binary patches natively.
* Verify Escape From Tarkov PE `.exe` version compatibility on both Windows and Linux.
* Duplicate or symlink an SPT installation to save disk space (`EscapeFromTarkov_Data` is created as a real directory with its contents symlinked and `Managed/` hard-copied).
* Native Windows Firewall COM API integration (`SPT_Runtime\SPT.Server.exe` TCP 6969, `EscapeFromTarkov.exe` UDP 25565), skipping existing rules.
* Interactive terminal UI and full CLI automation support.

## Building

Requires Rust (`rustc` / `cargo` 1.85+ for Edition 2024).

### Build natively (Windows or Linux)

```bash
cd rust
cargo build --release
```

The compiled executable will be located at:
* **Windows:** `rust/target/release/Fika-Installer.exe`
* **Linux:** `rust/target/release/Fika-Installer`

### Cross-compiling between Windows and Linux

Using [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild) or [`cross`](https://github.com/cross-rs/cross):

```bash
# Build for Linux (x86_64)
rustup target add x86_64-unknown-linux-gnu
cargo zigbuild --release --target x86_64-unknown-linux-gnu

# Build for Windows (x86_64) from Linux
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

## CLI Usage

Running `Fika-Installer` without arguments launches the interactive console UI.

### Supported CLI arguments

```text
install fika [--path <spt_path>] [--method <HardCopy> <Symlink>]
install headless [--path <spt_path>] [--method <HardCopy> <Symlink>] [--profileId <headless_profile_id>]
update fika
update headless
uninstall
help
```

### Optional arguments

* `--path <spt_path>`: EFT/SPT folder path to copy files from when creating a duplicate instance.
* `--method <HardCopy|Symlink>`: Installation method when `--path` is specified.
* `--profileId <headless_profile_id>`: Existing 24-character headless profile ID (if omitted, a new headless profile is created).

## Project Structure

```text
rust/src/
├── main.rs                  # Entry point, Windows System32 winhttp preload, logger & UI init
├── cli.rs                   # Command-line interface parser
├── globals.rs               # Version constants, paths, and GitHub release definitions
├── github.rs                # GitHub Releases API client
├── logger.rs                # File & console logging backends
├── fika/
│   ├── fika_headless.rs     # Headless profile creation & fika.jsonc management
│   ├── fika_installer.rs    # Release compatibility check, download, extraction & uninstall
│   └── fika_request_handler.rs # SPT/Fika HTTPS API client
├── models/
│   ├── enums/               # FikaPingResult, InstallMethod
│   ├── fika/                # FikaRelease, FikaPingResponse, CreateHeadlessProfileResponse
│   ├── github/              # GitHubRelease, GitHubAsset
│   └── spt/                 # SptProfile
├── spt/
│   ├── spt_installer.rs     # SPT copy/symlink, HDiffPatch .delta patching, shortcuts & cleanup
│   ├── spt_instance.rs      # SPT profile & launcher config reader/writer
│   ├── spt_server.rs        # Background SPT.Server process lifecycle (native on Windows, Wine fallback on Linux)
│   └── spt_utils.rs         # SPT directory detection helpers
├── ui/
│   ├── header.rs            # Console banner
│   ├── menu.rs              # Paginated keypress menu
│   ├── menu_choice.rs       # Menu action items
│   ├── menu_factory.rs      # Menu builders
│   ├── page.rs              # Scoped console page trait
│   ├── progress_bar.rs      # In-place console progress bar
│   └── pages/               # Install, Update, Uninstall, Browse & Firewall pages
└── utils/
    ├── con_utils.rs         # Cross-platform terminal control (crossterm)
    ├── file_utils.rs        # Folder picker, copy, HTTP download, archive extract (zip/tar.gz), symlinks & shortcuts
    ├── fw_utils.rs          # Native Windows Firewall COM API management (no-op on Linux)
    ├── http_utils.rs        # TLS / HTTP agent builders
    ├── json_utils.rs        # JSON & JSONC (comments + trailing commas) serializer/deserializer
    ├── pe_utils.rs          # Cross-platform PE FileVersion parser
    ├── proc_utils.rs        # Process execution, elevation & running-process detection
    └── sec_utils.rs         # Admin / root check
```
