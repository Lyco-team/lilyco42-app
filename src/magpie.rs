use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use url::Url;

pub const DEFAULT_PROVIDER_ID: &str = "lilyco42";
pub const DEFAULT_PROVIDER_NAME: &str = "Lilyco AI (ag.lilyco42.top)";
pub const DEFAULT_BASE_URL: &str = "https://ag.lilyco42.top";
pub const MAGPIE_WEB_ADDR: &str = "127.0.0.1:3425";
pub const MAGPIE_WEB_URL: &str = "http://127.0.0.1:3425";
const ALLOWED_PROVIDER_SUFFIX: &str = ".lilyco42.top";
const ALLOWED_PROVIDER_APEX: &str = "lilyco42.top";

const DEFAULT_MODELS: &[&str] = &[
    "gemini-4-neon",
    "gemini-4-neon-low",
    "gemini-4-neon-medium",
    "gemini-4-neon-high",
    "gemini-4-neon-xhigh",
    "gemini-4-carbon",
    "gemini-4-carbon-medium",
    "gemini-4-carbon-high",
    "gemini-4-hydrogen",
    "gemini-4-hydrogen-medium",
    "gemini-4-hydrogen-high",
    "gemini-3.8-flash",
    "gemini-3.5-flash-lite",
    "claude-sonnet-5-5",
    "claude-sonnet-5-5-medium",
    "claude-sonnet-5-5-high",
    "claude-opus-5-5",
    "claude-opus-5-5-medium",
    "claude-opus-5-5-high",
    "gemini-3.1-flash-image",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchAgentRequest {
    pub agent: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentEntry {
    pub name: String,
    pub model: String,
    pub raw: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncRequest {
    pub api_key: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub models: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MagpieStatus {
    pub platform: &'static str,
    pub magpie_supported: bool,
    pub installed: bool,
    pub running: bool,
    pub web_url: &'static str,
    pub provider_synced: bool,
    pub binary_path: Option<String>,
    pub config_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub ok: bool,
    pub provider_id: String,
    pub models_count: usize,
    pub running: bool,
    pub web_url: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MagpieError {
    InvalidInput(String),
    Io(String),
}

impl std::fmt::Display for MagpieError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::Io(msg) => write!(f, "io error: {msg}"),
        }
    }
}

impl std::error::Error for MagpieError {}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn is_trusted_provider_url(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    lower == ALLOWED_PROVIDER_APEX || lower.ends_with(ALLOWED_PROVIDER_SUFFIX)
}

pub fn is_valid_provider_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn magpie_config_dir() -> Option<PathBuf> {
    if let Some(override_dir) = std::env::var_os("LILYCO_MAGPIE_CONFIG_DIR") {
        return Some(PathBuf::from(override_dir));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return Some(PathBuf::from(appdata).join("magpie"));
        }
        std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".config").join("magpie"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return Some(PathBuf::from(xdg).join("magpie"));
            }
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("magpie"))
    }
}

pub fn is_valid_agent_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn is_valid_model_spec(spec: &str) -> bool {
    !spec.is_empty()
        && spec.len() <= 160
        && !spec.starts_with('-')
        && spec
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b':'))
}

pub fn find_magpie_binary(app_data_root: Option<&Path>) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "magpie.exe"
    } else {
        "magpie"
    };
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(bin_name));
            candidates.push(parent.join("bin").join(bin_name));
        }
    }
    if let Some(root) = app_data_root {
        candidates.push(root.join("bin").join(bin_name));
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home_path = PathBuf::from(home);
        candidates.push(home_path.join(".local").join("bin").join(bin_name));
        candidates.push(home_path.join(".cargo").join("bin").join(bin_name));
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            candidates.push(dir.join(bin_name));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn list_agents(app_data_root: Option<&Path>) -> Result<Vec<AgentEntry>, MagpieError> {
    let Some(bin) = find_magpie_binary(app_data_root) else {
        return Err(MagpieError::Io("magpie binary not found".into()));
    };
    let output = Command::new(bin)
        .arg("ls")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| MagpieError::Io(format!("failed to run magpie ls: {e}")))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(MagpieError::Io(if err.is_empty() {
            "magpie ls exited with non-zero status".into()
        } else {
            err
        }));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut agents = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let model = parts.next().unwrap_or("").to_string();
        agents.push(AgentEntry {
            name: name.to_string(),
            model,
            raw: trimmed.to_string(),
        });
    }
    Ok(agents)
}

