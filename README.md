<img src="assets/logo.svg" width="96" alt="">

# Codex Switch

Switch between saved Codex accounts from the macOS menu bar. See the active account, plan, and remaining usage without leaving your current app.

[Download the latest DMG](https://github.com/nhaidaar/codex-switch/releases/latest) · Apple Silicon · macOS 15 or later

## Install

1. Open the DMG and drag **Codex Switch** to **Applications**.
2. Open **Codex Switch** from Applications. Look for the `>_` icon in the menu bar.
3. Click the icon. The checkmark shows the active account. Choose another account to switch.

> [!WARNING]
> This release is ad hoc signed and has not been notarized by Apple. macOS may block the first launch. Only proceed if you trust the source. See [Apple’s guidance on opening downloaded apps](https://support.apple.com/en-us/102445).

You don’t need to install `codex-auth`, Node.js, or Rust to run the app. Codex Switch bundles [codex-auth](https://github.com/Loongphy/codex-auth) and uses its local account store in `~/.codex`.

## Add accounts

If you’re already signed in, open the menu to save the current account. To add another account, use the [Codex CLI](https://developers.openai.com/codex/cli/) in Terminal.

```sh
codex login
```

After signing in, reopen the menu to save that account. Repeat for each account. You can also run the bundled helper directly with `"/Applications/Codex Switch.app/Contents/MacOS/codex-auth" login`, which calls the Codex CLI and saves the account.

## Usage and switching

- Opening the menu reads local usage. **Refresh Usage** requests fresh data for all accounts. A stale percentage is the last measurement before a reset.
- **Check for Updates…** compares your installed version with the latest stable GitHub release. Progress and the result appear beside the menu bar icon. The result stays in the menu until your next check. If an update is available, choose **View Release** to download it. Installation is manual.
- Switching changes the shared Codex credentials. [Daemon reloads or restarts](https://github.com/Loongphy/codex-auth/blob/main/docs/commands/switch.md) can interrupt active sessions. Finish your current turn first. Restart any client that still shows the old account.
- The app stays in the menu bar until you quit. It does not add a login item.

## Build from source

Use a Mac with Xcode Command Line Tools and Rust 1.99 or newer. The build downloads the pinned [Rune](https://github.com/anomalyco/rune) revision and verifies the native codex-auth package against its SHA-256 checksum.

```sh
cargo test --release --locked
./bundle.sh
```

Find the DMG and its `.sha256` file in `target/`. The [app icon](assets/logo.svg) and [menu bar glyph](assets/tray.svg) have separate SVG sources.

Each push to `main` runs the [macOS workflow](.github/workflows/macos.yml). Download the Apple Silicon DMG and checksum from the workflow run’s artifacts. Publishing a GitHub release is a separate step.

## License

[MIT](LICENSE). See [third-party notices](assets/ThirdPartyNotices.txt) and the bundled codex-auth license. Codex Switch is an independent project and is not affiliated with OpenAI.
