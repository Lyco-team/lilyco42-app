use lilyco_update::http::{GitHubReleases, ManifestUrl};
use lilyco_update::{check, platform_id, Cache, Provider, Trust, UpdateError, UpdateStatus};
use std::path::PathBuf;

const REPO_OWNER: &str = "Lyco-team";
const REPO_NAME: &str = "lilyco42-app";
const PRIMARY_MANIFEST_URL: &str = "https://lilyco42.top/downloads/app-latest.json";
const TRUSTED_DOWNLOAD_HOSTS: &[&str] = &[
    "lilyco42.top",
    "pan.quark.cn",
    "drive.google.com",
    "github.com",
    "objects.githubusercontent.com",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateNotice {
    pub version: String,
    pub download_url: String,
}

pub fn update_trust() -> Trust {
    Trust::new(TRUSTED_DOWNLOAD_HOSTS.iter().copied())
}

pub fn check_latest(cache_dir: Option<PathBuf>) -> Result<Option<UpdateNotice>, UpdateError> {
    let mut primary = ManifestUrl::new(PRIMARY_MANIFEST_URL);
    if let Some(dir) = cache_dir.clone() {
        primary = primary.with_cache(Cache::new(dir));
    }
    let manifest = match primary.latest() {
        Ok(m) => m,
        Err(_) => {
            let mut fallback = GitHubReleases::new(REPO_OWNER, REPO_NAME);
            if let Some(dir) = cache_dir {
                fallback = fallback.with_cache(Cache::new(dir));
            }
            fallback.latest()?
        }
    };
    evaluate_manifest(env!("CARGO_PKG_VERSION"), manifest, &platform_id())
}

pub fn evaluate_manifest(
    current_version: &str,
    manifest: lilyco_update::Manifest,
    platform: &str,
) -> Result<Option<UpdateNotice>, UpdateError> {
    let status = check(current_version, manifest)?;
    let UpdateStatus::Available {
        latest, manifest, ..
    } = status
    else {
        return Ok(None);
    };
    let trust = update_trust();
    let download_url = match manifest.asset_for(platform) {
        Some(asset) => {
            trust.check_url(&asset.url)?;
            asset.url.clone()
        }
        None => manifest
            .notes_url
            .clone()
            .unwrap_or_else(|| "https://lilyco42.top/downloads/".into()),
    };
    trust.check_url(&download_url)?;
    Ok(Some(UpdateNotice {
        version: latest,
        download_url,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lilyco_update::manifest::{Asset, Manifest};

    fn sample_manifest(version: &str, url: &str) -> Manifest {
        Manifest {
            version: version.into(),
            notes_url: Some("https://lilyco42.top/downloads/".into()),
            assets: vec![Asset {
                platform: "linux-x64".into(),
                url: url.into(),
                sha256: "a".repeat(64),
                size: Some(1024),
            }],
        }
    }

    #[test]
    fn reports_update_when_newer_and_trusted_domestic_or_github() {
        for url in [
            "https://lilyco42.top/downloads/lilyco42-app-windows.msi",
            "https://pan.quark.cn/s/abed67d7c946",
            "https://github.com/Lyco-team/lilyco42-app/releases/download/v9.9.9/lilyco42-app.AppImage",
        ] {
            let m = sample_manifest("9.9.9", url);
            let notice = evaluate_manifest("0.5.0", m, "linux-x64")
                .expect("valid manifest")
                .expect("should detect update");
            assert_eq!(notice.version, "9.9.9");
            assert_eq!(notice.download_url, url);
        }
    }

    #[test]
    fn returns_none_when_up_to_date() {
        let m = sample_manifest(
            "0.5.0",
            "https://lilyco42.top/downloads/lilyco42-app-windows.msi",
        );
        assert_eq!(evaluate_manifest("0.5.0", m, "linux-x64").unwrap(), None);
    }

    #[test]
    fn rejects_untrusted_download_host() {
        let m = sample_manifest("9.9.9", "https://evil.example.com/fake.AppImage");
        let err = evaluate_manifest("0.5.0", m, "linux-x64").unwrap_err();
        assert!(matches!(err, UpdateError::UntrustedHost { .. }));
    }
}
