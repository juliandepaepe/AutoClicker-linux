#!/usr/bin/env bash
# Builds AutoClicker.app for Intel and Apple silicon. Run this ON A MAC with Rust (https://rustup.rs) and the Xcode
# command line tools (xcode-select --install). NOT TESTED on a real Mac yet.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=11.0
for t in aarch64 x86_64; do cargo build --locked --release --target "$t-apple-darwin"; done
app=dist/v$version/AutoClicker.app
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/AutoClicker" target/{aarch64,x86_64}-apple-darwin/release/autoclicker
cp LICENSE THIRD-PARTY-LICENSES.txt "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>AutoClicker</string>
  <key>CFBundleIdentifier</key><string>io.autoclicker.AutoClicker</string>
  <key>CFBundleName</key><string>AutoClicker</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
END
codesign --force --sign - "$app"      # signed for this Mac only; other Macs show a warning
(cd "dist/v$version" && ditto -c -k --keepParent AutoClicker.app AutoClicker-macos.zip && shasum -a 256 AutoClicker-macos.zip > AutoClicker-macos.zip.sha256)
echo "Done: dist/v$version/AutoClicker-macos.zip"
