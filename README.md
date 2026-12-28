<img src="assets/logo.svg" width="96" alt="">

# Codex Switch

Switch between saved Codex accounts from the macOS menu bar, Linux system tray, or Windows notification area. See the active account, plan, and remaining usage without leaving your current app.

[Download the latest release](https://github.com/nhaidaar/codex-switch/releases/latest) · macOS 15 or later · Linux · Windows

## Install

### macOS

1. Open the DMG and drag **Codex Switch** to **Applications**.
2. Open **Codex Switch** from Applications. Look for the `>_` icon in the menu bar.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

> [!WARNING]
> This release is ad hoc signed and has not been notarized by Apple. macOS may block the first launch. Only proceed if you trust the source. See [Apple’s guidance on opening downloaded apps](https://support.apple.com/en-us/102445).

### Linux

1. Extract `Codex-Switch-<version>-linux-<arch>.tar.gz`.
2. Run `./codex-switch` from the extracted folder. Look for the `>_` icon in the system tray.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

The icon needs a StatusNotifierItem tray host such as KDE Plasma, waybar, or XFCE’s panel plugin. GNOME needs an AppIndicator extension. On Debian/Ubuntu install the runtime libraries with `apt-get install libxkbcommon0 libwayland-client0 libxkbcommon-x11-0`; on Fedora use `libxkbcommon libxkbcommon-x11 wayland-client`, and on Arch use `libxkbcommon libxkbcommon-x11 wayland`.

### Windows

1. Extract `Codex-Switch-<version>-windows-<arch>.zip`.
2. Run `codex-switch.exe`. Look for the `>_` icon in the notification area; Windows may hide it behind the hidden-icons chevron.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

> [!WARNING]
> Windows builds are not code signed. SmartScreen may warn on first launch. Only proceed if you trust the source.

You don’t need to install `codex-auth`, Node.js, or Rust to run the app. Codex Switch bundles [codex-auth](https://github.com/Loongphy/codex-auth) and uses its local account store in `~/.codex` (`%USERPROFILE%\.codex` on Windows).

## Add accounts

If you’re already signed in, open the menu to save the current account. To add another account, use the [Codex CLI](https://developers.openai.com/codex/cli/) in a terminal.

```sh
codex login
```

After signing in, reopen the menu to save that account. Repeat for each account. You can also run the bundled helper directly with `"/Applications/Codex Switch.app/Contents/MacOS/codex-auth" login` on macOS, `./codex-auth login` on Linux, or `.\codex-auth.exe login` on Windows, which calls the Codex CLI and saves the account.

## Usage and switching

- Opening the menu reads local usage. **Refresh Usage** requests fresh data for all accounts. A stale percentage is the last measurement before a reset.
- Switching changes the shared Codex credentials. [Daemon reloads or restarts](https://github.com/Loongphy/codex-auth/blob/main/docs/commands/switch.md) can interrupt active sessions. Finish your current turn first. Restart any client that still shows the old account.
- The app stays in the menu bar or system tray until you quit. It does not add a login item.

## Build from source

Use Rust 1.99 or newer. The build downloads the pinned [Rune](https://github.com/anomalyco/rune) revision and verifies the native codex-auth package against its SHA-256 checksum.

### macOS

Use a Mac with Xcode Command Line Tools.

```sh
cargo test --release --locked
./bundle.sh
```

### Linux

```sh
cargo test --release --locked
./bundle.sh
```

The bundle script packages the x64 or arm64 build matching your machine and needs `curl`, `tar`, and `sha256sum`.

### Windows

Use the MSVC toolchain with the Visual Studio C++ build tools.

```powershell
cargo test --release --locked
.\bundle.ps1
```

Find the package and its `.sha256` file in `target/`: a DMG on macOS, a `.tar.gz` on Linux, and a `.zip` on Windows. The editable [SVG logo](assets/logo.svg) supplies the app icon and the macOS menu bar glyph.

## License

[MIT](LICENSE). See [third-party notices](assets/ThirdPartyNotices.txt) and the bundled codex-auth license. Codex Switch is an independent project and is not affiliated with OpenAI.