pub fn switch_agent(
    app_data_root: Option<&Path>,
    req: &SwitchAgentRequest,
) -> Result<String, MagpieError> {
    let agent = req.agent.trim();
    let model = req.model.trim();
    if !is_valid_agent_name(agent) {
        return Err(MagpieError::InvalidInput("invalid agent name".into()));
    }
    if !is_valid_model_spec(model) {
        return Err(MagpieError::InvalidInput("invalid model specifier".into()));
    }
    let Some(bin) = find_magpie_binary(app_data_root) else {
        return Err(MagpieError::Io("magpie binary not found".into()));
    };
    let output = Command::new(bin)
        .args([agent, model])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| MagpieError::Io(format!("failed to switch agent model: {e}")))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(MagpieError::Io(if err.is_empty() {
            "magpie switch failed".into()
        } else {
            err
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn is_magpie_running() -> bool {
    let Ok(addr) = MAGPIE_WEB_ADDR.parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
}

pub fn inspect_status(app_data_root: Option<&Path>) -> MagpieStatus {
    let binary = find_magpie_binary(app_data_root);
    let cfg_path = magpie_config_dir().map(|d| d.join("providers.json"));
    let provider_synced = cfg_path
        .as_deref()
        .map(|p| has_provider(p, DEFAULT_PROVIDER_ID))
        .unwrap_or(false);
    MagpieStatus {
        platform: current_platform(),
        magpie_supported: true,
        installed: binary.is_some(),
        running: is_magpie_running(),
        web_url: MAGPIE_WEB_URL,
        provider_synced,
        binary_path: binary.map(|p| p.display().to_string()),
        config_path: cfg_path.map(|p| p.display().to_string()),
    }
}

pub fn ensure_magpie_running(app_data_root: Option<&Path>) -> Result<bool, MagpieError> {
    if is_magpie_running() {
        return Ok(true);
    }
    let Some(bin) = find_magpie_binary(app_data_root) else {
        return Ok(false);
    };
    let mut cmd = Command::new(bin);
    cmd.args(["web", "--addr", MAGPIE_WEB_ADDR, "--no-open"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| MagpieError::Io(format!("failed to start magpie: {e}")))?;
    Ok(true)
}

pub fn sync_provider(
    req: &SyncRequest,
    app_data_root: Option<&Path>,
    start_if_installed: bool,
) -> Result<SyncResult, MagpieError> {
    let cfg_dir = magpie_config_dir()
        .ok_or_else(|| MagpieError::Io("cannot resolve magpie config directory".into()))?;
    let providers_path = cfg_dir.join("providers.json");
    let count = sync_provider_to_file(&providers_path, req)?;
    let running = if start_if_installed {
        ensure_magpie_running(app_data_root).unwrap_or(false)
    } else {
        is_magpie_running()
    };
    let pid = req
        .provider_id
        .as_deref()
        .unwrap_or(DEFAULT_PROVIDER_ID)
        .to_string();
    Ok(SyncResult {
        ok: true,
        provider_id: pid,
        models_count: count,
        running,
        web_url: MAGPIE_WEB_URL,
    })
}

pub fn sync_provider_to_file(path: &Path, req: &SyncRequest) -> Result<usize, MagpieError> {
    let api_key = req.api_key.trim();
    if api_key.len() < 8 || api_key.len() > 256 || api_key.chars().any(char::is_whitespace) {
        return Err(MagpieError::InvalidInput("invalid api_key format".into()));
    }
    let base_raw = req
        .base_url
        .as_deref()
        .unwrap_or(DEFAULT_BASE_URL)
        .trim()
        .trim_end_matches('/');
    if !is_trusted_provider_url(base_raw) {
        return Err(MagpieError::InvalidInput(
            "base_url must be a trusted https://*.lilyco42.top origin".into(),
        ));
    }
    let provider_id = req.provider_id.as_deref().unwrap_or(DEFAULT_PROVIDER_ID);
    if !is_valid_provider_id(provider_id) {
        return Err(MagpieError::InvalidInput("invalid provider_id".into()));
    }
    let models = normalize_models(req.models.as_deref());
    let entry = build_provider_entry(provider_id, base_raw, api_key, &models);
    write_provider_entry(path, provider_id, entry)?;
    Ok(models.len())
}

fn normalize_models(custom: Option<&[String]>) -> Vec<String> {
    let filtered: Vec<String> = custom
        .unwrap_or(&[])
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_whitespace))
        .collect();
    if filtered.is_empty() {
        DEFAULT_MODELS.iter().map(|s| (*s).to_string()).collect()
    } else {
        filtered
    }
}

fn build_provider_entry(id: &str, base_url: &str, api_key: &str, models: &[String]) -> Value {
    let v1_url = format!("{base_url}/v1");
    json!({
        "id": id,
        "preset": DEFAULT_PROVIDER_ID,
        "name": DEFAULT_PROVIDER_NAME,
        "key": api_key,
        "chat": v1_url,
        "responses": v1_url,
        "anthropic": base_url,
        "models": models,
        "website": base_url,
    })
}

fn write_provider_entry(path: &Path, id: &str, entry: Value) -> Result<(), MagpieError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| MagpieError::Io(format!("create_dir_all failed: {e}")))?;
    }
    let mut root = read_or_init_providers(path)?;
    upsert_provider_in_doc(&mut root, id, entry);
    if path.exists() {
        let bak = path.with_extension("json.lilyco.bak");
        let _ = fs::copy(path, bak);
    }
    let serialized = serde_json::to_string_pretty(&root)
        .map_err(|e| MagpieError::Io(format!("serialize failed: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{serialized}\n"))
        .map_err(|e| MagpieError::Io(format!("write tmp failed: {e}")))?;
    restrict_file_permissions(&tmp);
    fs::rename(&tmp, path).map_err(|e| MagpieError::Io(format!("rename failed: {e}")))?;
    Ok(())
}

