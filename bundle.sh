#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

cargo build --locked --release
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
arch=$(lipo -archs target/release/codex-switch)
stage=$(mktemp -d target/bundle.XXXXXX)
trap 'rm -r "$stage"' EXIT
app="$stage/Codex Switch.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp target/release/codex-switch "$contents/MacOS/"
cp assets/App.icns assets/ThirdPartyNotices.txt LICENSE "$contents/Resources/"

# Pin the native helper so installed apps need neither Node nor a global CLI.
cli_version=0.4.1
case "$arch" in
  arm64) hash=a37b19e78401d1766ff544a569bf420af8db82feea65852a20557e37de20b51f ;;
  x86_64) hash=141598c027440beb1e17eb3c1d7ac257000125b25f186edf074026561ba8564f ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
package=codex-auth-darwin-${arch/x86_64/x64}
archive="target/$package-$cli_version.tgz"
curl -fsSL --retry 3 "https://registry.npmjs.org/@loongphy/$package/-/$package-$cli_version.tgz" -o "$archive"
echo "$hash  $archive" | shasum -a 256 -c -
cli="$contents/MacOS/codex-auth"
tar -xOf "$archive" package/bin/codex-auth > "$cli"
tar -xOf "$archive" package/LICENSE > "$contents/Resources/codex-auth-LICENSE"
chmod +x "$cli"
test "$("$cli" --version)" = "codex-auth $cli_version"

cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>io.github.nhaidaar.codex-switch</string>
  <key>CFBundleName</key><string>Codex Switch</string>
  <key>CFBundleExecutable</key><string>codex-switch</string>
  <key>CFBundleIconFile</key><string>App.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>LSUIElement</key><true/>
</dict>
</plist>
PLIST

codesign --force --sign - "$cli"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

ln -s /Applications "$stage/Applications"
dmg="Codex-Switch-$version-$arch.dmg"
hdiutil create -ov -format UDZO -fs HFS+ -volname "Codex Switch" -srcfolder "$stage" "target/$dmg"
codesign --sign - "target/$dmg"
(cd target && shasum -a 256 "$dmg" > "$dmg.sha256")
