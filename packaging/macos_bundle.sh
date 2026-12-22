#!/usr/bin/env bash
#
# Build a macOS .app bundle for a Glowing Cat app and wrap it in a .dmg whose
# mounted volume shows the application icon. Everything app-specific comes
# from [package.metadata.glowingcat] (see meta.py).
#
# Usage, from the app's repository root:
#   <kit>/packaging/macos_bundle.sh <target-triple> <output-dir>
#
# Example:
#   ../GlowingCatRustKit/packaging/macos_bundle.sh aarch64-apple-darwin dist
#
# Produces:
#   <output-dir>/<Name>.app   (bundle)
#   <output-dir>/<dmg>.dmg    (disk image; "<Name>-<target>.dmg" unless the
#                              metadata sets dmg_name)
#
# Requires the release binaries in target/<target>/release: the GUI, and when
# the app has them, the launcher shim and the command-line tool.
#
# Signing (optional): set GLOWINGCAT_SIGN_IDENTITY (a full identity), or
# GLOWINGCAT_SIGN_IDENTITY_NAME (the part after "Developer ID Application: "),
# and/or GLOWINGCAT_KEYCHAIN (a keychain to search for the identity). With no
# identity the bundle is left unsigned.

set -euo pipefail

TARGET="${1:?usage: macos_bundle.sh <target-triple> <output-dir>}"
OUT_DIR="${2:?usage: macos_bundle.sh <target-triple> <output-dir>}"

KIT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(pwd)"
[[ -f "$REPO_ROOT/Cargo.toml" ]] || { echo "Run this from the app's repository root" >&2; exit 1; }

META="$(python3 "$KIT_DIR/packaging/meta.py" --shell)"
eval "$META"

RELEASE_DIR="$REPO_ROOT/target/$TARGET/release"
ICNS="$REPO_ROOT/$GC_ICNS"
APP_NAME="$GC_NAME"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
BUNDLE="$OUT_DIR/$APP_NAME.app"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$REPO_ROOT/Cargo.toml" | head -1)"
VERSION="${VERSION:-0.0.0}"
case "$TARGET" in
  aarch64-*) ARCH=arm64 ;;
  x86_64-*) ARCH=x64 ;;
  *) ARCH="${TARGET%%-*}" ;;
esac
DMG_BASE="$GC_DMG_NAME"
DMG_BASE="${DMG_BASE//\{name\}/$APP_NAME}"
DMG_BASE="${DMG_BASE//\{target\}/$TARGET}"
DMG_BASE="${DMG_BASE//\{version\}/$VERSION}"
DMG_BASE="${DMG_BASE//\{arch\}/$ARCH}"
DMG="$OUT_DIR/$DMG_BASE.dmg"

ENTITLEMENTS="$REPO_ROOT/packaging/entitlements.plist"
[[ -f "$ENTITLEMENTS" ]] || ENTITLEMENTS="$KIT_DIR/packaging/entitlements.plist"

echo "==> Building $APP_NAME.app ($TARGET, v$VERSION)"

# ---- Assemble the .app bundle ------------------------------------------------
rm -rf "$BUNDLE"
mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources"
MACOS="$BUNDLE/Contents/MacOS"

# With a launcher, the bundle executable is the launcher shim (named after the
# app): it captures Finder "Open With" / Dock-drop files (which winit doesn't
# forward on a cold launch) and re-execs the GUI with them as arguments. The
# GUI ships beside it under its own name, which must not equal the app name
# case-insensitively (DMG volumes are case-insensitive). Without a launcher
# the GUI is the bundle executable.
INNER=()
if [[ -f "$RELEASE_DIR/$GC_LAUNCHER_BIN" ]]; then
  EXECUTABLE="$APP_NAME"
  cp "$RELEASE_DIR/$GC_LAUNCHER_BIN" "$MACOS/$EXECUTABLE"
  cp "$RELEASE_DIR/$GC_GUI_BIN" "$MACOS/$GC_GUI_BIN"
  chmod +x "$MACOS/$GC_GUI_BIN"
  INNER+=("Contents/MacOS/$GC_GUI_BIN")
else
  EXECUTABLE="$GC_GUI_BIN"
  cp "$RELEASE_DIR/$GC_GUI_BIN" "$MACOS/$EXECUTABLE"
