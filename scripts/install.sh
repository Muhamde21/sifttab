#!/usr/bin/env bash
set -euo pipefail

REPO="Muhamde21/sifttab"
INSTALL_DIR="${HOME}/.local/bin"
BIN_PATH="${INSTALL_DIR}/sifttab"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
APP_DIR="${HOME}/.local/share/applications"
MODE="${1:-binary}"

echo "==> SiftTab Linux Installer"

# 1. Install runtime dependencies per distro
if command -v dnf >/dev/null 2>&1; then
  echo "==> Detected Fedora/DNF"
  if [[ "$MODE" == "--from-source" ]]; then
    sudo dnf install -y webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel pkg-config git curl
  else
    sudo dnf install -y webkit2gtk4.1 gtk3 libappindicator-gtk3 librsvg2 curl
  fi
elif command -v apt-get >/dev/null 2>&1; then
  echo "==> Detected Debian/Ubuntu/APT"
  sudo apt-get update
  if [[ "$MODE" == "--from-source" ]]; then
    sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev pkg-config git curl
  else
    sudo apt-get install -y libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 librsvg2-2 curl
  fi
elif command -v pacman >/dev/null 2>&1; then
  echo "==> Detected Arch/Pacman"
  sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg pkgconf git curl
elif command -v zypper >/dev/null 2>&1; then
  echo "==> Detected openSUSE/Zypper"
  sudo zypper install -y webkit2gtk3-devel gtk3-devel libayatana-appindicator3-devel librsvg-devel pkg-config git curl
else
  echo "Warning: Unknown package manager. Ensure WebKitGTK 4.1, GTK 3, and librsvg2 are installed."
fi

mkdir -p "$INSTALL_DIR" "$ICON_DIR" "$APP_DIR"

# 2. Install binary (either download from GitHub Releases or build from source)
if [[ "$MODE" == "--from-source" ]]; then
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: Rust (cargo) not found. Install it from https://rustup.rs"
    exit 1
  fi
  echo "==> Cloning and building from source..."
  git clone --depth 1 "https://github.com/${REPO}.git" "${TMP_DIR}/sifttab"
  (cd "${TMP_DIR}/sifttab" && cargo build --release)
  cp "${TMP_DIR}/sifttab/target/release/sifttab" "$BIN_PATH"
  cp "${TMP_DIR}/sifttab/assets/lite-icon.svg" "${ICON_DIR}/sifttab.svg"
else
  echo "==> Downloading latest Linux release from GitHub..."
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
  curl -fL "${BASE_URL}/sifttab-linux-x86_64" -o "$BIN_PATH"
  curl -fL "${BASE_URL}/sifttab-linux-x86_64.sha256" -o "${BIN_PATH}.sha256"
  echo "==> Verifying SHA-256..."
  EXPECTED="$(awk '{print $1}' "${BIN_PATH}.sha256")"
  ACTUAL="$(sha256sum "$BIN_PATH" | awk '{print $1}')"
  rm -f "${BIN_PATH}.sha256"
  if [[ "$EXPECTED" != "$ACTUAL" ]]; then
    rm -f "$BIN_PATH"
    echo "Error: SHA-256 mismatch! Installation aborted."
    exit 1
  fi
  curl -fsSL "https://raw.githubusercontent.com/${REPO}/master/assets/lite-icon.svg" -o "${ICON_DIR}/sifttab.svg" || true
fi

chmod +x "$BIN_PATH"

# 3. Create desktop entry for GNOME/KDE app menu
cat > "${APP_DIR}/sifttab.desktop" <<EOF
[Desktop Entry]
Name=SiftTab
Comment=Ultra-light web browser built with Rust & WebKitGTK
Exec=${BIN_PATH} %U
Icon=sifttab
Terminal=false
Type=Application
Categories=Network;WebBrowser;
MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" || true
fi

echo "==> Installed successfully to ${BIN_PATH}"
echo "==> Launch from your app menu or run: ${BIN_PATH}"
