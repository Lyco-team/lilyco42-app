use serde::{Deserialize, Serialize};
use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder, WindowId},
};
use wry::{WebView, WebViewBuilder};

/// Cross-platform playback & synced lyrics snapshot (aligned with `lilyco-overlay::LyricHud`
/// and `lyco_music/apps/desktop/src/lib/media-bridge.ts`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MediaStatePayload {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub line: String,
    pub next_line: String,
    pub translation: String,
}

impl MediaStatePayload {
    pub fn sanitized(mut self) -> Self {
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
        self
    }

    pub fn display_primary(&self) -> &str {
        if !self.line.trim().is_empty() {
            self.line.trim()
        } else if !self.title.trim().is_empty() {
            self.title.trim()
        } else {
            "Lilyco 桌面歌词 · 等待播放"
        }
    }

    pub fn display_secondary(&self) -> String {
        if !self.translation.trim().is_empty() {
            return self.translation.trim().to_string();
        }
        if !self.next_line.trim().is_empty() {
            return self.next_line.trim().to_string();
        }
        if !self.artist.trim().is_empty() {
            return self.artist.trim().to_string();
        }
        String::new()
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum OverlayCommand {
    Drag,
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

pub fn format_media_control_js(action: &str) -> Option<String> {
    let method = match action {
        "play" | "pause" | "toggle" | "next" | "prev" => action,
        _ => return None,
    };
    Some(format!(
        "window.__LYCO_MEDIA_CONTROL__ && window.__LYCO_MEDIA_CONTROL__.{method} && window.__LYCO_MEDIA_CONTROL__.{method}();"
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
</style>
</head>
<body>
<div id="hud">
  <div id="bar">
    <button type="button" data-ctrl="prev" title="上一首">⏮</button>
    <button type="button" id="playBtn" data-ctrl="toggle" title="播放/暂停">⏯</button>
    <button type="button" data-ctrl="next" title="下一首">⏭</button>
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
    lineEl.textContent = primary;
    subEl.textContent = secondary;
    playBtn.textContent = s.playing ? "⏸" : "▶";
  };
  window.__lycoSetLocked = function(locked) {
    hud.classList.toggle("locked", !!locked);
  };
})();
</script>
</body>
</html>"##;

pub struct LyricsOverlay {
    window: Window,
    webview: WebView,
    locked: bool,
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
        }
        .sanitized();
        assert_eq!(state.line.chars().count(), 240);
        assert_eq!(state.display_secondary(), "翻译行");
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
