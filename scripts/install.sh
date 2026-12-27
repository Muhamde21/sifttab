#!/usr/bin/env bash
set -euo pipefail

REPO="Muhamde21/sifttab"
INSTALL_DIR="${HOME}/.local/bin"
BIN_PATH="${INSTALL_DIR}/sifttab"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
APP_DIR="${HOME}/.local/share/applications"
MODE="${1:-binary}"

echo "==> SiftTab Linux Installer"

if [[ "$MODE" != "--from-source" ]]; then
  ARCH="$(uname -m)"
  if [[ "$ARCH" != "x86_64" ]]; then
    echo "Error: Prebuilt Linux binary is x86_64 only (detected: ${ARCH})." >&2
    echo "Run with --from-source to build for ${ARCH}." >&2
    exit 1
  fi
fi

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

# Resolve both the binary URL and SHA256SUMS.txt URL from the exact same release
# in a single API request, piping JSON via stdin to avoid ARG_MAX / MAX_ARG_STRLEN.
resolve_release_assets() {
  local asset_name="$1"
  local api_json=""
  api_json="$(curl -fsSL -H "User-Agent: sifttab-installer" "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null || true)"
  if [[ -z "$api_json" ]]; then
    api_json="$(curl -fsSL -H "User-Agent: sifttab-installer" "https://api.github.com/repos/${REPO}/releases" 2>/dev/null || true)"
  fi
  if [[ -z "$api_json" ]]; then
    return 0
  fi
  printf '%s' "$api_json" | python3 - "$asset_name" <<'PY'
import json, sys
name = sys.argv[1]
raw = sys.stdin.read()
if not raw.strip():
    sys.exit(0)
data = json.loads(raw)
releases = [data] if isinstance(data, dict) else data
for rel in releases:
    bin_url = ""
    sums_url = ""
    for asset in rel.get("assets", []):
        if asset.get("name") == name:
            bin_url = asset.get("browser_download_url", "")
        elif asset.get("name") == "SHA256SUMS.txt":
            sums_url = asset.get("browser_download_url", "")
    if bin_url:
        print(f"{bin_url}\t{sums_url}")
        sys.exit(0)
PY
}

# 2. Install binary (Release API lookup avoids broken /latest/ tag redirects)
if [[ "$MODE" != "--from-source" ]]; then
  echo "==> Looking up latest Linux release on GitHub..."
  ASSET_LINE="$(resolve_release_assets "sifttab-linux-x86_64" || true)"
  IFS=$'\t' read -r BIN_URL SUMS_URL <<< "$ASSET_LINE"
  if [[ -n "${BIN_URL:-}" ]]; then
    if [[ -z "${SUMS_URL:-}" ]]; then
      echo "Error: SHA256SUMS.txt missing from release. Installation aborted." >&2
      exit 1
    fi
    TMP_BIN="$(mktemp "${INSTALL_DIR}/.sifttab.tmp.XXXXXX")"
    TMP_SUMS="$(mktemp)"
    trap 'rm -f "$TMP_BIN" "$TMP_SUMS"' EXIT
    curl -fL "$BIN_URL" -o "$TMP_BIN"
    curl -fL "$SUMS_URL" -o "$TMP_SUMS"
    EXPECTED="$(awk '$2 == "sifttab-linux-x86_64" {print $1; exit}' "$TMP_SUMS")"
    if [[ -z "$EXPECTED" ]]; then
      echo "Error: No SHA-256 entry for sifttab-linux-x86_64 in SHA256SUMS.txt. Installation aborted." >&2
      exit 1
    fi
    ACTUAL="$(sha256sum "$TMP_BIN" | awk '{print $1}')"
    if [[ "${EXPECTED,,}" != "${ACTUAL,,}" ]]; then
      echo "Error: SHA-256 mismatch! Installation aborted." >&2
      exit 1
    fi
    echo "==> SHA-256 verified OK"
    chmod +x "$TMP_BIN"
    mv -f "$TMP_BIN" "$BIN_PATH"
    trap - EXIT
    rm -f "$TMP_SUMS"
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
Exec="${BIN_PATH}" %U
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
