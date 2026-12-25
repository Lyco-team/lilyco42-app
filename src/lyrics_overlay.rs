use serde::{Deserialize, Deserializer, Serialize};
use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder, WindowId},
};
use wry::{WebView, WebViewBuilder};

fn null_to_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Cross-platform playback & synced lyrics snapshot.
/// Accepts BOTH the new `media-bridge.ts` schema (`title`, `artist`, `position_ms`, `line`)
/// AND the existing live `music.lilyco42.top` `lxmnNative.lyric` schema
/// (`name`, `singer`, `currentTime`, `duration`, `lyric`, `tlyric`, `romalrc`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MediaStatePayload {
    #[serde(alias = "name", deserialize_with = "null_to_default")]
    pub title: String,
    #[serde(alias = "singer", deserialize_with = "null_to_default")]
    pub artist: String,
    #[serde(deserialize_with = "null_to_default")]
    pub album: String,
    #[serde(deserialize_with = "null_to_default")]
    pub cover: String,
    #[serde(deserialize_with = "null_to_default")]
    pub playing: bool,
    #[serde(deserialize_with = "null_to_default")]
    pub position_ms: u64,
    #[serde(deserialize_with = "null_to_default")]
    pub duration_ms: u64,
    /// Seconds (from legacy `lxmnNative.lyric.update`)
    #[serde(rename = "currentTime", skip_serializing)]
    pub current_time_sec: Option<f64>,
    /// Seconds (from legacy `lxmnNative.lyric.update`)
    #[serde(rename = "duration", skip_serializing)]
    pub duration_sec: Option<f64>,
    #[serde(deserialize_with = "null_to_default")]
    pub line: String,
    #[serde(deserialize_with = "null_to_default")]
    pub next_line: String,
    #[serde(deserialize_with = "null_to_default")]
    pub translation: String,
    /// Raw LRC text (from legacy `lxmnNative.lyric.open/update`)
    #[serde(skip_serializing, deserialize_with = "null_to_default")]
    pub lyric: String,
    /// Raw translated LRC text
    #[serde(skip_serializing, deserialize_with = "null_to_default")]
    pub tlyric: String,
    /// Raw romaji LRC text
    #[serde(skip_serializing, deserialize_with = "null_to_default")]
    pub romalrc: String,
}

#[derive(Debug, Clone, PartialEq)]
struct LrcEntry {
    time_ms: u64,
    text: String,
}

/// Parses standard LRC lines (`[mm:ss.xx]text` or `[mm:ss.xxx]text`, supporting multiple
/// timestamps per line) into a time-sorted list.
fn parse_lrc(raw: &str) -> Vec<LrcEntry> {
    let mut entries = Vec::new();
    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            let Some(close) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..close];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                times.push(ms);
                rest = &rest[close + 1..];
            } else {
                break;
            }
        }
        let text = rest.trim();
        if times.is_empty() || text.is_empty() {
            continue;
        }
        for time_ms in times {
            entries.push(LrcEntry {
                time_ms,
                text: text.to_string(),
            });
        }
    }
    entries.sort_by_key(|e| e.time_ms);
    entries
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match sec_part.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => match sec_part.split_once(':') {
            Some((s, f)) => (s, Some(f)),
            None => (sec_part, None),
        },
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    let frac_ms: u64 = match frac_str {
        None => 0,
        Some(f) => {
            let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.len() {
                0 => 0,
                1 => digits.parse::<u64>().ok()? * 100,
                2 => digits.parse::<u64>().ok()? * 10,
                _ => digits[..3].parse::<u64>().ok()?,
            }
        }
    };
    Some(mins * 60_000 + secs * 1_000 + frac_ms)
}

fn find_active_index(entries: &[LrcEntry], pos_ms: u64) -> Option<usize> {
    if entries.is_empty() {
        return None;
    }
    let idx = entries.partition_point(|e| e.time_ms <= pos_ms);
    if idx == 0 {
        None
    } else {
        Some(idx - 1)
    }
}

