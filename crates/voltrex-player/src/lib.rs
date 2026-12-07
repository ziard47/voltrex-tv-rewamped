mod ffi;

use ffi::{
    GlProcResolver, MPV_END_FILE_REASON_EOF, MPV_END_FILE_REASON_ERROR, MPV_EVENT_END_FILE,
    MPV_EVENT_FILE_LOADED, MPV_EVENT_NONE, MPV_EVENT_PLAYBACK_RESTART, MPV_EVENT_START_FILE,
    MPV_EVENT_VIDEO_RECONFIG, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64,
    MPV_RENDER_PARAM_API_TYPE, MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, MPV_RENDER_PARAM_FLIP_Y,
    MPV_RENDER_PARAM_INVALID, MPV_RENDER_PARAM_OPENGL_FBO, MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    MPV_RENDER_UPDATE_FRAME, MpvLibrary, mpv_event_end_file, mpv_gl_get_proc_address, mpv_handle,
    mpv_opengl_fbo, mpv_opengl_init_params, mpv_render_context, mpv_render_param,
};
use std::ffi::{CStr, CString, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use voltrex_core::{AspectRatioMode, HwDecMode};

#[derive(Debug, Error)]
pub enum PlayerError {
    #[error("{0}")]
    LibraryUnavailable(String),

    #[error("mpv initialization failed: {0}")]
    InitFailed(String),

    #[error("mpv command failed: {0}")]
    CommandFailed(String),
}

/// High-level playback lifecycle state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackStatus {
    Idle,
    Loading,
    Buffering,
    Playing,
    Paused,
    Reconnecting { attempt: u32 },
    Error(String),
}

/// Audio or subtitle track metadata exposed by mpv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrack {
    pub id: i64,
    pub title: String,
    pub lang: Option<String>,
    pub selected: bool,
}

/// Live diagnostics and capabilities queried from the active mpv instance.
#[derive(Debug, Clone, Default)]
pub struct PlaybackDiagnostics {
    pub width: i64,
    pub height: i64,
    pub fps: f64,
    pub video_codec: String,
    pub hwdec_current: String,
    pub bitrate_kbps: i64,
    pub seekable: bool,
    pub paused_for_cache: bool,
    pub libmpv_path: String,
    pub audio_tracks: Vec<MediaTrack>,
    pub subtitle_tracks: Vec<MediaTrack>,
}

/// Events emitted by [`MpvPlayer::poll_events`] for the UI and recovery controller.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Started,
    FileLoaded,
    VideoReconfigured,
    EndedEof,
    Error(String),
}

struct CallbackBridge {
    needs_redraw: Arc<AtomicBool>,
    wake_ui: Option<Box<dyn Fn() + Send + Sync>>,
}

unsafe extern "C" fn on_mpv_render_update(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let bridge = unsafe { &*(ctx as *const CallbackBridge) };
    bridge.needs_redraw.store(true, Ordering::Release);
    if let Some(wake) = &bridge.wake_ui {
        wake();
    }
}

/// Safe wrapper around a single long-lived `libmpv` handle and OpenGL render context.
pub struct MpvPlayer {
    lib: Arc<MpvLibrary>,
    handle: *mut mpv_handle,
    render_ctx: *mut mpv_render_context,
    _resolver: Box<GlProcResolver>,
    _callback_bridge: Box<CallbackBridge>,
    needs_redraw: Arc<AtomicBool>,
    pub status: PlaybackStatus,
    pub diagnostics: PlaybackDiagnostics,
}

// SAFETY: MpvPlayer is owned by the main UI thread; internal mpv_render_context callback only
// touches an `Arc<AtomicBool>` and `Send + Sync` wake closure.
unsafe impl Send for MpvPlayer {}

