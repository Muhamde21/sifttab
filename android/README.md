# SiftTab Android

Lightweight, fast, privacy-focused Android browser built with **Kotlin + Jetpack Compose + Android WebView**, bringing the core features of [SiftTab desktop](https://github.com/Muhamde21/sifttab) to mobile with zero heavy third-party dependencies.

## Features (v0.7.0)
- **Broad Device Support (`minSdk = 23`):** Android 6.0+ phones, tablets, foldables, and **older & modern Android TV / Google TV** (`LEANBACK_LAUNCHER`, `tv_banner.xml`, `touchscreen required="false"`).
- **In-App Auto-Update Checker:** Checks GitHub Releases automatically on launch and shows an unobtrusive Download / Skip banner.
- **Custom SiftTab Launcher Icon** (`#12A594` teal mark on `#0F1115`).
- **Smart Address Bar:** DuckDuckGo / Google / Brave / Bing, bangs (`!gh`, `!yt`, `!wiki`, `!r`, `!so`), **HTTPS-Only**, tracking-param stripping (`utm_*`, `fbclid`, `gclid`), and unsafe-scheme blocking (`javascript:`, `data:text/html`, `file:`).
- **Tab Management & RAM Saver:** Multi-tab switcher, Private tabs, **background tab sleeping** (`WebView.destroy()` preserving `scrollY`), Pin, Mute, Close Others, Close Duplicates, and background `requestAnimationFrame` throttling.
- **Built-in Ad & Tracker Blocker:** `shouldInterceptRequest` domain/suffix blocker with per-site whitelist toggle and live blocked counter.
- **Password Generator & Encrypted Vault:** `SecureRandom` CSPRNG generator (`8–64` chars, lowercase/uppercase/digits/symbols, ambiguous-char exclusion, entropy readout) + local `vault.enc.json` encrypted with **`AES-256-GCM` + `PBKDF2WithHmacSHA256` (200,000 iterations)** matching SiftTab desktop's envelope format.
- **Bookmarks, History & Reading List** with search/clear controls.
- **Site Permissions & Clear Site Data** (`WebStorage` + cookies/localStorage clearing per origin).
- **Downloads:** Integrated with Android `DownloadManager` + executable download warnings.
- **Fullscreen Video Support** (`onShowCustomView` / `onHideCustomView`) & **YouTube RAM trim** (`backdrop-filter: none` while keeping video playback & previews intact).
- **UI:** Custom Canvas vector icons, Dark/Light themes, **Dark Mode for Websites** (Android 13+), and full **English / Arabic (RTL)** localization.

## Build
```bash
./gradlew assembleRelease
```
Output APK: `app/build/outputs/apk/release/app-release.apk`