fn lookup_translation(entries: &[LrcEntry], target_ms: u64) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    entries
        .iter()
        .min_by_key(|e| e.time_ms.abs_diff(target_ms))
        .filter(|e| e.time_ms.abs_diff(target_ms) <= 600)
        .map(|e| e.text.clone())
}

impl MediaStatePayload {
    pub fn sanitized(mut self) -> Self {
        if self.position_ms == 0 {
            if let Some(sec) = self.current_time_sec {
                if sec.is_finite() && sec > 0.0 {
                    self.position_ms = (sec * 1000.0).round() as u64;
                }
            }
        }
        if self.duration_ms == 0 {
            if let Some(sec) = self.duration_sec {
                if sec.is_finite() && sec > 0.0 {
                    self.duration_ms = (sec * 1000.0).round() as u64;
                }
            }
        }
        if self.line.trim().is_empty() && !self.lyric.trim().is_empty() {
            let main_lines = parse_lrc(&self.lyric);
            if let Some(idx) = find_active_index(&main_lines, self.position_ms) {
                self.line = main_lines[idx].text.clone();
                if let Some(next) = main_lines.get(idx + 1) {
                    self.next_line = next.text.clone();
                }
                if self.translation.trim().is_empty() && !self.tlyric.trim().is_empty() {
                    let trans = parse_lrc(&self.tlyric);
                    if let Some(t) = lookup_translation(&trans, main_lines[idx].time_ms) {
                        self.translation = t;
                    }
                }
            } else if let Some(first) = main_lines.first() {
                self.next_line = first.text.clone();
            }
        }
        fn clamp(s: &mut String, max_chars: usize) {
            if s.chars().count() > max_chars {
                *s = s.chars().take(max_chars).collect();
            }
        }
        clamp(&mut self.title, 180);
        clamp(&mut self.artist, 160);
        clamp(&mut self.album, 160);
        clamp(&mut self.cover, 512);
        clamp(&mut self.line, 240);
        clamp(&mut self.next_line, 240);
        clamp(&mut self.translation, 240);
        self.lyric.clear();
        self.tlyric.clear();
        self.romalrc.clear();
        self
    }

