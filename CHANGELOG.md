# Changelog

## v0.1.3

- See how much of each account’s 5-hour and weekly limits remains and how long until each resets. On macOS, both limits appear under the account name in the same clickable row.
- Choose **Remove Account** to remove an inactive sign-in from this device. Confirm the email to finish or choose **Cancel**. To remove the active account, switch to another account first.

## v0.1.2

### Added

- Choose **Add Account…** in the tray to sign in through your browser. This requires the Codex CLI. Choose **Cancel Login** to stop a pending sign-in, or let it time out after five minutes.
- Download native packages for Intel Macs, Linux x64 and Windows x64 alongside the Apple Silicon DMG.
- Use **Check for Updates…** to see whether a newer release is available and open its download page.

### Fixed

- After sign-in, Codex Switch now explicitly switches the running Codex daemon to the account you just added. If Codex is busy, the tray tells you when to restart it.

### Changed

- On macOS, **Refresh Usage** and **Check for Updates…** keep the menu open and show results inline. The menu bar now uses the color tray icon.
- GitHub Releases now include all four packages and their SHA-256 checksums.

[Full changelog since v0.1.0](https://github.com/nhaidaar/codex-switch/compare/v0.1.0...v0.1.2) · [Installation and signing notes](https://github.com/nhaidaar/codex-switch/blob/v0.1.2/README.md#install)
