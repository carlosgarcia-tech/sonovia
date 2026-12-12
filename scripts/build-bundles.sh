#!/usr/bin/env bash
# Builds the desktop installers for the current platform.
#
# Linux: DEB, RPM and AppImage. Windows (Git Bash): NSIS and MSI.
# The frontend is built by `tauri build` through `beforeBuildCommand`, so this
# script only installs the Node dependencies first.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

case "$(uname -s)" in
  Linux*) bundles="deb,rpm,appimage" ;;
  MINGW*|MSYS*|CYGWIN*) bundles="nsis,msi" ;;
  *)
    echo "unsupported platform for bundling: $(uname -s)" >&2
    exit 1
    ;;
esac

cd apps/desktop
npm ci
npm run tauri build -- --bundles "$bundles"