    /// Merge incoming partial update (e.g., audio clock tick with only `currentTime`
    /// and `playing`) onto previous full payload so track metadata & raw LRC stay intact
    /// for the same song while clearing stale lyrics when switching to a new track.
    pub fn merged_with_prev(mut self, prev_raw: &MediaStatePayload) -> Self {
        let same_track =
            self.title.is_empty() || prev_raw.title.is_empty() || self.title == prev_raw.title;
        if self.title.is_empty() {
            self.title = prev_raw.title.clone();
        }
        if self.artist.is_empty() && same_track {
            self.artist = prev_raw.artist.clone();
        }
        if same_track {
            if self.lyric.is_empty() && self.line.is_empty() {
                self.lyric = prev_raw.lyric.clone();
            }
            if self.tlyric.is_empty() && self.translation.is_empty() {
                self.tlyric = prev_raw.tlyric.clone();
            }
        }
        if self.position_ms == 0 && self.current_time_sec.is_none() && same_track {
            self.position_ms = prev_raw.position_ms;
            self.current_time_sec = prev_raw.current_time_sec;
        }
        if self.duration_ms == 0 && self.duration_sec.is_none() && same_track {
            self.duration_ms = prev_raw.duration_ms;
            self.duration_sec = prev_raw.duration_sec;
        }
        self
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum OverlayCommand {
    Ready,
    Drag,
    TogglePin,
    Lock,
    Close,
    Control { action: String },
}

pub fn format_overlay_update_js(state: &MediaStatePayload) -> Option<String> {
    let payload = serde_json::to_string(&state.clone().sanitized()).ok()?;
    Some(format!(
        "window.__lycoSetHud && window.__lycoSetHud({payload});"
    ))
}

pub fn format_overlay_lock_js(locked: bool) -> String {
    format!(
        "window.__lycoSetLocked && window.__lycoSetLocked({});",
        if locked { "true" } else { "false" }
    )
}

pub fn format_overlay_pin_js(pinned: bool) -> String {
    format!(
        "window.__lycoSetPinned && window.__lycoSetPinned({});",
        if pinned { "true" } else { "false" }
    )
}

pub fn format_media_control_js(action: &str) -> Option<String> {
    let (method, fallback_selector) = match action {
        "play" => ("play", "button[aria-label='播放'],button[aria-label='Play']"),
        "pause" => (
            "pause",
            "button[aria-label='暂停'],button[aria-label='Pause']",
        ),
        "toggle" => (
            "toggle",
            "button[aria-label='暂停'],button[aria-label='播放'],button[aria-label='Pause'],button[aria-label='Play']",
        ),
        "next" => (
            "next",
            "button[aria-label='下一首'],button[aria-label='Next']",
        ),
        "prev" => (
            "prev",
            "button[aria-label='上一首'],button[aria-label='Previous']",
        ),
        _ => return None,
    };
    Some(format!(
        "(function(){{if(window.__LYCO_MEDIA_CONTROL__&&window.__LYCO_MEDIA_CONTROL__.{method}){{window.__LYCO_MEDIA_CONTROL__.{method}();return;}}var b=document.querySelector(\"{fallback_selector}\");if(b)b.click();}})();"
    ))
}

pub const OVERLAY_HTML: &str = r##"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>Lilyco 桌面歌词</title>
<style>
  * { box-sizing: border-box; }
  html, body {
    margin: 0; padding: 0; width: 100%; height: 100%;
    background: transparent; overflow: hidden;
    font-family: "Noto Sans SC", "PingFang SC", "Microsoft YaHei", system-ui, sans-serif;
    user-select: none; -webkit-user-select: none;
  }
  #hud {
    position: relative;
    width: 100%; height: 100%;
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    padding: 12px 22px;
    border-radius: 18px;
    background: rgba(15, 23, 42, 0.72);
    border: 1px solid rgba(255, 255, 255, 0.14);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.36);
    cursor: grab;
    transition: background 160ms ease, border-color 160ms ease;
  }
  #hud.locked {
    background: rgba(15, 23, 42, 0.38);
    border-color: transparent;
    box-shadow: none;
    cursor: default;
  }
  #line {
    max-width: 100%;
    font-size: 22px; font-weight: 700; line-height: 1.3;
    color: #f8fafc;
    text-align: center;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
    text-shadow: 0 2px 8px rgba(0, 0, 0, 0.85), 0 0 16px rgba(56, 189, 248, 0.35);
  }
  #sub {
    max-width: 100%;
    margin-top: 4px;
    font-size: 13px; font-weight: 500; line-height: 1.3;
    color: rgba(226, 232, 240, 0.84);
    text-align: center;
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.85);
  }
  #bar {
    position: absolute; top: 6px; right: 8px;
    display: flex; align-items: center; gap: 4px;
    opacity: 0; transition: opacity 140ms ease;
  }
  #hud:not(.locked):hover #bar { opacity: 1; }
  #hud.locked #bar { display: none; }
  #bar button {
    border: 0; border-radius: 8px;
    background: rgba(255, 255, 255, 0.14); color: #f8fafc;
    font-size: 12px; line-height: 1; padding: 5px 8px; cursor: pointer;
  }
  #bar button:hover { background: rgba(56, 189, 248, 0.45); }
  #bar button.active { background: rgba(56, 189, 248, 0.55); color: #ffffff; }
</style>
</head>
<body>
<div id="hud">
  <div id="bar">
    <button type="button" data-ctrl="prev" title="上一首">⏮</button>
    <button type="button" id="playBtn" data-ctrl="toggle" title="播放/暂停">⏯</button>
    <button type="button" data-ctrl="next" title="下一首">⏭</button>
    <button type="button" id="pinBtn" class="active" title="窗口置顶开/关">📌</button>
    <button type="button" id="lockBtn" title="锁定鼠标穿透（在音乐栏再点「词」解锁）">🔒</button>
    <button type="button" id="closeBtn" title="关闭桌面歌词">✕</button>
  </div>
  <div id="line">Lilyco 桌面歌词 · 等待播放</div>
  <div id="sub">点击拖动 · 悬停可切歌或锁定穿透</div>
