# Lilyco Desktop (`lilyco42-app`)

Official lightweight native desktop client for [lilyco42.top](https://lilyco42.top/), powered by [`lilyco-webview`](https://github.com/Lyco-team/lilyco-webview) (`tao` + `wry`).

## Features

- **Single-binary native desktop app** (Windows, macOS, Linux) — no Electron runtime bundled.
- **Strict origin sandbox** via `lilyco-webview-core`: allows `https://lilyco42.top` and official first-party subdomains (`moji`, `music`, `cutout`, `2fa.lilyco42.top`), blocking untrusted origins and arbitrary popups.
- **Persistent login & preferences**: isolated per-app WebView profile directory (`~/.lilyco-webview/profiles/top.lilyco42.portal` / `%LOCALAPPDATA%\lilyco-webview\profiles\top.lilyco42.portal`).
- **Embedded manifest & icon**: double-click to launch directly.

## Build locally

```bash
cargo test
cargo build --release
./target/release/lilyco42-app
```

## Releases

Download prebuilt binaries for Linux (`x86_64`), Windows (`x86_64`), and macOS (`arm64`) from [GitHub Releases](https://github.com/Lyco-team/lilyco42-app/releases).
