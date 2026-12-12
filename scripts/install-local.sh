#!/bin/bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

if [[ -n "${SPRITZ_SIGN_IDENTITY:-}" ]]; then
  SIGN_IDENTITY="$SPRITZ_SIGN_IDENTITY"
else
  SIGN_IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n 1 || true)"
  if [[ -z "$SIGN_IDENTITY" ]]; then
    SIGN_IDENTITY="-"
  fi
fi

SKIP_BUILD="${SPRITZ_SKIP_BUILD:-0}"
if [[ "${1:-}" == "--skip-build" ]]; then
  SKIP_BUILD=1
fi

if [[ "$SKIP_BUILD" != "1" ]]; then
  "$REPO_ROOT/scripts/build.sh" --release
fi

APP_PATH="$REPO_ROOT/target/bundle-release/Spritz.app"
if [[ "$SIGN_IDENTITY" == "-" ]]; then
  codesign --force --sign - \
    --entitlements "$REPO_ROOT/macos/Resources/Spritz.entitlements" "$APP_PATH"
else
  codesign --force --sign "$SIGN_IDENTITY" --timestamp --options runtime \
    --entitlements "$REPO_ROOT/macos/Resources/Spritz.entitlements" "$APP_PATH"
fi
codesign --verify --deep --strict "$APP_PATH"

exec "$REPO_ROOT/scripts/install-verified.sh" "$APP_PATH"