</div>
<script>
(function(){
  var hud = document.getElementById("hud");
  var lineEl = document.getElementById("line");
  var subEl = document.getElementById("sub");
  var playBtn = document.getElementById("playBtn");
  var pinBtn = document.getElementById("pinBtn");
  function send(obj) {
    try { window.ipc && window.ipc.postMessage(JSON.stringify(obj)); } catch (e) {}
  }
  hud.addEventListener("mousedown", function(e) {
    if (e.target && e.target.closest && e.target.closest("#bar")) return;
    if (hud.classList.contains("locked")) return;
    send({ cmd: "drag" });
  });
  document.querySelectorAll("[data-ctrl]").forEach(function(btn) {
    btn.addEventListener("click", function(e) {
      e.stopPropagation();
      send({ cmd: "control", action: btn.getAttribute("data-ctrl") });
    });
  });
  pinBtn.addEventListener("click", function(e) {
    e.stopPropagation();
    send({ cmd: "toggle_pin" });
  });
  document.getElementById("lockBtn").addEventListener("click", function(e) {
    e.stopPropagation();
    send({ cmd: "lock" });
  });
  document.getElementById("closeBtn").addEventListener("click", function(e) {
    e.stopPropagation();
    send({ cmd: "close" });
  });
  window.__lycoSetHud = function(s) {
    if (!s) return;
    var primary = (s.line && s.line.trim()) || (s.title && s.title.trim()) || "Lilyco 桌面歌词 · 等待播放";
    var secondary = (s.translation && s.translation.trim())
      || (s.next_line && s.next_line.trim())
      || (s.artist && s.artist.trim())
      || "";
    if (s.title && !s.line && !s.next_line) {
      secondary = (s.artist ? s.artist + " · " : "") + "点击左下角封面进入播放页加载歌词";
    }
    lineEl.textContent = primary;
    subEl.textContent = secondary;
    playBtn.textContent = s.playing ? "⏸" : "▶";
  };
  window.__lycoSetLocked = function(locked) {
    hud.classList.toggle("locked", !!locked);
  };
  window.__lycoSetPinned = function(pinned) {
    pinBtn.classList.toggle("active", !!pinned);
  };
  send({ cmd: "ready" });
})();
</script>
</body>
</html>"##;

pub struct LyricsOverlay {
    window: Window,
    webview: WebView,
    locked: bool,
    pinned: bool,
}

impl LyricsOverlay {
    pub fn spawn<T: 'static>(
        target: &EventLoopWindowTarget<T>,
        proxy: EventLoopProxy<T>,
        map_cmd: impl Fn(OverlayCommand) -> T + 'static,
        initial: &MediaStatePayload,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let window = WindowBuilder::new()
            .with_title("Lilyco 桌面歌词")
            .with_inner_size(LogicalSize::new(660.0, 108.0))
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(true)
            .with_resizable(true)
            .build(target)?;
        window.set_always_on_top(true);

        let builder = WebViewBuilder::new()
            .with_transparent(true)
            .with_html(OVERLAY_HTML)
            .with_ipc_handler(move |req| {
                if let Ok(cmd) = serde_json::from_str::<OverlayCommand>(req.body()) {
                    let _ = proxy.send_event(map_cmd(cmd));
                }
            });

        #[cfg(target_os = "linux")]
        let webview = {
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewBuilderExtUnix;
            builder.build_gtk(window.default_vbox().ok_or("missing GTK container")?)?
        };
        #[cfg(not(target_os = "linux"))]
        let webview = builder.build(&window)?;

