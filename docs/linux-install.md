# Linux Installation Guide (All Major Distros)

Lite Browser uses **GTK 3** and **WebKitGTK 4.1** (`wry` + `tao`) on Linux.

## 1. Install Runtime / Build Dependencies

### Ubuntu / Debian / Linux Mint / Pop!_OS
```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1 librsvg2-2
# For building from source, install the -dev packages:
sudo apt install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev pkg-config
```

### Fedora / Nobara / RHEL-compatible
```bash
sudo dnf install -y webkit2gtk4.1 gtk3 libappindicator-gtk3 librsvg2
# Build from source:
sudo dnf install -y webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel pkg-config
```

### Arch Linux / Manjaro / EndeavourOS
```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg pkgconf
```

### openSUSE Tumbleweed / Leap
```bash
sudo zypper install -y webkit2gtk3-devel gtk3-devel libayatana-appindicator3-devel librsvg-devel pkg-config
```

## 2. Download Prebuilt Binary from GitHub Releases

```bash
mkdir -p ~/.local/bin
curl -L "https://github.com/Muhamde21/lite-browser/releases/latest/download/lite-browser-linux-x86_64" -o ~/.local/bin/lite-browser
chmod +x ~/.local/bin/lite-browser
~/.local/bin/lite-browser
```

## 3. Build from Source

```bash
git clone https://github.com/Muhamde21/lite-browser.git
cd lite-browser
cargo build --release
./target/release/lite-browser
```

## Optional Antivirus Support on Linux
Install **ClamAV** (`clamscan`) and Lite Browser will automatically scan completed downloads and delete detected threats:
```bash
# Ubuntu/Debian:
sudo apt install -y clamav && sudo freshclam
```
