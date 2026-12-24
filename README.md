# Lilyco Desktop (`lilyco42-app`)

Official lightweight native desktop client for [lilyco42.top](https://lilyco42.top/), powered by [`lilyco-webview`](https://github.com/Lyco-team/lilyco-webview) (`tao` + `wry`).

## Features

- **Native OS installers & single binary**: Windows `.msi` (Start Menu + upgrade/uninstall), Linux `.AppImage` (with `.desktop` & icon), macOS `.dmg` (`Lilyco.app`), plus supplemental `.zip`/`.tar.gz` archives.
- **Strict origin sandbox** via `lilyco-webview-core`: allows `https://lilyco42.top` and official first-party subdomains (`moji`, `music`, `draw`, `cutout`, `2fa`, `ag.lilyco42.top`), blocking untrusted origins and arbitrary popups.
- **Persistent login & preferences**: isolated per-app WebView profile directory (`~/.lilyco-webview/profiles/top.lilyco42.portal` / `%LOCALAPPDATA%\lilyco-webview\profiles\top.lilyco42.portal`).
- **Embedded manifest & icon**: double-click to launch directly.

## Installation & System Requirements

Download from [GitHub Releases](https://github.com/Lyco-team/lilyco42-app/releases) (every artifact includes a `.sha256` checksum):

- **Windows (`x86_64`)**: Run `lilyco42-app-<ver>-windows-x86_64.msi` (uses built-in WebView2; per-user install, no admin required).
- **Linux (`x86_64`)**: `chmod +x lilyco42-app-<ver>-linux-x86_64.AppImage && ./lilyco42-app-<ver>-linux-x86_64.AppImage` (requires system `libgtk-3` & `libwebkit2gtk-4.1`).
- **macOS (`arm64`)**: Open `lilyco42-app-<ver>-macos-arm64.dmg` and drag `Lilyco.app` to `Applications` (unsigned community build; if Gatekeeper prompts, allow in System Settings → Privacy & Security).
- **Android (`universal`)**: Install `lilyco42-app-<ver>-android-universal.apk` (Android 7.0+ / API 24+; native 5-tab mobile navigation bar for 首页/漫画/音乐/AI 绘图/我的, gallery & file download support, cross-subdomain SSO cookies, continuous music playback, Alipay/WeChat checkout handoff, embedded `libmagpie.so`, and automatic release update check).

## Development

```bash
cargo fmt --all -- --check
cargo test
```

See [docs/DESIGN.md](docs/DESIGN.md) for architecture and security boundaries.
