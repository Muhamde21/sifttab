#!/usr/bin/env bash
set -euo pipefail

REPO="Muhamde21/sifttab"
INSTALL_DIR="${HOME}/.local/bin"
BIN_PATH="${INSTALL_DIR}/sifttab"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
APP_DIR="${HOME}/.local/share/applications"
MODE="${1:-binary}"

echo "==> SiftTab Linux Installer"

# 1. Install runtime/build dependencies per distro
if command -v dnf >/dev/null 2>&1; then
  echo "==> Detected Fedora/DNF"
  if [[ "$MODE" == "--from-source" ]]; then
    sudo dnf install -y webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel pkg-config git curl
  else
    sudo dnf install -y webkit2gtk4.1 gtk3 libappindicator-gtk3 librsvg2 curl python3
  fi
elif command -v apt-get >/dev/null 2>&1; then
  echo "==> Detected Debian/Ubuntu/APT"
  sudo apt-get update
  if [[ "$MODE" == "--from-source" ]]; then
    sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev pkg-config git curl
  else
    sudo apt-get install -y libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 librsvg2-2 curl python3
  fi
elif command -v pacman >/dev/null 2>&1; then
  echo "==> Detected Arch/Pacman"
  sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg pkgconf git curl python
elif command -v zypper >/dev/null 2>&1; then
  echo "==> Detected openSUSE/Zypper"
  sudo zypper install -y webkit2gtk3-devel gtk3-devel libayatana-appindicator3-devel librsvg-devel pkg-config git curl python3
else
  echo "Warning: Unknown package manager. Ensure WebKitGTK 4.1, GTK 3, and librsvg2 are installed."
fi

mkdir -p "$INSTALL_DIR" "$ICON_DIR" "$APP_DIR"

resolve_release_asset() {
  local asset_name="$1"
  local api_json=""
  api_json="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null || true)"
  if [[ -z "$api_json" ]]; then
    api_json="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases" 2>/dev/null || true)"
  fi
  python3 - "$asset_name" "$api_json" <<'PY'
import json, sys
name, raw = sys.argv[1], sys.argv[2]
if not raw.strip():
    sys.exit(0)
data = json.loads(raw)
releases = [data] if isinstance(data, dict) else data
for rel in releases:
    for asset in rel.get("assets", []):
        if asset.get("name") == name:
            print(asset.get("browser_download_url", ""))
            sys.exit(0)
PY
}

# 2. Install binary (Release API lookup avoids broken /latest/ tag redirects)
if [[ "$MODE" != "--from-source" ]]; then
  echo "==> Looking up latest Linux release on GitHub..."
  BIN_URL="$(resolve_release_asset "sifttab-linux-x86_64" || true)"
  SUMS_URL="$(resolve_release_asset "SHA256SUMS.txt" || true)"
  if [[ -n "$BIN_URL" ]]; then
    curl -fL "$BIN_URL" -o "$BIN_PATH"
    if [[ -n "$SUMS_URL" ]]; then
      TMP_SUMS="$(mktemp)"
      curl -fL "$SUMS_URL" -o "$TMP_SUMS"
      EXPECTED="$(awk '/sifttab-linux-x86_64$/{print $1}' "$TMP_SUMS" | head -n1)"
      rm -f "$TMP_SUMS"
      if [[ -n "$EXPECTED" ]]; then
        ACTUAL="$(sha256sum "$BIN_PATH" | awk '{print $1}')"
        if [[ "${EXPECTED,,}" != "${ACTUAL,,}" ]]; then
          rm -f "$BIN_PATH"
          echo "Error: SHA-256 mismatch! Installation aborted."
          exit 1
        fi
        echo "==> SHA-256 verified OK"
      fi
    fi
    curl -fsSL "https://raw.githubusercontent.com/${REPO}/master/assets/lite-icon.svg" -o "${ICON_DIR}/sifttab.svg" || true
  else
    echo "Notice: No published Linux release asset found yet for ${REPO}."
    echo "Run with --from-source to build locally:"
    echo "  curl -fsSL https://raw.githubusercontent.com/${REPO}/master/scripts/install.sh | bash -s -- --from-source"
    exit 1
  fi
else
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
