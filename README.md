# Fika-Installer
A cross-platform console application (written in Rust) for installing Fika, Fika-Server, and Fika-Headless on **Windows** and **Linux**.

## Objective
The goal is to make the tool as simple as possible with minimal user interaction. No bloated features, no complex GUI, and no configuration files - just execute and install. It is not a launcher nor a configuration tool, and never will be.

## Features
* Automatically selects the latest compatible release for your installed Escape From Tarkov version (checks the latest 25 GitHub releases for Fika, Fika-Server, and Fika-Headless).
* Install Fika Headless with profile management (create or use an existing headless profile).
* Update Fika or Fika-Headless.
* Duplicate or symlink an SPT folder to save disk space. When symlinking, `EscapeFromTarkov_Data` is created as a real directory with its contents symlinked and `Managed/` hard-copied for headless-on-same-PC compatibility.
* Applies SPT `.delta` HDiffPatch binary patches natively.
* Adds inbound Windows Firewall rules automatically via the native Windows Firewall COM API (`SPT_Runtime\SPT.Server.exe` TCP 6969, `EscapeFromTarkov.exe` UDP 25565), skipping rules that already exist.
* Command-line arguments are supported for automation.

## Usage
* Place the `Fika-Installer` executable in your SPT folder.
* Run `Fika-Installer`.
* Choose "Install Fika".
* Wait for installation to finish.
* Enjoy Fika!

## Advanced usage
There is an "Advanced options" menu with a few additional features:
* "Install Fika in current folder" allows you to install Fika-Core and Fika-Server in the directory where `Fika-Installer` is located. The SPT files will be copied or symlinked.
* "Install Fika Headless" allows you to install Fika-Core and Fika-Headless in the directory where `Fika-Installer` is located. The SPT files will be copied or symlinked.

## CLI
### Supported arguments:
```text
install fika [--path <spt_path>] [--method <HardCopy> <Symlink>]
install headless [--path <spt_path>] [--method <HardCopy> <Symlink>] [--profileId <headless_profile_id>]
update fika
update headless
uninstall
help
```
### Optional arguments:
* `--path <spt_path>` is the EFT/SPT folder path to copy the files from to create a duplicate instance.
* `--method <HardCopy|Symlink>` is the install method. Only works if `--path` is defined.
* `--profileId <headless_profile_id>` is the 24-character headless profile id. If not specified, a new headless profile will be created.

## Admin requirement
On Windows, Fika-Installer requests admin elevation only when needed for firewall configuration or creating symlinks. It does not perform any other modifications to your system.

## Linux Support
Linux is supported out of the box:
* Detects native `SPT.Server.Linux` / `SPT.Launcher.Linux` (automatically sets executable permissions) as well as Wine/Proton `SPT.Server.exe` setups.
* Downloads Linux `.tar.gz`/`.tgz` release assets where published (such as Fika Headless Manager) and falls back to cross-platform `.zip` archives.
* Uses `zenity` or `kdialog` for folder picking when a GUI session is available, with a terminal path prompt (`~` expansion supported) otherwise.
* Skips Windows-only `.lnk` shortcuts and Windows Firewall rules.

## Building
The Rust project lives in [`rust/`](rust/). See [`rust/README.md`](rust/README.md) for build instructions and project structure.

```bash
cd rust
cargo build --release
```