fi
chmod +x "$MACOS/$EXECUTABLE"

# Command-line tool, at the path the metadata gives (under Contents/). Its
# name must not collide case-insensitively with the bundle executable either.
if [[ -n "$GC_CLI" && -f "$RELEASE_DIR/$GC_CLI" ]]; then
  mkdir -p "$(dirname "$BUNDLE/Contents/$GC_MACOS_CLI")"
  cp "$RELEASE_DIR/$GC_CLI" "$BUNDLE/Contents/$GC_MACOS_CLI"
  chmod +x "$BUNDLE/Contents/$GC_MACOS_CLI"
  INNER+=("Contents/$GC_MACOS_CLI")
fi

# Extra resources the app loads at run time, copied to the same relative path
# under Contents/Resources.
if [[ -n "$GC_MACOS_RESOURCES" ]]; then
  mkdir -p "$BUNDLE/Contents/Resources/$GC_MACOS_RESOURCES"
  cp -R "$REPO_ROOT/$GC_MACOS_RESOURCES/." "$BUNDLE/Contents/Resources/$GC_MACOS_RESOURCES/"
fi

cp "$ICNS" "$BUNDLE/Contents/Resources/app_icon.icns"

PLIST="$BUNDLE/Contents/Info.plist"
cat >"$PLIST" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>            <string>$APP_NAME</string>
    <key>CFBundleDisplayName</key>     <string>$APP_NAME</string>
    <key>CFBundleIdentifier</key>      <string>$GC_BUNDLE_ID</string>
    <key>CFBundleVersion</key>         <string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundlePackageType</key>     <string>APPL</string>
    <key>CFBundleExecutable</key>      <string>$EXECUTABLE</string>
    <key>CFBundleIconFile</key>        <string>app_icon</string>
    <key>LSMinimumSystemVersion</key>  <string>$GC_MACOS_MIN</string>
    <key>NSHighResolutionCapable</key> <true/>
PLIST
# App-specific keys (e.g. document types), inserted as written.
if [[ -n "$GC_INFO_PLIST_EXTRA" ]]; then
  cat "$REPO_ROOT/$GC_INFO_PLIST_EXTRA" >>"$PLIST"
fi
printf '</dict>\n</plist>\n' >>"$PLIST"
plutil -lint "$PLIST" >/dev/null

echo "==> Bundle assembled at $BUNDLE"

# ---- Signing -----------------------------------------------------------------
# Resolve the identity:
#   1. GLOWINGCAT_SIGN_IDENTITY      - a full identity string, used as is.
#   2. GLOWINGCAT_SIGN_IDENTITY_NAME - the name after "Developer ID Application: ".
#   3. The first "Developer ID Application" identity in GLOWINGCAT_KEYCHAIN,
#      so a slightly wrong secret value still works.
SIGN_IDENTITY="${GLOWINGCAT_SIGN_IDENTITY:-}"
if [[ -z "$SIGN_IDENTITY" && -n "${GLOWINGCAT_SIGN_IDENTITY_NAME:-}" ]]; then
  _name="${GLOWINGCAT_SIGN_IDENTITY_NAME#Developer ID Application: }"
  SIGN_IDENTITY="Developer ID Application: ${_name}"
