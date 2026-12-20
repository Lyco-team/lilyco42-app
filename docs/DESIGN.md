# Design & Architecture (`lilyco42-app`)

## Goal

Provide an official, lightweight (~650 KiB compressed), native desktop client for `https://lilyco42.top/` that reuses the [`lilyco-webview`](https://github.com/Lyco-team/lilyco-webview) core security boundary while maintaining independent product versioning, branding, and native OS installers.

## Architecture & Why

- **Engine / Product Separation**: `Lyco-team/lilyco-webview` owns manifest schema validation and generic runtime primitives; `Lyco-team/lilyco42-app` embeds `app.toml` and `assets/lilyco-icon.png` directly into a double-click single binary.
- **Zero-Trust Navigation Boundary**: `lilyco-webview-core::Manifest::parse` strictly validates `app.toml` at startup (`#[serde(deny_unknown_fields)]`). Navigation is restricted to `https://lilyco42.top` and explicit first-party HTTPS subdomains (`moji`, `music`, `cutout`, `2fa.lilyco42.top`). Allowed `target="_blank"` links navigate in-place via `EventLoopProxy`; all other popups and origins are denied.
- **Persistent Per-App Profile**: `wry::WebContext` stores cookies, unified account sessions, and theme preferences under `~/.lilyco-webview/profiles/top.lilyco42.portal` (Linux/macOS) or `%LOCALAPPDATA%\lilyco-webview\profiles\top.lilyco42.portal` (Windows).
- **Rule of 4 & Zero Panic**: No `.unwrap()` / `.expect()` in production code; every function stays within ≤4 parameters and ≤4 nesting levels.

## Native Installer Delivery (`lyco_dev` Standard)

| Platform | Primary Installer | Supplemental Archive | Signing Status |
| :--- | :--- | :--- | :--- |
| Windows (`x86_64`) | `.msi` (WiX v4/v5, per-user Start Menu + upgrade/uninstall) | `.zip` | Unsigned (community build) |
| Linux (`x86_64`) | `.AppImage` (`AppRun` + `.desktop` + icon) | `.tar.gz` | Unsigned (`chmod +x` to run) |
| macOS (`arm64`) | `.dmg` (`Lilyco.app` + `/Applications` link) | `.tar.gz` | Ad-hoc / unsigned (remove quarantine if prompted) |

All release builds run on GitHub Actions with `--locked` and publish `.sha256` checksums.
