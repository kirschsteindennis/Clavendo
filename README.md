# Clavendo

A local-first, cross-platform password manager written in Rust, with a modern
Apple-inspired interface, browser autofill and auto-type for desktop apps.

![Status](https://img.shields.io/badge/status-early%20development-orange)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-blue)

> **Note:** Clavendo has not been independently security-audited. Use it at your
> own risk and keep backups of your vault file.

## Table of contents

- [Features](#features)
- [Download and installation](#download-and-installation)
- [Browser extension](#browser-extension)
- [Auto-type for apps and game launchers](#auto-type-for-apps-and-game-launchers)
- [Syncing between devices](#syncing-between-devices)
- [Security design](#security-design)
- [Vault file format](#vault-file-format)
- [Project structure](#project-structure)
- [Building from source](#building-from-source)
- [Automatic updates](#automatic-updates)
- [Known limitations](#known-limitations)
- [Contributing](#contributing)
- [License](#license)

## Features

- Encrypted local vault protected by a master password
- Password generator (length, symbols, ambiguous-character avoidance)
- Search, filters for websites and apps, light and dark theme
- Copy to clipboard with automatic clearing (only if the clipboard is unchanged)
- Auto-lock after inactivity and when the window is minimized
- Chrome, Edge and Firefox extension with per-site approval
- Auto-type for desktop apps and game launchers, global shortcut
  (`Ctrl+Alt+Shift+K`)
- Configurable vault location, e.g. a cloud-synced folder
- Signed automatic updates
- Windows, macOS and Linux (X11)

## Download and installation

Download the installer for your system from the
[Releases](https://github.com/kirschsteindennis/Clavendo/releases) page:

| System | File |
|---|---|
| Windows | `Clavendo_<version>_x64-setup.exe` |
| macOS | `Clavendo_<version>_aarch64.dmg` (Apple Silicon) or `_x64.dmg` (Intel) |
| Linux | `.AppImage` or `.deb` |

Installers are currently not code-signed. Windows SmartScreen and macOS
Gatekeeper may show a warning on first start.

On first launch you create a master password (minimum 12 characters). It
**cannot be recovered**. If you forget it, your data is lost.

Linux build dependencies and runtime packages: `libwebkit2gtk-4.1`, `libxdo`.

## Browser extension

1. Download `clavendo-browser-extension-<version>.zip` from the release and
   unzip it.
2. Open `chrome://extensions` (or `edge://extensions`), enable developer mode,
   and choose **Load unpacked**.
3. In Clavendo, open **Settings, Browser**, enable the integration and click
   **Set up browser connection**.
4. Firefox: load the extension as a temporary add-on from
   `about:debugging` until a signed version is published.

Autofill works only on click. The first request for each website must be
approved in the Clavendo window. Approvals last 15 minutes or until the vault
locks. Only HTTPS pages (and `localhost`) are served, and the domain match is
enforced inside the desktop app.

## Auto-type for apps and game launchers

Select an entry and click **Auto-type**. The window hides, and after four
seconds Clavendo types the username, a Tab and the password into the focused
window. No Enter key is sent.

- Windows: does not work with windows running as administrator unless Clavendo
  does too.
- macOS: grant the *Accessibility* permission when asked.
- Linux: X11 only. Wayland does not allow simulated key presses.
- Some games read keys directly from the driver; use the clipboard instead.

## Syncing between devices

The vault is a single self-contained file. Copy it to another device, or place
it in a folder synced by your cloud provider (**Settings, Vault, Copy vault to
another folder**), and open it there with **Use existing vault**. Concurrent edits
on two devices are not merged: the last saved file wins.

## Security design

| Topic | Implementation |
|---|---|
| Key derivation | Argon2id (64 MiB, 3 iterations by default), parameters stored in the file |
| Encryption | XChaCha20-Poly1305 with a fresh random nonce on every save |
| Integrity | The file header is authenticated as associated data |
| Memory | Keys and decrypted buffers use `zeroize` |
| Clipboard | Cleared after a timeout, only if unchanged; excluded from history on Windows |
| UI | Secrets stay in the Rust process; the web view requests them one at a time |
| Browser bridge | Loopback TCP, random token per start, file readable only by the user, per-site approval |
| Updates | Signature-verified (minisign) before installation |

Known gaps: entry strings are not yet zeroized in every code path, and malware
running as your user can still observe keystrokes and the screen.

## Vault file format

```
Offset  Size  Content
0       4     Magic "RPWM"
4       1     Format version
5       4     Argon2 memory cost (KiB), little endian
9       4     Argon2 iterations
13      4     Argon2 parallelism
17      16    Salt
33      24    Nonce
57      ...   Ciphertext (includes 16-byte Poly1305 tag)
```

## Project structure

```
Clavendo/
├── vault-core/          Crypto, vault format, password generator
├── app-settings/        Local settings and platform paths
├── browser-link/        Protocol and domain matching shared by app and host
├── browser-host/        Native messaging host started by the browser
├── browser-extension/   Chrome/Edge/Firefox extension (Manifest V3)
├── app/
│   ├── src-tauri/       Tauri backend (Rust)
│   └── ui/              Frontend (plain HTML, CSS, JavaScript)
└── .github/workflows/   CI and release pipeline
```

## Building from source

Requirements: [Rust](https://rustup.rs), the Tauri CLI and the platform
dependencies for Tauri 2.

```bash
cargo install tauri-cli --version "^2.0" --locked

# Linux only
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

```bash
cargo test --workspace      # run all tests
cargo build -p browser-host # needed once for the browser connection in dev
cd app
cargo tauri dev             # start the app
```

On Windows use PowerShell or the Developer PowerShell for Visual Studio, not Git
Bash, because the GNU `link` shadows the MSVC linker.

Required repository secrets: `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
(create with `cargo tauri signer generate`).

## Automatic updates

Clavendo checks the latest GitHub release for a signed `latest.json` on start
and on demand (**Settings, Updates**). Updates are downloaded, verified against
the public key embedded in the app, installed, and the app restarts. The only
network request made is this update check.

## Known limitations

- Linux: Wayland is not supported for auto-type; auto-update works with the
  AppImage.
- Autofill covers the top frame only (no iframes or closed shadow DOM).
- No saving of new credentials from the browser yet.
- Installers are not code-signed or notarized.

## Contributing

Issues and pull requests are welcome. Please run `cargo test --workspace`
before submitting.

## License

No license has been chosen yet. An appropiate `LICENSE` file will be commited before accepting contributions.