impl MpvPlayer {
    /// Creates and initializes a single reusable `libmpv` instance.
    pub fn new(
        hwdec: HwDecMode,
        volume: f64,
        muted: bool,
        wake_ui: Option<Box<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, PlayerError> {
        let lib = MpvLibrary::load().map_err(PlayerError::LibraryUnavailable)?;
        let libmpv_path = lib.loaded_from.clone();

        // SAFETY: `mpv_create` allocates a new mpv handle.
        let handle = unsafe { (lib.mpv_create)() };
        if handle.is_null() {
            return Err(PlayerError::InitFailed("mpv_create returned null".into()));
        }

        let mut player = Self {
            lib,
            handle,
            render_ctx: std::ptr::null_mut(),
            _resolver: Box::new(GlProcResolver::new()),
            _callback_bridge: Box::new(CallbackBridge {
                needs_redraw: Arc::new(AtomicBool::new(false)),
                wake_ui,
            }),
            needs_redraw: Arc::new(AtomicBool::new(false)),
            status: PlaybackStatus::Idle,
            diagnostics: PlaybackDiagnostics {
                libmpv_path,
                ..Default::default()
            },
        };
        player.needs_redraw = Arc::clone(&player._callback_bridge.needs_redraw);

        // Configure libmpv for embedded libmpv render API playback.
        player.set_option("vo", "libmpv")?;
        player.set_option("terminal", "no")?;
        player.set_option("msg-level", "all=warn")?;
        player.set_option("keep-open", "no")?;
        player.set_option("ytdl", "yes")?;
        player.set_option("cache", "yes")?;
        player.set_option("demuxer-max-bytes", "32MiB")?;
        player.set_option("demuxer-readahead-secs", "10")?;
        player.set_option("network-timeout", "12")?;
        player.set_option("hwdec", hwdec.mpv_hwdec_value())?;

        let rc = unsafe { (player.lib.mpv_initialize)(player.handle) };
        if rc < 0 {
            return Err(PlayerError::InitFailed(player.lib.error_str(rc)));
        }

        player.set_volume(volume);
        player.set_mute(muted);

        Ok(player)
    }

    /// Initializes the OpenGL render context on the active GL thread.
    pub fn init_gl_render_context(&mut self) -> Result<(), PlayerError> {
        if !self.render_ctx.is_null() {
            return Ok(());
        }

        let api_type = CString::new("opengl").unwrap();
        let mut init_params = mpv_opengl_init_params {
            get_proc_address: Some(mpv_gl_get_proc_address),
            get_proc_address_ctx: (&*self._resolver) as *const GlProcResolver as *mut c_void,
        };

        let mut params = [
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: (&mut init_params) as *mut mpv_opengl_init_params as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];

        let mut render_ctx: *mut mpv_render_context = std::ptr::null_mut();
        let rc = unsafe {
            (self.lib.mpv_render_context_create)(
                &mut render_ctx,
                self.handle,
                params.as_mut_ptr(),
            )
        };
        if rc < 0 || render_ctx.is_null() {
            return Err(PlayerError::InitFailed(format!(
                "mpv_render_context_create failed: {}",
                self.lib.error_str(rc)
            )));
        }

        self.render_ctx = render_ctx;
        let bridge_ptr = (&*self._callback_bridge) as *const CallbackBridge as *mut c_void;
        unsafe {
            (self.lib.mpv_render_context_set_update_callback)(
                self.render_ctx,
                Some(on_mpv_render_update),
                bridge_ptr,
            );
        }

        tracing::info!("Initialized libmpv OpenGL render context");
        Ok(())
    }

    pub fn has_gl_context(&self) -> bool {
        !self.render_ctx.is_null()
    }

    /// Renders the current video frame directly into the specified OpenGL FBO without CPU readback.
    pub fn render_to_fbo(&self, fbo: i32, width: i32, height: i32, flip_y: bool) {
        if self.render_ctx.is_null() || width <= 0 || height <= 0 {
            return;
        }
        unsafe {
            let flags = (self.lib.mpv_render_context_update)(self.render_ctx);
            if (flags & MPV_RENDER_UPDATE_FRAME) != 0 {
                self.needs_redraw.store(false, Ordering::Release);
            }

            let mut fbo_param = mpv_opengl_fbo {
                fbo,
                w: width,
                h: height,
                internal_format: 0,
            };
            let mut flip_y_val: c_int = i32::from(flip_y);
            let mut block: c_int = 0;
            let mut params = [
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_OPENGL_FBO,
                    data: (&mut fbo_param) as *mut mpv_opengl_fbo as *mut c_void,
                },
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_FLIP_Y,
                    data: (&mut flip_y_val) as *mut c_int as *mut c_void,
                },
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                    data: (&mut block) as *mut c_int as *mut c_void,
                },
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];
            let _ = (self.lib.mpv_render_context_render)(self.render_ctx, params.as_mut_ptr());
        }
    }

    pub fn take_needs_redraw(&self) -> bool {
        self.needs_redraw.swap(false, Ordering::AcqRel)
    }

    pub fn load_url(&mut self, url: &str) -> Result<(), PlayerError> {
        self.status = PlaybackStatus::Loading;
        self.command(&["loadfile", url, "replace"])
    }

    pub fn stop(&mut self) {
        let _ = self.command(&["stop"]);
        self.status = PlaybackStatus::Idle;
        self.diagnostics.width = 0;
        self.diagnostics.height = 0;
        self.diagnostics.hwdec_current.clear();
        self.diagnostics.video_codec.clear();
    }

    pub fn set_paused(&mut self, paused: bool) {
        let val = if paused { "yes" } else { "no" };
        let _ = self.set_property("pause", val);
        if paused {
            self.status = PlaybackStatus::Paused;
        } else if matches!(self.status, PlaybackStatus::Paused) {
            self.status = PlaybackStatus::Playing;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.get_flag("pause").unwrap_or(false)
    }

    pub fn set_volume(&self, volume: f64) {
        let clamped = volume.clamp(0.0, 130.0);
        let _ = self.set_property("volume", &format!("{clamped:.0}"));
    }

    pub fn set_mute(&self, muted: bool) {
        let _ = self.set_property("mute", if muted { "yes" } else { "no" });
    }

    pub fn set_hwdec(&self, mode: HwDecMode) {
        let _ = self.set_property("hwdec", mode.mpv_hwdec_value());
    }

    pub fn set_aspect_ratio(&self, mode: AspectRatioMode) {
        let _ = self.set_property("video-aspect-override", mode.mpv_override());
        if matches!(mode, AspectRatioMode::Fill) {
            let _ = self.set_property("panscan", "1.0");
        } else {
            let _ = self.set_property("panscan", "0.0");
        }
    }

    pub fn set_audio_track(&self, track_id: i64) {
        let _ = self.set_property("aid", &track_id.to_string());
    }

    pub fn set_subtitle_track(&self, track_id: Option<i64>) {
        match track_id {
            Some(id) => {
                let _ = self.set_property("sid", &id.to_string());
            }
            None => {
                let _ = self.set_property("sid", "no");
            }
        }
    }

    /// Drains non-blocking events from mpv and refreshes diagnostics.
    pub fn poll_events(&mut self) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        loop {
            let ev = unsafe { (self.lib.mpv_wait_event)(self.handle, 0.0) };
            if ev.is_null() {
                break;
            }
            let event_id = unsafe { (*ev).event_id };
            if event_id == MPV_EVENT_NONE {
                break;
            }
            match event_id {
                MPV_EVENT_START_FILE => {
                    self.status = PlaybackStatus::Loading;
                    events.push(PlayerEvent::Started);
                }
                MPV_EVENT_FILE_LOADED | MPV_EVENT_PLAYBACK_RESTART => {
                    self.status = if self.is_paused() {
                        PlaybackStatus::Paused
                    } else {
                        PlaybackStatus::Playing
                    };
                    self.refresh_diagnostics();
                    events.push(PlayerEvent::FileLoaded);
                }
                MPV_EVENT_VIDEO_RECONFIG => {
                    self.refresh_diagnostics();
                    events.push(PlayerEvent::VideoReconfigured);
                }
                MPV_EVENT_END_FILE => {
                    let data = unsafe { (*ev).data as *const mpv_event_end_file };
                    if !data.is_null() {
                        let reason = unsafe { (*data).reason };
                        let err = unsafe { (*data).error };
                        if reason == MPV_END_FILE_REASON_ERROR {
                            let msg = self.lib.error_str(err);
                            self.status = PlaybackStatus::Error(msg.clone());
                            events.push(PlayerEvent::Error(msg));
                        } else if reason == MPV_END_FILE_REASON_EOF {
                            events.push(PlayerEvent::EndedEof);
                        }
                    }
                }
                _ => {}
            }
        }

        if matches!(self.status, PlaybackStatus::Playing | PlaybackStatus::Buffering) {
            let paused_cache = self.get_flag("paused-for-cache").unwrap_or(false);
            self.diagnostics.paused_for_cache = paused_cache;
            if paused_cache {
                self.status = PlaybackStatus::Buffering;
            } else if matches!(self.status, PlaybackStatus::Buffering) {
                self.status = PlaybackStatus::Playing;
            }
        }

        events
    }

    /// Queries actual active decoder, resolution, bitrate, seekability, and tracks from mpv.
    pub fn refresh_diagnostics(&mut self) {
        self.diagnostics.width = self.get_i64("video-params/w").unwrap_or(0);
        self.diagnostics.height = self.get_i64("video-params/h").unwrap_or(0);
        self.diagnostics.fps = self.get_f64("estimated-vf-fps").unwrap_or(0.0);
        self.diagnostics.video_codec = self.get_string("video-codec").unwrap_or_default();
        self.diagnostics.hwdec_current = self
            .get_string("hwdec-current")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "software".to_string());
        self.diagnostics.bitrate_kbps = self
            .get_f64("video-bitrate")
            .map(|b| (b / 1000.0) as i64)
            .unwrap_or(0);
        self.diagnostics.seekable = self.get_flag("seekable").unwrap_or(false);
        self.refresh_tracks();
    }

    fn refresh_tracks(&mut self) {
        let count = self.get_i64("track-list/count").unwrap_or(0);
        let mut audio = Vec::new();
        let mut subs = Vec::new();
        for i in 0..count.min(64) {
            let kind = self.get_string(&format!("track-list/{i}/type")).unwrap_or_default();
            let id = self.get_i64(&format!("track-list/{i}/id")).unwrap_or(0);
            let title = self
                .get_string(&format!("track-list/{i}/title"))
                .unwrap_or_else(|| format!("Track {id}"));
            let lang = self.get_string(&format!("track-list/{i}/lang"));
            let selected = self.get_flag(&format!("track-list/{i}/selected")).unwrap_or(false);
            let track = MediaTrack {
                id,
                title,
                lang,
                selected,
            };
            match kind.as_str() {
                "audio" => audio.push(track),
                "sub" => subs.push(track),
                _ => {}
            }
        }
        self.diagnostics.audio_tracks = audio;
        self.diagnostics.subtitle_tracks = subs;
    }

    fn set_option(&self, name: &str, value: &str) -> Result<(), PlayerError> {
        let cname = CString::new(name).map_err(|e| PlayerError::CommandFailed(e.to_string()))?;
        let cval = CString::new(value).map_err(|e| PlayerError::CommandFailed(e.to_string()))?;
        let rc = unsafe { (self.lib.mpv_set_option_string)(self.handle, cname.as_ptr(), cval.as_ptr()) };
        if rc < 0 {
            Err(PlayerError::InitFailed(format!(
                "option {name}={value}: {}",
                self.lib.error_str(rc)
            )))
        } else {
            Ok(())
        }
    }

    fn set_property(&self, name: &str, value: &str) -> Result<(), PlayerError> {
        let cname = CString::new(name).map_err(|e| PlayerError::CommandFailed(e.to_string()))?;
        let cval = CString::new(value).map_err(|e| PlayerError::CommandFailed(e.to_string()))?;
        let rc =
            unsafe { (self.lib.mpv_set_property_string)(self.handle, cname.as_ptr(), cval.as_ptr()) };
        if rc < 0 {
            Err(PlayerError::CommandFailed(self.lib.error_str(rc)))
        } else {
            Ok(())
        }
    }

    fn command(&self, args: &[&str]) -> Result<(), PlayerError> {
        let cstrings: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<Result<_, _>>()
            .map_err(|e| PlayerError::CommandFailed(e.to_string()))?;
        let mut ptrs: Vec<*const std::ffi::c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let rc = unsafe { (self.lib.mpv_command)(self.handle, ptrs.as_ptr()) };
        if rc < 0 {
            Err(PlayerError::CommandFailed(self.lib.error_str(rc)))
        } else {
            Ok(())
        }
    }

    fn get_string(&self, name: &str) -> Option<String> {
        let cname = CString::new(name).ok()?;
        let ptr = unsafe { (self.lib.mpv_get_property_string)(self.handle, cname.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (self.lib.mpv_free)(ptr as *mut c_void) };
        Some(s)
    }

    fn get_i64(&self, name: &str) -> Option<i64> {
        let cname = CString::new(name).ok()?;
        let mut out: i64 = 0;
        let rc = unsafe {
            (self.lib.mpv_get_property)(
                self.handle,
                cname.as_ptr(),
                MPV_FORMAT_INT64,
                (&mut out) as *mut i64 as *mut c_void,
            )
        };
        (rc >= 0).then_some(out)
    }

    fn get_f64(&self, name: &str) -> Option<f64> {
        let cname = CString::new(name).ok()?;
        let mut out: f64 = 0.0;
        let rc = unsafe {
            (self.lib.mpv_get_property)(
                self.handle,
                cname.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut out) as *mut f64 as *mut c_void,
            )
        };
        (rc >= 0).then_some(out)
    }

    fn get_flag(&self, name: &str) -> Option<bool> {
        let cname = CString::new(name).ok()?;
        let mut out: c_int = 0;
        let rc = unsafe {
            (self.lib.mpv_get_property)(
                self.handle,
                cname.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut out) as *mut c_int as *mut c_void,
            )
        };
        (rc >= 0).then_some(out != 0)
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        if !self.render_ctx.is_null() {
            unsafe {
                (self.lib.mpv_render_context_set_update_callback)(
                    self.render_ctx,
                    None,
                    std::ptr::null_mut(),
                );
                (self.lib.mpv_render_context_free)(self.render_ctx);
            }
            self.render_ctx = std::ptr::null_mut();
        }
        if !self.handle.is_null() {
            unsafe {
                (self.lib.mpv_terminate_destroy)(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}