        let overlay = Self {
            window,
            webview,
            locked: false,
            pinned: true,
        };
        overlay.push_state(initial);
        Ok(overlay)
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn toggle_pin(&mut self) {
        self.pinned = !self.pinned;
        self.window.set_always_on_top(self.pinned);
        let _ = self
            .webview
            .evaluate_script(&format_overlay_pin_js(self.pinned));
    }

    pub fn sync_ui_flags(&self) {
        let _ = self
            .webview
            .evaluate_script(&format_overlay_pin_js(self.pinned));
        let _ = self
            .webview
            .evaluate_script(&format_overlay_lock_js(self.locked));
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
        let _ = self.window.set_ignore_cursor_events(locked);
        let _ = self
            .webview
            .evaluate_script(&format_overlay_lock_js(locked));
    }

    pub fn drag(&self) {
        if !self.locked {
            let _ = self.window.drag_window();
        }
    }

    pub fn push_state(&self, state: &MediaStatePayload) {
        if let Some(js) = format_overlay_update_js(state) {
            let _ = self.webview.evaluate_script(&js);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_lxmn_lrc_payload_and_syncs_active_line() {
        let raw = r#"{
            "name": "心似烟火",
            "singer": "陈壹千",
            "lyric": "[00:01.00]第一句\n[03:05.50]黑夜里像烟火\n[03:10.00]下一句歌词",
            "tlyric": "[03:05.50]Like fireworks in the night",
            "currentTime": 187.4,
            "duration": 271.0,
            "playing": true
        }"#;
        let parsed: MediaStatePayload = serde_json::from_str(raw).expect("parse legacy payload");
        let state = parsed.clone().sanitized();
        assert_eq!(state.title, "心似烟火");
        assert_eq!(state.artist, "陈壹千");
        assert_eq!(state.position_ms, 187_400);
        assert_eq!(state.duration_ms, 271_000);
        assert_eq!(state.line, "黑夜里像烟火");
        assert_eq!(state.next_line, "下一句歌词");
        assert_eq!(state.translation, "Like fireworks in the night");

        // Partial audio clock tick (with null fields) must advance lyrics cleanly
        let tick: MediaStatePayload = serde_json::from_str(
            r#"{"name":null,"lyric":null,"tlyric":null,"currentTime":191.2,"playing":true}"#,
        )
        .expect("null-tolerant tick");
        let merged = tick.merged_with_prev(&parsed);
        let updated = merged.sanitized();
        assert_eq!(updated.title, "心似烟火");
        assert_eq!(updated.line, "下一句歌词");
    }

    #[test]
    fn sanitizes_and_formats_media_state_hud() {
        let state = MediaStatePayload {
            title: "Night Drive".into(),
            artist: "Lilyco".into(),
            album: "OST".into(),
            cover: "https://music.lilyco42.top/a.jpg".into(),
            playing: true,
            position_ms: 4200,
            duration_ms: 180_000,
            line: "A".repeat(400),
            next_line: "Next line".into(),
            translation: "翻译行".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(state.line.chars().count(), 240);
        let js = format_overlay_update_js(&state).expect("hud js");
        assert!(js.starts_with("window.__lycoSetHud && window.__lycoSetHud("));
        assert!(js.contains("Night Drive"));
    }

    #[test]
    fn media_control_whitelist_blocks_injection() {
        assert!(format_media_control_js("toggle")
            .unwrap()
            .contains("__LYCO_MEDIA_CONTROL__.toggle"));
        assert!(format_media_control_js("next").is_some());
        assert!(format_media_control_js("prev").is_some());
        assert!(format_media_control_js("toggle();alert(1)").is_none());
        assert!(format_media_control_js("").is_none());
    }

    #[test]
    fn parses_overlay_commands() {
        assert_eq!(
            serde_json::from_str::<OverlayCommand>(r#"{"cmd":"drag"}"#).unwrap(),
            OverlayCommand::Drag
        );
        assert_eq!(
            serde_json::from_str::<OverlayCommand>(r#"{"cmd":"control","action":"next"}"#).unwrap(),
            OverlayCommand::Control {
                action: "next".into()
            }
        );
    }
}