fi
KEYCHAIN_ARGS=()
if [[ -n "${GLOWINGCAT_KEYCHAIN:-}" ]]; then
  KEYCHAIN_ARGS=(--keychain "$GLOWINGCAT_KEYCHAIN")
  echo "==> Available codesigning identities in $GLOWINGCAT_KEYCHAIN:"
  security find-identity -v -p codesigning "$GLOWINGCAT_KEYCHAIN" || true
  if [[ -z "$SIGN_IDENTITY" ]]; then
    SIGN_IDENTITY="$(security find-identity -v -p codesigning "$GLOWINGCAT_KEYCHAIN" 2>/dev/null \
      | grep -o '"Developer ID Application:[^"]*"' | head -1 | tr -d '"' || true)"
  fi
fi
echo "==> Resolved signing identity: '${SIGN_IDENTITY:-<none>}'"

sign() {
  codesign --force --options runtime --timestamp \
    --entitlements "$ENTITLEMENTS" \
    --sign "$SIGN_IDENTITY" ${KEYCHAIN_ARGS[@]+"${KEYCHAIN_ARGS[@]}"} \
    "$1"
}

# Sign the .app in place: the inner executables first, then the bundle
# executable, then the bundle, all with the hardened runtime, a secure
# timestamp and the entitlements; then verify. Unsigned when no identity.
sign_app() {
  local app="$1"
  [[ -n "$SIGN_IDENTITY" ]] || { echo "==> No identity; leaving $app unsigned"; return 0; }
  echo "==> Codesigning $app as: $SIGN_IDENTITY"
  local inner
  for inner in ${INNER[@]+"${INNER[@]}"}; do
    sign "$app/$inner"
  done
  sign "$app/Contents/MacOS/$EXECUTABLE"
  sign "$app"
  codesign --verify --deep --strict --verbose=2 "$app"
  echo "==> Signature details for the bundle executable:"
  codesign --display --verbose=4 "$app/Contents/MacOS/$EXECUTABLE" 2>&1 \
    | grep -Ei 'flags|Timestamp|Authority' || true
  echo "==> $app signed and verified"
}

sign_app "$BUNDLE"

# ---- Build a .dmg with a volume icon ----------------------------------------
# Create a writable image from the staged contents, mount it, set the volume's
# custom-icon attribute, then convert it to a compressed read-only image.
DMG_RW="$(mktemp -u).dmg"
STAGING="$(mktemp -d)"
MOUNT_DIR=""
cleanup() {
  if [[ -n "$MOUNT_DIR" && -d "$MOUNT_DIR" ]]; then
    hdiutil detach "$MOUNT_DIR" >/dev/null 2>&1 || true
  fi
  rm -rf "$STAGING" "$DMG_RW"
}
trap cleanup EXIT

# `ditto` (not `cp -R`) keeps the signature's extended attributes; the staged
# copy is re-signed so the sealed signature matches the bytes in the image.
ditto "$BUNDLE" "$STAGING/$APP_NAME.app"
sign_app "$STAGING/$APP_NAME.app"
ln -s /Applications "$STAGING/Applications"
cp "$ICNS" "$STAGING/.VolumeIcon.icns"

echo "==> Creating writable image"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGING" -fs HFS+ \
  -format UDRW -ov "$DMG_RW"

echo "==> Setting volume icon attribute"
MOUNT_DIR="$(mktemp -d)"
hdiutil attach "$DMG_RW" -nobrowse -mountpoint "$MOUNT_DIR" >/dev/null
if command -v SetFile >/dev/null 2>&1; then
  SetFile -a C "$MOUNT_DIR"                    # the volume has a custom icon
  SetFile -a V "$MOUNT_DIR/.VolumeIcon.icns"   # keep the icns hidden
fi
sync
hdiutil detach "$MOUNT_DIR" >/dev/null
MOUNT_DIR=""

echo "==> Converting to compressed image: $DMG"
rm -f "$DMG"
hdiutil convert "$DMG_RW" -format UDZO -o "$DMG" >/dev/null

# Verify the signature inside the finished image, so a broken signature fails
# here (with details) instead of at notarization.
if [[ -n "$SIGN_IDENTITY" ]]; then
  echo "==> Verifying signature inside the finished DMG"
  VERIFY_MNT="$(mktemp -d)"
  hdiutil attach "$DMG" -nobrowse -readonly -mountpoint "$VERIFY_MNT" >/dev/null
  if codesign --verify --deep --strict --verbose=2 "$VERIFY_MNT/$APP_NAME.app"; then
    echo "==> DMG app signature verified"
  else
    echo "ERROR: app signature invalid inside the finished DMG" >&2
    codesign --display --verbose=4 "$VERIFY_MNT/$APP_NAME.app/Contents/MacOS/$EXECUTABLE" 2>&1 || true
    hdiutil detach "$VERIFY_MNT" >/dev/null 2>&1 || true
    exit 1
  fi
  hdiutil detach "$VERIFY_MNT" >/dev/null
  rmdir "$VERIFY_MNT" 2>/dev/null || true
fi

echo "==> Done: $DMG"
