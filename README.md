<img src="assets/logo.svg" width="96" alt="">

# Codex Switch

Switch between saved Codex accounts from the macOS menu bar, Linux system tray, or Windows notification area. See the active account, plan, and remaining usage without leaving your current app.

[Download the latest release](https://github.com/nhaidaar/codex-switch/releases/latest) · macOS 15 or later · Linux · Windows

## Install

### macOS

1. Open the DMG for your Mac (`arm64` for Apple Silicon or `x86_64` for Intel) and drag **Codex Switch** to **Applications**.
2. Open **Codex Switch** from Applications. Look for the `>_` icon in the menu bar.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

> [!WARNING]
> This release is ad hoc signed and has not been notarized by Apple. macOS may block the first launch. Only proceed if you trust the source. See [Apple’s guidance on opening downloaded apps](https://support.apple.com/en-us/102445).

### Linux

1. Extract `Codex-Switch-<version>-linux-<arch>.tar.gz`.
2. Run `./codex-switch` from the extracted folder. Look for the `>_` icon in the system tray.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

The icon needs a StatusNotifierItem tray host such as KDE Plasma, waybar, or XFCE’s panel plugin. GNOME needs an AppIndicator extension. On Debian/Ubuntu install the runtime libraries with `apt-get install libxkbcommon0 libwayland-client0 libxkbcommon-x11-0`; on Fedora use `libxkbcommon libxkbcommon-x11 wayland-client`, and on Arch use `libxkbcommon libxkbcommon-x11 wayland`. **Check for Updates…** also needs `curl` on `PATH`.

### Windows

1. Extract `Codex-Switch-<version>-windows-<arch>.zip`.
2. Run `codex-switch.exe`. Look for the `>_` icon in the notification area; Windows may hide it behind the hidden-icons chevron.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

> [!WARNING]
> Windows builds are not code signed. SmartScreen may warn on first launch. Only proceed if you trust the source.

You don’t need to install `codex-auth`, Node.js, or Rust to run the app. Codex Switch bundles [codex-auth](https://github.com/Loongphy/codex-auth) and uses its local account store in `~/.codex` (`%USERPROFILE%\.codex` on Windows).

## Add accounts

If you’re already signed in, open the menu to save the current account. To add another, install the [Codex CLI](https://developers.openai.com/codex/cli/) and choose **Add Account…** in the tray. Finish signing in through your browser. Codex Switch runs `codex-auth login` and then `codex-auth switch` for the signed-in account so running Codex sessions can pick up the change.

To stop a pending sign-in, reopen the tray and choose **Cancel Login**. Sign-in stops automatically after five minutes. You can close the browser tab afterward.

The tray app needs to find `codex` on its `PATH`. On macOS it also checks `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`. Finish active turns before signing in or switching.

If you run `codex-auth login` yourself in a terminal, follow it with `codex-auth switch <account-key>` to update a running Codex daemon. Only **Add Account…** runs both steps automatically.

## Usage and switching

- Each account shows the percentage left and time until reset for its **5h** and **Weekly** limits when available. Countdowns update when you open the menu or choose **Refresh Usage**. A stale percentage means the reset time has passed or is unknown. **Refresh Usage** requests fresh data for all accounts.
- To remove a saved sign-in from this device, open **Remove Account**, choose the account, then confirm its email or choose **Cancel**. Only inactive accounts appear. Switch to another account first if you want to remove the active one. You can sign in again with **Add Account…**.
- **Check for Updates…** compares your installed version with the latest stable GitHub release. On macOS, **Refresh Usage** and **Check for Updates…** keep the menu open and show progress and results there. The update result stays in the menu until your next check. If an update is available, choose **View Release** to download it. Installation is manual.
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

Find the package and its `.sha256` file in `target/`. The package is a DMG on macOS, a `.tar.gz` on Linux, and a `.zip` on Windows. The tray uses [tray-color.png](assets/tray-color.png) on all platforms.

## Releases

[CI](.github/workflows/ci.yml) tests and packages macOS (Apple Silicon and Intel), Linux x64 and Windows x64. Each run keeps the packages and checksums as artifacts.

To publish a new version, bump the version in `Cargo.toml` and `Cargo.lock` and add a matching `## vX.Y.Z` section with bullet points to [CHANGELOG.md](CHANGELOG.md). On a push to `main`, CI verifies all four packages and publishes a GitHub release with that section and the downloads. Existing releases are left unchanged.

## License

[MIT](LICENSE). See [third-party notices](assets/ThirdPartyNotices.txt) and the bundled codex-auth license. Codex Switch is an independent project and is not affiliated with OpenAI.