fn read_or_init_providers(path: &Path) -> Result<Map<String, Value>, MagpieError> {
    if !path.exists() {
        let mut map = Map::new();
        map.insert("providers".into(), Value::Array(Vec::new()));
        return Ok(map);
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| MagpieError::Io(format!("read providers.json failed: {e}")))?;
    let val: Value = serde_json::from_str(&raw)
        .map_err(|e| MagpieError::Io(format!("parse providers.json failed: {e}")))?;
    match val {
        Value::Object(map) => Ok(map),
        _ => Err(MagpieError::Io(
            "providers.json root is not an object".into(),
        )),
    }
}

fn upsert_provider_in_doc(root: &mut Map<String, Value>, id: &str, entry: Value) {
    let list = root
        .entry("providers".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !list.is_array() {
        *list = Value::Array(Vec::new());
    }
    if let Some(arr) = list.as_array_mut() {
        if let Some(existing) = arr
            .iter_mut()
            .find(|item| item.get("id").and_then(Value::as_str) == Some(id))
        {
            *existing = entry;
        } else {
            arr.push(entry);
        }
    }
}

fn has_provider(path: &Path, id: &str) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    val.get("providers")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .any(|item| item.get("id").and_then(Value::as_str) == Some(id))
        })
        .unwrap_or(false)
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lilyco42-app-magpie-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        dir.join("providers.json")
    }

    #[test]
    fn validates_trusted_lilyco42_provider_urls_only() {
        assert!(is_trusted_provider_url("https://ag.lilyco42.top"));
        assert!(is_trusted_provider_url("https://lilyco42.top"));
        assert!(!is_trusted_provider_url("http://ag.lilyco42.top"));
        assert!(!is_trusted_provider_url("https://ag.lilyco42.top.evil.com"));
        assert!(!is_trusted_provider_url("https://user@ag.lilyco42.top"));
        assert!(!is_trusted_provider_url("http://127.0.0.1:8045"));
    }

    #[test]
    fn sync_creates_and_preserves_existing_providers() {
        let path = temp_file("preserve");
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &path,
            r#"{"providers":[{"id":"existing","name":"Keep Me","key":"sk-keep","chat":"https://example.com/v1"}]}"#,
        )
        .expect("seed");

        let req = SyncRequest {
            api_key: "sk-l42-testkey123456".into(),
            base_url: None,
            provider_id: None,
            models: None,
        };
        let count = sync_provider_to_file(&path, &req).expect("sync ok");
        assert_eq!(count, DEFAULT_MODELS.len());
        assert!(has_provider(&path, "existing"));
        assert!(has_provider(&path, DEFAULT_PROVIDER_ID));

        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
        let arr = doc["providers"].as_array().expect("providers array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[1]["chat"], "https://ag.lilyco42.top/v1");
        assert_eq!(arr[1]["responses"], "https://ag.lilyco42.top/v1");
        assert_eq!(arr[1]["anthropic"], "https://ag.lilyco42.top");

        // Re-sync updates in place without duplicating
        let req2 = SyncRequest {
            api_key: "sk-l42-updatedkey999".into(),
            base_url: Some("https://ag.lilyco42.top/".into()),
            provider_id: None,
            models: Some(vec![
                "gemini-4-neon-medium".into(),
                "gemini-3.1-flash-image".into(),
            ]),
        };
        let count2 = sync_provider_to_file(&path, &req2).expect("resync ok");
        assert_eq!(count2, 2);
        let doc2: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read2")).expect("json2");
        assert_eq!(doc2["providers"].as_array().expect("arr2").len(), 2);
        assert_eq!(doc2["providers"][1]["key"], "sk-l42-updatedkey999");

        let _ = fs::remove_dir_all(path.parent().expect("cleanup"));
    }

    #[test]
    fn rejects_invalid_key_or_untrusted_origin() {
        let path = temp_file("reject");
        let bad_key = SyncRequest {
            api_key: "short".into(),
            base_url: None,
            provider_id: None,
            models: None,
        };
        assert!(sync_provider_to_file(&path, &bad_key).is_err());

        let bad_url = SyncRequest {
            api_key: "sk-l42-validkey123456".into(),
            base_url: Some("https://evil.example.com".into()),
            provider_id: None,
            models: None,
        };
        assert!(sync_provider_to_file(&path, &bad_url).is_err());
    }

    #[test]
    fn validates_agent_and_model_identifiers() {
        assert!(is_valid_agent_name("claude"));
        assert!(is_valid_agent_name("opencode"));
        assert!(is_valid_agent_name("gemini-cli"));
        assert!(!is_valid_agent_name("-flag"));
        assert!(!is_valid_agent_name("claude;rm -rf /"));
        assert!(!is_valid_agent_name(""));

        assert!(is_valid_model_spec("lilyco42/gemini-4-neon-medium"));
        assert!(is_valid_model_spec("lilyco42/claude-sonnet-5-5-medium"));
        assert!(!is_valid_model_spec("-bad"));
        assert!(!is_valid_model_spec("lilyco42/model with spaces"));
        assert!(!is_valid_model_spec("lilyco42/model$(whoami)"));
    }
}
