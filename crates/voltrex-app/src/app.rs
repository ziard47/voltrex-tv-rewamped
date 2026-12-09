use crate::design::Design;
use crate::icon::paint_logo_badge;
use crate::icons::{AppIcon, IconsManager};
use crate::theme::VoltrexTheme;
use eframe::egui::{self, Align2, Color32, CornerRadius, Key, Rect, RichText, Sense, Stroke, Vec2, pos2};
use glow::HasContext;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use voltrex_core::{
    AppSettings, AspectRatioMode, Channel, ChannelProvider, Country, CountrySortMode, HwDecBackend,
    HwDecMode, PlaybackHistory, Storage, StreamAvailability, StreamRecoveryController,
    TvGardenProvider, RecoveryAction, now_unix_secs,
};
use voltrex_input::{GamepadManager, GamepadMapping, InputAction};
use voltrex_player::{MpvPlayer, PlaybackStatus, PlayerEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    All,
    Favourites,
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusZone {
    CountryGrid,
    ChannelList,
    PlayerOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectionState {
    Connecting,
    Online,
    CachedOffline,
    Error,
}

const TV_GARDEN_GENRES: &[(&str, &str)] = &[
    ("top-news", "Top News"),
    ("news", "News"),
    ("music", "Music"),
    ("sports", "Sports"),
    ("auto", "Auto"),
    ("animation", "Animation"),
    ("business", "Business"),
    ("classic", "Classic"),
    ("comedy", "Comedy"),
    ("cooking", "Cooking"),
    ("culture", "Culture"),
    ("documentary", "Documentary"),
    ("education", "Education"),
    ("entertainment", "Entertainment"),
    ("family", "Family"),
    ("general", "General"),
    ("kids", "Kids"),
    ("legislative", "Legislative"),
    ("lifestyle", "Lifestyle"),
    ("movies", "Movies"),
    ("outdoor", "Outdoor"),
    ("public", "Public"),
    ("relax", "Relax"),
    ("religious", "Religious"),
    ("science", "Science"),
    ("series", "Series"),
    ("shop", "Shop"),
    ("show", "Show"),
    ("travel", "Travel"),
    ("weather", "Weather"),
];

enum BgMessage {
    CountriesLoaded(Result<Vec<Country>, String>),
    CountryChannelsLoaded {
        country_code: String,
        result: Result<Vec<Channel>, String>,
    },
    AllChannelsLoaded(Result<Vec<Channel>, String>),
    GenreChannelsLoaded {
        slug: String,
        result: Result<Vec<Channel>, String>,
    },
}

struct VideoFboState {
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    tex_id: egui::TextureId,
    width: i32,
    height: i32,
}

pub struct VoltrexApp {
    rt: tokio::runtime::Runtime,
    provider: Arc<TvGardenProvider>,
    storage: Storage,
    bg_tx: mpsc::UnboundedSender<BgMessage>,
    bg_rx: mpsc::UnboundedReceiver<BgMessage>,

    settings: AppSettings,
    connection_state: ConnectionState,
    status_message: String,

    countries: Vec<Country>,
    selected_country: Option<String>,
    country_search: String,

    channels_by_country: HashMap<String, Vec<Channel>>,
    favourite_ids: HashSet<String>,
    favourite_country_codes: HashSet<String>,
    show_only_fav_countries: bool,
    recent_history: Vec<PlaybackHistory>,
    availability_map: HashMap<String, StreamAvailability>,

    sidebar_tab: SidebarTab,
    channel_search: String,
    selected_channel_lang: Option<String>,
    sidebar_collapsed: bool,

    show_all_channels_page: bool,
    all_channels_cache: Vec<Channel>,
    all_channels_loading: bool,
    all_channels_error: Option<String>,
    all_channels_search: String,
    all_channels_lang: Option<String>,
    all_channels_genre: Option<String>,
    all_channels_genre_cache: HashMap<String, Vec<Channel>>,
    all_channels_genre_loading: bool,
    all_channels_genre_error: Option<String>,

    playback_mode: bool,
    media_fullscreen: bool,
    media_fullscreen_entered_os_fs: bool,
    active_channel: Option<Channel>,
    aspect_mode: AspectRatioMode,
    recovery: Option<StreamRecoveryController>,
    last_error_banner: Option<String>,

    player: Arc<Mutex<Option<MpvPlayer>>>,
    player_init_error: Option<String>,
    gl_ctx: Option<Arc<glow::Context>>,
    video_fbo: Arc<Mutex<Option<VideoFboState>>>,
    icons: IconsManager,

    gamepad: GamepadManager,
    focus_zone: FocusZone,
    focused_country_idx: usize,
    focused_channel_idx: usize,

    overlay_last_activity: Instant,
    overlay_pinned: bool,
    show_settings: bool,
    show_diagnostics: bool,
    splash_started_at: Instant,
    splash_done: bool,
    focus_channel_search_next: bool,
    focus_country_search_next: bool,
}

impl VoltrexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .expect("tokio runtime");

        let storage = Storage::open_default().expect("open local sqlite storage");
        let settings = storage.load_settings().unwrap_or_default();
        let countries = storage.load_countries().unwrap_or_default();
        let favourite_ids = storage.load_favourite_ids().unwrap_or_default();
        let favourite_country_codes = storage.load_favourite_country_codes().unwrap_or_default();
        let recent_history = storage.load_recent_history(50).unwrap_or_default();
        let availability_map = storage.load_availability_map().unwrap_or_default();

        let selected_country = settings
            .default_country
            .clone()
            .or_else(|| settings.last_country.clone())
            .or_else(|| countries.first().map(|c| c.code.clone()));

        let mut channels_by_country = HashMap::new();
        if let Some(ref code) = selected_country {
            if let Ok(chs) = storage.load_channels_for_country(code) {
                if !chs.is_empty() {
                    channels_by_country.insert(code.clone(), chs);
                }
            }
        }

        let provider = Arc::new(TvGardenProvider::new().expect("http client"));
        let (bg_tx, bg_rx) = mpsc::unbounded_channel();

        let egui_ctx = cc.egui_ctx.clone();
        let wake_ui: Box<dyn Fn() + Send + Sync> = Box::new(move || {
            egui_ctx.request_repaint();
        });

        let (player_opt, player_init_error) = match MpvPlayer::new(
            settings.hwdec_mode,
            settings.volume,
            settings.muted,
            Some(wake_ui),
        ) {
            Ok(p) => (Some(p), None),
            Err(e) => {
                tracing::warn!("libmpv unavailable: {e}");
                (None, Some(e.to_string()))
            }
        };

        let mut gp_mapping = GamepadMapping::default();
        gp_mapping.deadzone = settings.gamepad_deadzone;
        let gamepad = GamepadManager::new(gp_mapping);

        let icons = IconsManager::init(&cc.egui_ctx);
        VoltrexTheme::apply(&cc.egui_ctx, settings.ui_scale);

        let connection_state = if countries.is_empty() {
            ConnectionState::Connecting
        } else {
            ConnectionState::Online
        };

        let mut app = Self {
            rt,
            provider,
            storage,
            bg_tx,
            bg_rx,
            settings,
            connection_state,
            status_message: "Ready".to_string(),
            countries,
            selected_country,
            country_search: String::new(),
            channels_by_country,
            favourite_ids,
            favourite_country_codes,
            show_only_fav_countries: false,
            recent_history,
            availability_map,
            sidebar_tab: SidebarTab::All,
            channel_search: String::new(),
            selected_channel_lang: None,
            sidebar_collapsed: false,
            show_all_channels_page: false,
            all_channels_cache: Vec::new(),
            all_channels_loading: false,
            all_channels_error: None,
            all_channels_search: String::new(),
            all_channels_lang: None,
            all_channels_genre: None,
            all_channels_genre_cache: HashMap::new(),
            all_channels_genre_loading: false,
            all_channels_genre_error: None,
            playback_mode: false,
            media_fullscreen: false,
            media_fullscreen_entered_os_fs: false,
            active_channel: None,
            aspect_mode: AspectRatioMode::Auto,
            recovery: None,
            last_error_banner: None,
            player: Arc::new(Mutex::new(player_opt)),
            player_init_error,
            gl_ctx: cc.gl.clone(),
            video_fbo: Arc::new(Mutex::new(None)),
            icons,
            gamepad,
            focus_zone: FocusZone::CountryGrid,
            focused_country_idx: 0,
            focused_channel_idx: 0,
            overlay_last_activity: Instant::now(),
            overlay_pinned: false,
            show_settings: false,
            show_diagnostics: false,
            splash_started_at: Instant::now(),
            splash_done: false,
            focus_channel_search_next: false,
            focus_country_search_next: false,
        };

        app.trigger_refresh_countries();
        if let Some(code) = app.selected_country.clone() {
            app.trigger_fetch_country_channels(&code);
        }
        app
    }

    fn trigger_refresh_countries(&mut self) {
        self.connection_state = ConnectionState::Connecting;
        self.status_message = "Syncing countries from TV Garden...".to_string();
        let provider = Arc::clone(&self.provider);
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let res = provider
                .fetch_countries()
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::CountriesLoaded(res));
        });
    }

    fn trigger_fetch_country_channels(&mut self, country_code: &str) {
        let code = country_code.to_ascii_uppercase();
        self.status_message = format!("Loading channels for {code}...");
        let provider = Arc::clone(&self.provider);
        let tx = self.bg_tx.clone();
        let code_clone = code.clone();
        self.rt.spawn(async move {
            let res = provider
                .fetch_channels_for_country(&code_clone)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::CountryChannelsLoaded {
                country_code: code_clone,
                result: res,
            });
        });
    }

    fn trigger_fetch_all_channels(&mut self) {
        if !self.all_channels_cache.is_empty() || self.all_channels_loading {
            return;
        }
        self.all_channels_loading = true;
        self.all_channels_error = None;
        let provider = Arc::clone(&self.provider);
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let res = provider
                .fetch_all_channels()
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::AllChannelsLoaded(res));
        });
    }

    fn trigger_fetch_genre_channels(&mut self, slug: &str) {
        if self.all_channels_genre_cache.contains_key(slug) || self.all_channels_genre_loading {
            return;
        }
        self.all_channels_genre_loading = true;
        self.all_channels_genre_error = None;
        let provider = Arc::clone(&self.provider);
        let tx = self.bg_tx.clone();
        let slug_owned = slug.to_string();
        self.rt.spawn(async move {
            let res = provider
                .fetch_channels_by_category(&slug_owned)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::GenreChannelsLoaded {
                slug: slug_owned,
                result: res,
            });
        });
    }

    fn process_bg_messages(&mut self) {
        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                BgMessage::CountriesLoaded(Ok(countries)) => {
                    let _ = self.storage.upsert_countries(&countries);
                    let _ = self.storage.set_last_sync_timestamp(now_unix_secs());
                    self.countries = self.storage.load_countries().unwrap_or(countries);
                    self.connection_state = ConnectionState::Online;
                    self.status_message =
                        format!("Synced {} countries from TV Garden", self.countries.len());
                }
                BgMessage::CountriesLoaded(Err(err)) => {
                    tracing::warn!("Failed to fetch countries: {err}");
                    if self.countries.is_empty() {
                        self.connection_state = ConnectionState::Error;
                        self.status_message = format!("Offline: {err}");
                    } else {
                        self.connection_state = ConnectionState::CachedOffline;
                        self.status_message = "Using cached channel directory (offline)".to_string();
                    }
                }
                BgMessage::CountryChannelsLoaded {
                    country_code,
                    result: Ok(channels),
                } => {
                    let count = channels.len();
                    let _ = self
                        .storage
                        .upsert_channels_for_country(&country_code, &channels);
                    self.channels_by_country
                        .insert(country_code.clone(), channels);
                    self.status_message = format!("Loaded {count} channels for {country_code}");
                }
                BgMessage::CountryChannelsLoaded {
                    country_code,
                    result: Err(err),
                } => {
                    tracing::warn!("Failed to load {country_code} channels: {err}");
                    if !self.channels_by_country.contains_key(&country_code) {
                        if let Ok(cached) = self.storage.load_channels_for_country(&country_code) {
                            if !cached.is_empty() {
                                self.channels_by_country.insert(country_code.clone(), cached);
                            }
                        }
                    }
                    self.status_message = format!("Using cached channels for {country_code}");
                }
                BgMessage::AllChannelsLoaded(Ok(channels)) => {
                    self.all_channels_loading = false;
                    self.all_channels_error = None;
                    self.all_channels_cache = channels;
                }
                BgMessage::AllChannelsLoaded(Err(err)) => {
                    self.all_channels_loading = false;
                    self.all_channels_error = Some(err);
                }
                BgMessage::GenreChannelsLoaded { slug, result } => {
                    self.all_channels_genre_loading = false;
                    match result {
                        Ok(channels) => {
                            self.all_channels_genre_error = None;
                            self.all_channels_genre_cache.insert(slug, channels);
                        }
                        Err(err) => {
                            self.all_channels_genre_error = Some(err);
                        }
                    }
                }
            }
        }
    }

    fn select_country(&mut self, code: &str) {
        let upper = code.to_ascii_uppercase();
        self.selected_country = Some(upper.clone());
        self.selected_channel_lang = None;
        self.settings.last_country = Some(upper.clone());
        let _ = self.storage.mark_country_selected(&upper);
        let _ = self.storage.save_settings(&self.settings);

        if let Ok(cached) = self.storage.load_channels_for_country(&upper) {
            if !cached.is_empty() {
                self.channels_by_country.insert(upper.clone(), cached);
            }
        }
        self.trigger_fetch_country_channels(&upper);
        self.focused_channel_idx = 0;
    }

    fn toggle_country_favourite(&mut self, code: &str) {
        let upper = code.trim().to_ascii_uppercase();
        match self.storage.toggle_country_favourite(&upper) {
            Ok(is_fav) => {
                if is_fav {
                    self.favourite_country_codes.insert(upper);
                } else {
                    self.favourite_country_codes.remove(&upper);
                }
            }
            Err(e) => tracing::warn!("Failed to toggle country favourite: {e}"),
        }
    }

    fn filtered_countries(&self) -> Vec<Country> {
        let q = self.country_search.trim().to_ascii_lowercase();
        let mut list: Vec<Country> = self
            .countries
            .iter()
            .filter(|c| {
                (!self.show_only_fav_countries || self.favourite_country_codes.contains(&c.code))
                    && (q.is_empty()
                        || c.name.to_ascii_lowercase().contains(&q)
                        || c.code.to_ascii_lowercase().contains(&q))
            })
            .cloned()
            .collect();

        match self.settings.country_sort {
            CountrySortMode::Alphabetical => {
                list.sort_by(|a, b| {
                    let fa = self.favourite_country_codes.contains(&a.code);
                    let fb = self.favourite_country_codes.contains(&b.code);
                    fb.cmp(&fa)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
            }
            CountrySortMode::RecentlySelected => {
                list.sort_by(|a, b| {
                    let fa = self.favourite_country_codes.contains(&a.code);
                    let fb = self.favourite_country_codes.contains(&b.code);
                    fb.cmp(&fa)
                        .then_with(|| {
                            b.last_selected_at
                                .unwrap_or(0)
                                .cmp(&a.last_selected_at.unwrap_or(0))
                        })
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
            }
            CountrySortMode::ChannelCountDesc => {
                list.sort_by(|a, b| {
                    let fa = self.favourite_country_codes.contains(&a.code);
                    let fb = self.favourite_country_codes.contains(&b.code);
                    fb.cmp(&fa)
                        .then_with(|| b.channel_count.cmp(&a.channel_count))
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
            }
        }
        list
    }

    fn sidebar_base_channels(&self) -> Vec<Channel> {
        match self.sidebar_tab {
            SidebarTab::All => self
                .selected_country
                .as_ref()
                .and_then(|c| self.channels_by_country.get(c))
                .cloned()
                .unwrap_or_default(),
            SidebarTab::Favourites => {
                let ids: Vec<String> = self.favourite_ids.iter().cloned().collect();
                let mut found = self.storage.load_channels_by_ids(&ids).unwrap_or_default();
                found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                found
            }
            SidebarTab::Recent => {
                let ids: Vec<String> = self
                    .recent_history
                    .iter()
                    .map(|h| h.channel_id.clone())
                    .collect();
                self.storage.load_channels_by_ids(&ids).unwrap_or_default()
            }
        }
    }

    fn sidebar_available_languages(&self) -> Vec<String> {
        let mut langs: Vec<String> = self
            .sidebar_base_channels()
            .into_iter()
            .flat_map(|ch| ch.languages)
            .collect();
        langs.sort();
        langs.dedup();
        langs
    }

    fn visible_channels(&self) -> Vec<Channel> {
        let q = self.channel_search.trim().to_ascii_lowercase();
        let base = self.sidebar_base_channels();

        base.into_iter()
            .filter(|ch| {
                let match_lang = self
                    .selected_channel_lang
                    .as_ref()
                    .is_none_or(|lang| ch.languages.contains(lang));
                let match_query = q.is_empty()
                    || ch.name.to_ascii_lowercase().contains(&q)
                    || ch
                        .categories
                        .iter()
                        .any(|cat| cat.to_ascii_lowercase().contains(&q));
                match_lang && match_query
            })
            .collect()
    }

    fn start_channel(&mut self, channel: Channel) {
        self.playback_mode = true;
        self.active_channel = Some(channel.clone());
        self.last_error_banner = None;
        self.overlay_last_activity = Instant::now();
        self.focus_zone = FocusZone::PlayerOverlay;

        let _ = self.storage.record_playback_history(&channel);
        self.recent_history = self.storage.load_recent_history(50).unwrap_or_default();

        let sources = self
            .provider
            .resolve_stream_sources(&channel, self.settings.prefer_direct_streams);

        if sources.is_empty() {
            self.last_error_banner = Some("No stream URLs available for this channel.".to_string());
            return;
        }

        let first = sources[0].clone();
        self.recovery = Some(StreamRecoveryController::new(sources));

        if let Ok(mut guard) = self.player.lock() {
            if let Some(player) = guard.as_mut() {
                if let Err(e) = player.load_url(&first.url) {
                    self.last_error_banner = Some(format!("Failed to start playback: {e}"));
                } else {
                    self.status_message = format!("Playing {} ({})", channel.name, first.label);
                }
            } else {
                self.last_error_banner = self.player_init_error.clone().or_else(|| {
                    Some("libmpv is not available on this system.".to_string())
                });
            }
        }
    }

    fn stop_playback_and_return(&mut self, ctx: &egui::Context) {
        if self.media_fullscreen {
            self.set_media_fullscreen(ctx, false);
        }
        if let Ok(mut guard) = self.player.lock() {
            if let Some(player) = guard.as_mut() {
                player.stop();
            }
        }
        self.playback_mode = false;
        self.active_channel = None;
        self.recovery = None;
        self.last_error_banner = None;
        self.sidebar_collapsed = false;
        self.focus_zone = FocusZone::CountryGrid;
        self.status_message = "Ready".to_string();
    }

    fn set_media_fullscreen(&mut self, ctx: &egui::Context, enable: bool) {
        self.media_fullscreen = enable;
        let is_os_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if enable {
            if !is_os_fs {
                self.media_fullscreen_entered_os_fs = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
        } else if self.media_fullscreen_entered_os_fs {
            self.media_fullscreen_entered_os_fs = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
    }

    fn switch_channel_relative(&mut self, delta: isize) {
        let list = self.visible_channels();
        if list.is_empty() {
            return;
        }
        let current_idx = self
            .active_channel
            .as_ref()
            .and_then(|c| list.iter().position(|item| item.id == c.id))
            .unwrap_or(0);
        let len = list.len() as isize;
        let next_idx = (current_idx as isize + delta).rem_euclid(len) as usize;
        self.focused_channel_idx = next_idx;
        let ch = list[next_idx].clone();
        self.start_channel(ch);
    }

    fn toggle_favourite(&mut self, channel_id: &str) {
        match self.storage.toggle_favourite(channel_id) {
            Ok(is_fav) => {
                if is_fav {
                    self.favourite_ids.insert(channel_id.to_string());
                } else {
                    self.favourite_ids.remove(channel_id);
                }
            }
            Err(e) => tracing::warn!("Failed to toggle favourite: {e}"),
        }
    }

    fn poll_player_and_recovery(&mut self, ctx: &egui::Context) {
        let mut emitted = Vec::new();
        let mut needs_repaint = false;

        if let Ok(mut guard) = self.player.lock() {
            if let Some(player) = guard.as_mut() {
                emitted = player.poll_events();
                let active_status = player.status.clone();
                needs_repaint = player.take_needs_redraw()
                    || matches!(
                        active_status,
                        PlaybackStatus::Loading
                            | PlaybackStatus::Buffering
                            | PlaybackStatus::Playing
                    );
            }
        }

        if needs_repaint {
            ctx.request_repaint();
        }

        for ev in emitted {
            match ev {
                PlayerEvent::FileLoaded => {
                    self.last_error_banner = None;
                    if let Some(rec) = self.recovery.as_mut() {
                        rec.mark_healthy();
                    }
                    if let Some(ch) = &self.active_channel {
                        let avail = StreamAvailability::Online {
                            checked_at: now_unix_secs(),
                            latency_ms: None,
                        };
                        self.availability_map.insert(ch.id.clone(), avail.clone());
                        let _ = self.storage.set_availability(&ch.id, &avail);
                    }
                }
                PlayerEvent::Error(err_msg) => {
                    self.handle_stream_failure(&err_msg);
                }
                PlayerEvent::EndedEof => {
                    if self.playback_mode {
                        self.handle_stream_failure("Stream EOF");
                    }
                }
                _ => {}
            }
        }

        // Check if a scheduled backoff retry is due
        let retry_url = self.recovery.as_ref().and_then(|rec| {
            rec.next_retry_deadline()
                .filter(|deadline| Instant::now() >= *deadline)
                .and_then(|_| rec.current_source().map(|s| s.url.clone()))
        });
        if let Some(url) = retry_url {
            if let Ok(mut guard) = self.player.lock() {
                if let Some(player) = guard.as_mut() {
                    let _ = player.load_url(&url);
                }
            }
            if let Some(rec) = self.recovery.as_mut() {
                // clear deadline by marking next attempt when needed
                let _ = rec.current_index();
            }
        }
    }

    fn handle_stream_failure(&mut self, err_msg: &str) {
        let Some(rec) = self.recovery.as_mut() else {
            self.last_error_banner = Some(err_msg.to_string());
            return;
        };

        match rec.on_failure(err_msg) {
            RecoveryAction::RetrySameSource {
                attempt, delay, ..
            } => {
                self.status_message = format!(
                    "Stream interrupted, retrying (attempt {attempt}) in {}s...",
                    delay.as_secs()
                );
                if let Ok(mut guard) = self.player.lock() {
                    if let Some(player) = guard.as_mut() {
                        player.status = PlaybackStatus::Reconnecting { attempt };
                    }
                }
            }
            RecoveryAction::SwitchSource {
                source,
                source_index,
            } => {
                self.status_message =
                    format!("Switching to backup source #{} ({})", source_index + 1, source.label);
                if let Ok(mut guard) = self.player.lock() {
                    if let Some(player) = guard.as_mut() {
                        let _ = player.load_url(&source.url);
                    }
                }
            }
            RecoveryAction::Exhausted { message, .. } => {
                self.last_error_banner = Some(message.clone());
                self.status_message = "Stream unavailable".to_string();
                if let Some(ch) = &self.active_channel {
                    let avail = if ch.is_geo_blocked {
                        StreamAvailability::GeoBlocked
                    } else {
                        StreamAvailability::Offline {
                            checked_at: now_unix_secs(),
                            reason: message,
                        }
                    };
                    self.availability_map.insert(ch.id.clone(), avail.clone());
                    let _ = self.storage.set_availability(&ch.id, &avail);
                }
            }
        }
    }

    fn handle_inputs(&mut self, ctx: &egui::Context) {
        let mut actions = self.gamepad.poll();
        if !actions.is_empty() {
            self.overlay_last_activity = Instant::now();
        }

        let typing = ctx.egui_wants_keyboard_input();

        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            let shift = i.modifiers.shift;

            if i.key_pressed(Key::Escape) {
                actions.push(InputAction::Back);
            }
            if i.key_pressed(Key::F11) {
                actions.push(InputAction::ToggleFullscreen);
            }
            if ctrl && i.key_pressed(Key::Q) {
                actions.push(InputAction::Exit);
            }
            if ctrl && shift && i.key_pressed(Key::F) {
                actions.push(InputAction::SearchCountries);
            } else if ctrl && i.key_pressed(Key::F) {
                actions.push(InputAction::SearchChannels);
            }
            if ctrl && i.key_pressed(Key::R) {
                actions.push(InputAction::Refresh);
            }
            if ctrl && i.key_pressed(Key::D) {
                actions.push(InputAction::ToggleFavourite);
            }
            if ctrl && i.key_pressed(Key::M) {
                actions.push(InputAction::ToggleMute);
            }

            if !typing {
                if i.key_pressed(Key::ArrowUp) {
                    actions.push(InputAction::NavigateUp);
                }
                if i.key_pressed(Key::ArrowDown) {
                    actions.push(InputAction::NavigateDown);
                }
                if i.key_pressed(Key::ArrowLeft) {
                    actions.push(InputAction::NavigateLeft);
                }
                if i.key_pressed(Key::ArrowRight) {
                    actions.push(InputAction::NavigateRight);
                }
                if i.key_pressed(Key::Enter) {
                    actions.push(InputAction::Select);
                }
                if i.key_pressed(Key::Space) {
                    actions.push(InputAction::TogglePlayPause);
                }
                if i.key_pressed(Key::PageUp) {
                    actions.push(InputAction::PrevChannel);
                }
                if i.key_pressed(Key::PageDown) {
                    actions.push(InputAction::NextChannel);
                }
                if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                    actions.push(InputAction::VolumeUp);
                }
                if i.key_pressed(Key::Minus) {
                    actions.push(InputAction::VolumeDown);
                }
            }
        });

        for action in actions {
            self.dispatch_action(action, ctx);
        }
    }

    fn dispatch_action(&mut self, action: InputAction, ctx: &egui::Context) {
        self.overlay_last_activity = Instant::now();

        match action {
            InputAction::Exit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            InputAction::ToggleFullscreen => {
                let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fs));
            }
            InputAction::Refresh => {
                self.trigger_refresh_countries();
                if let Some(code) = self.selected_country.clone() {
                    self.trigger_fetch_country_channels(&code);
                }
            }
            InputAction::SearchChannels => {
                self.sidebar_collapsed = false;
                self.focus_channel_search_next = true;
            }
            InputAction::SearchCountries => {
                if self.playback_mode {
                    self.stop_playback_and_return(ctx);
                }
                self.focus_country_search_next = true;
            }
            InputAction::TogglePlayPause => {
                if self.playback_mode {
                    if let Ok(mut guard) = self.player.lock() {
                        if let Some(p) = guard.as_mut() {
                            let paused = p.is_paused();
                            p.set_paused(!paused);
                        }
                    }
                }
            }
            InputAction::ToggleMute => {
                self.settings.muted = !self.settings.muted;
                if let Ok(guard) = self.player.lock() {
                    if let Some(p) = guard.as_ref() {
                        p.set_mute(self.settings.muted);
                    }
                }
                let _ = self.storage.save_settings(&self.settings);
            }
            InputAction::VolumeUp => {
                self.settings.volume = (self.settings.volume + 5.0).min(130.0);
                if let Ok(guard) = self.player.lock() {
                    if let Some(p) = guard.as_ref() {
                        p.set_volume(self.settings.volume);
                    }
                }
                let _ = self.storage.save_settings(&self.settings);
            }
            InputAction::VolumeDown => {
                self.settings.volume = (self.settings.volume - 5.0).max(0.0);
                if let Ok(guard) = self.player.lock() {
                    if let Some(p) = guard.as_ref() {
                        p.set_volume(self.settings.volume);
                    }
                }
                let _ = self.storage.save_settings(&self.settings);
            }
            InputAction::PrevChannel => {
                self.switch_channel_relative(-1);
            }
            InputAction::NextChannel => {
                self.switch_channel_relative(1);
            }
            InputAction::ToggleFavourite => {
                if let Some(ch) = &self.active_channel {
                    let id = ch.id.clone();
                    self.toggle_favourite(&id);
                } else {
                    let list = self.visible_channels();
                    if let Some(ch) = list.get(self.focused_channel_idx) {
                        let id = ch.id.clone();
                        self.toggle_favourite(&id);
                    }
                }
            }
            InputAction::TogglePlayerControls => {
                if self.playback_mode {
                    self.overlay_pinned = !self.overlay_pinned;
                } else {
                    self.show_settings = !self.show_settings;
                }
            }
            InputAction::ContextMenu => {
                self.show_diagnostics = !self.show_diagnostics;
            }
            InputAction::Back => {
                if self.show_settings {
                    self.show_settings = false;
                } else if self.media_fullscreen {
                    self.set_media_fullscreen(ctx, false);
                } else if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                } else if self.playback_mode {
                    self.stop_playback_and_return(ctx);
                }
            }
            InputAction::NavigateUp => match self.focus_zone {
                FocusZone::ChannelList => {
                    self.focused_channel_idx = self.focused_channel_idx.saturating_sub(1);
                }
                FocusZone::CountryGrid => {
                    self.focused_country_idx = self.focused_country_idx.saturating_sub(3);
                }
                _ => {}
            },
            InputAction::NavigateDown => match self.focus_zone {
                FocusZone::ChannelList => {
                    let len = self.visible_channels().len();
                    if len > 0 {
                        self.focused_channel_idx = (self.focused_channel_idx + 1).min(len - 1);
                    }
                }
                FocusZone::CountryGrid => {
                    let len = self.filtered_countries().len();
                    if len > 0 {
                        self.focused_country_idx = (self.focused_country_idx + 3).min(len - 1);
                    }
                }
                _ => {}
            },
            InputAction::NavigateLeft => {
                if self.focus_zone == FocusZone::CountryGrid {
                    if self.focused_country_idx == 0 {
                        self.focus_zone = FocusZone::ChannelList;
                    } else {
                        self.focused_country_idx -= 1;
                    }
                }
            }
            InputAction::NavigateRight => {
                if self.focus_zone == FocusZone::ChannelList {
                    self.focus_zone = if self.playback_mode {
                        FocusZone::PlayerOverlay
                    } else {
                        FocusZone::CountryGrid
                    };
                } else if self.focus_zone == FocusZone::CountryGrid {
                    let len = self.filtered_countries().len();
                    if len > 0 {
                        self.focused_country_idx = (self.focused_country_idx + 1).min(len - 1);
                    }
                }
            }
            InputAction::Select => match self.focus_zone {
                FocusZone::ChannelList => {
                    let list = self.visible_channels();
                    if let Some(ch) = list.get(self.focused_channel_idx).cloned() {
                        self.start_channel(ch);
                    }
                }
                FocusZone::CountryGrid => {
                    let countries = self.filtered_countries();
                    if let Some(c) = countries.get(self.focused_country_idx) {
                        let code = c.code.clone();
                        self.select_country(&code);
                        self.focus_zone = FocusZone::ChannelList;
                    }
                }
                FocusZone::PlayerOverlay => {
                    self.overlay_pinned = !self.overlay_pinned;
                }
            },
        }
    }

    fn render_header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("voltrex_header")
            .frame(
                egui::Frame::new()
                    .fill(VoltrexTheme::SIDEBAR_BG)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0, VoltrexTheme::BORDER)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    paint_logo_badge(ui, 28.0);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("VOLTREX TV")
                            .size(18.0)
                            .strong()
                            .color(VoltrexTheme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Desktop Edition")
                            .size(12.0)
                            .color(VoltrexTheme::PRIMARY_ACCENT),
                    );

                    ui.add_space(12.0);
                    let (dot_color, conn_text) = match self.connection_state {
                        ConnectionState::Connecting => (VoltrexTheme::FAVOURITE, "Syncing"),
                        ConnectionState::Online => (VoltrexTheme::PRIMARY_ACCENT, "Connected"),
                        ConnectionState::CachedOffline => (VoltrexTheme::FAVOURITE, "Cached"),
                        ConnectionState::Error => (VoltrexTheme::ERROR, "Offline"),
                    };
                    Design::status_pill(ui, dot_color, conn_text);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                        if Design::action_button(
                            ui,
                            if is_fs {
                                AppIcon::ExitFullscreen
                            } else {
                                AppIcon::Fullscreen
                            },
                            if is_fs { "Exit" } else { "Fullscreen" },
                            is_fs,
                        )
                        .on_hover_text("Toggle Fullscreen (F11)")
                        .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fs));
                        }

                        if Design::action_button(
                            ui,
                            AppIcon::Settings,
                            "Settings",
                            self.show_settings,
                        )
                        .clicked()
                        {
                            self.show_settings = !self.show_settings;
                        }

                        if Design::action_button(
                            ui,
                            AppIcon::Refresh,
                            "Refresh",
                            false,
                        )
                        .on_hover_text("Refresh TV Garden metadata (Ctrl+R)")
                        .clicked()
                        {
                            self.trigger_refresh_countries();
                            if let Some(code) = self.selected_country.clone() {
                                self.trigger_fetch_country_channels(&code);
                            }
                        }

                        if Design::action_button(
                            ui,
                            AppIcon::Broadcast,
                            "All Channels",
                            self.show_all_channels_page,
                        )
                        .on_hover_text("Browse all worldwide channels by genre & language")
                        .clicked()
                        {
                            self.show_all_channels_page = !self.show_all_channels_page;
                            if self.show_all_channels_page {
                                self.playback_mode = false;
                                self.trigger_fetch_all_channels();
                            }
                        }
                    });
                });
            });
    }

    fn render_footer(&self, ui: &mut egui::Ui) {
        egui::Panel::bottom("voltrex_footer")
            .frame(
                egui::Frame::new()
                    .fill(VoltrexTheme::SIDEBAR_BG)
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .stroke(Stroke::new(1.0, VoltrexTheme::BORDER)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.status_message)
                            .size(12.0)
                            .color(VoltrexTheme::TEXT_SECONDARY),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Provider: TV Garden (Famelack Data)")
                                .size(12.0)
                                .color(VoltrexTheme::TEXT_SECONDARY),
                        );

                        let gp_count = self.gamepad.connected_gamepads().len();
                        if gp_count > 0 {
                            ui.separator();
                            ui.label(
                                RichText::new(format!("Gamepad: {gp_count}"))
                                    .size(12.0)
                                    .color(VoltrexTheme::PRIMARY_ACCENT),
                            );
                        }

                        if let Ok(guard) = self.player.lock() {
                            if let Some(p) = guard.as_ref() {
                                if !p.diagnostics.hwdec_current.is_empty() {
                                    ui.separator();
                                    ui.label(
                                        RichText::new(format!(
                                            "Decoder: {}",
                                            p.diagnostics.hwdec_current
                                        ))
                                        .size(12.0)
                                        .color(VoltrexTheme::PRIMARY_ACCENT),
                                    );
                                }
                            }
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        if self.playback_mode && self.sidebar_collapsed {
            return;
        }

        let total_w = ui.ctx().content_rect().width().max(800.0);
        let default_w = (total_w * self.settings.sidebar_width_ratio.clamp(0.24, 0.38))
            .clamp(250.0, 460.0);

        egui::Panel::left("channel_sidebar")
            .resizable(true)
            .default_size(default_w)
            .min_size(200.0)
            .max_size((total_w * 0.65).max(320.0))
            .frame(
                egui::Frame::new()
                    .fill(VoltrexTheme::SIDEBAR_BG)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(Stroke::new(1.0, VoltrexTheme::BORDER)),
            )
            .show(ui, |ui| {
                // Tabs: All | Favourites | Recently Watched
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.sidebar_tab == SidebarTab::All, "All")
                        .clicked()
                    {
                        self.sidebar_tab = SidebarTab::All;
                        self.selected_channel_lang = None;
                        self.focused_channel_idx = 0;
                    }
                    if ui
                        .selectable_label(
                            self.sidebar_tab == SidebarTab::Favourites,
                            format!("Favourites ({})", self.favourite_ids.len()),
                        )
                        .clicked()
                    {
                        self.sidebar_tab = SidebarTab::Favourites;
                        self.selected_channel_lang = None;
                        self.focused_channel_idx = 0;
                    }
                    if ui
                        .selectable_label(self.sidebar_tab == SidebarTab::Recent, "Recent")
                        .clicked()
                    {
                        self.sidebar_tab = SidebarTab::Recent;
                        self.selected_channel_lang = None;
                        self.focused_channel_idx = 0;
                    }
                });

                ui.add_space(8.0);

                // Search Channels + Language Filter
                let avail_langs = self.sidebar_available_languages();
                ui.horizontal(|ui| {
                    let has_lang_btn = avail_langs.len() > 1 || self.selected_channel_lang.is_some();
                    let search_w = (ui.available_width() - if has_lang_btn { 86.0 } else { 4.0 }).max(90.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.channel_search)
                            .hint_text("Search Channels (Ctrl+F)")
                            .desired_width(search_w),
                    );
                    if self.focus_channel_search_next {
                        resp.request_focus();
                        self.focus_channel_search_next = false;
                    }
                    if has_lang_btn {
                        let lang_label = self
                            .selected_channel_lang
                            .as_ref()
                            .map(|l| l.to_ascii_uppercase())
                            .unwrap_or_else(|| "Lang".to_string());
                        egui::ComboBox::from_id_salt("sidebar_lang_filter")
                            .width(74.0)
                            .selected_text(lang_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.selected_channel_lang, None, "All Lang");
                                for lang in &avail_langs {
                                    ui.selectable_value(
                                        &mut self.selected_channel_lang,
                                        Some(lang.clone()),
                                        lang.to_ascii_uppercase(),
                                    );
                                }
                            });
                    }
                });

                ui.add_space(6.0);

                let visible = self.visible_channels();

                // Selected Country Info + Count
                let ctx_clone = ui.ctx().clone();
                let selected_country_meta = self
                    .selected_country
                    .as_ref()
                    .and_then(|code| self.countries.iter().find(|c| &c.code == code))
                    .map(|c| (c.code.clone(), c.name.clone()));

                ui.horizontal(|ui| {
                    match self.sidebar_tab {
                        SidebarTab::All => {
                            if let Some((code, name)) = &selected_country_meta {
                                let flag = self.icons.flag_texture(&self.rt, &ctx_clone, code);
                                Design::country_flag(
                                    ui,
                                    flag.as_ref(),
                                    code,
                                    Vec2::new(22.0, 15.0),
                                );
                                ui.label(RichText::new(name).strong().size(14.0));
                            } else {
                                ui.label(RichText::new("Select a Country").strong().size(14.0));
                            }
                        }
                        SidebarTab::Favourites => {
                            ui.label(
                                RichText::new(format!(
                                    "{}  Favourite Channels",
                                    AppIcon::StarFilled.glyph()
                                ))
                                .strong()
                                .size(14.0),
                            );
                        }
                        SidebarTab::Recent => {
                            ui.label(
                                RichText::new(format!(
                                    "{}  Recently Watched",
                                    AppIcon::Broadcast.glyph()
                                ))
                                .strong()
                                .size(14.0),
                            );
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("{} ch", visible.len()))
                                .size(12.0)
                                .color(VoltrexTheme::TEXT_SECONDARY),
                        );
                    });
                });

                ui.separator();

                if visible.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No channels match your filter.")
                                .color(VoltrexTheme::TEXT_SECONDARY),
                        );
                    });
                    return;
                }

                // Virtualized channel list for high performance with thousands of items
                let row_height = 44.0;
                let mut play_requested: Option<Channel> = None;
                let mut fav_toggled: Option<String> = None;

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, row_height, visible.len(), |ui, row_range| {
                        for idx in row_range {
                            let ch = &visible[idx];
                            let is_playing = self
                                .active_channel
                                .as_ref()
                                .is_some_and(|a| a.id == ch.id);
                            let is_focused = self.focus_zone == FocusZone::ChannelList
                                && self.focused_channel_idx == idx;
                            let is_fav = self.favourite_ids.contains(&ch.id);
                            let avail = self.availability_map.get(&ch.id);
                            let (row_interact, clicked_fav) = Design::channel_row(
                                ui,
                                ch,
                                is_playing,
                                is_focused,
                                is_fav,
                                avail,
                                row_height,
                            );
                            if clicked_fav {
                                fav_toggled = Some(ch.id.clone());
                            }
                            if row_interact.clicked() {
                                self.focused_channel_idx = idx;
                                play_requested = Some(ch.clone());
                            }
                            row_interact.context_menu(|ui| {
                                if ui.button("Play Channel").clicked() {
                                    play_requested = Some(ch.clone());
                                    ui.close();
                                }
                                if ui
                                    .button(if is_fav {
                                        "Remove from Favourites"
                                    } else {
                                        "Add to Favourites"
                                    })
                                    .clicked()
                                {
                                    fav_toggled = Some(ch.id.clone());
                                    ui.close();
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });

                if let Some(id) = fav_toggled {
                    self.toggle_favourite(&id);
                }
                if let Some(ch) = play_requested {
                    self.start_channel(ch);
                }
            });
    }

    fn render_country_browser(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.country_search)
                    .hint_text("Search Countries (Ctrl+Shift+F)")
                    .desired_width(260.0),
            );
            if self.focus_country_search_next {
                resp.request_focus();
                self.focus_country_search_next = false;
            }

            ui.add_space(8.0);
            egui::ComboBox::from_id_salt("country_sort")
                .selected_text(match self.settings.country_sort {
                    CountrySortMode::Alphabetical => "Sort: A–Z",
                    CountrySortMode::RecentlySelected => "Sort: Recent",
                    CountrySortMode::ChannelCountDesc => "Sort: Channels",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.settings.country_sort,
                        CountrySortMode::Alphabetical,
                        "Alphabetical (A–Z)",
                    );
                    ui.selectable_value(
                        &mut self.settings.country_sort,
                        CountrySortMode::RecentlySelected,
                        "Recently Selected",
                    );
                    ui.selectable_value(
                        &mut self.settings.country_sort,
                        CountrySortMode::ChannelCountDesc,
                        "Most Channels",
                    );
                });

            ui.add_space(8.0);
            let fav_btn_lbl = format!(
                "{} ({})",
                if self.show_only_fav_countries {
                    AppIcon::StarFilled.glyph()
                } else {
                    AppIcon::StarOutline.glyph()
                },
                self.favourite_country_codes.len()
            );
            let fav_btn = egui::Button::new(
                RichText::new(fav_btn_lbl).color(if self.show_only_fav_countries {
                    VoltrexTheme::FAVOURITE
                } else {
                    VoltrexTheme::TEXT_PRIMARY
                }),
            );
            if ui
                .add(fav_btn)
                .on_hover_text("Filter to favourite countries")
                .clicked()
            {
                self.show_only_fav_countries = !self.show_only_fav_countries;
            }

            let filtered = self.filtered_countries();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} countries", filtered.len()))
                        .size(12.5)
                        .color(VoltrexTheme::TEXT_SECONDARY),
                );
            });
        });

        ui.add_space(10.0);

        let filtered = self.filtered_countries();
        if filtered.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(if self.show_only_fav_countries {
                        "No favourite countries yet. Click the ★ on any country card to pin it."
                    } else {
                        "No countries found. Click Refresh to sync TV Garden."
                    })
                    .color(VoltrexTheme::TEXT_SECONDARY),
                );
            });
            return;
        }

        let min_card_w = 185.0;
        let avail_w = ui.available_width().max(min_card_w);
        let cols = (avail_w / (min_card_w + 10.0)).floor().max(1.0) as usize;
        let card_w = (avail_w - (cols as f32 - 1.0) * 10.0) / cols as f32;
        let card_h = 68.0;

        let mut selected_code: Option<String> = None;
        let mut fav_country_toggled: Option<String> = None;
        let ctx_clone = ui.ctx().clone();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row_idx, chunk) in filtered.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        for (col_idx, country) in chunk.iter().enumerate() {
                            let flat_idx = row_idx * cols + col_idx;
                            let is_selected = self
                                .selected_country
                                .as_ref()
                                .is_some_and(|c| c == &country.code);
                            let is_focused = self.focus_zone == FocusZone::CountryGrid
                                && self.focused_country_idx == flat_idx;
                            let is_fav = self.favourite_country_codes.contains(&country.code);
                            let flag_tex =
                                self.icons.flag_texture(&self.rt, &ctx_clone, &country.code);

                            let (resp, clicked_fav) = Design::country_card(
                                ui,
                                flag_tex.as_ref(),
                                &country.code,
                                &country.name,
                                country.channel_count,
                                is_selected,
                                is_focused,
                                is_fav,
                                card_w,
                                card_h,
                            );

                            if clicked_fav {
                                fav_country_toggled = Some(country.code.clone());
                            }
                            if resp.clicked() {
                                self.focused_country_idx = flat_idx;
                                selected_code = Some(country.code.clone());
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            });

        if let Some(code) = fav_country_toggled {
            self.toggle_country_favourite(&code);
        }
        if let Some(code) = selected_code {
            self.select_country(&code);
        }
    }

    fn render_all_channels_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if Design::action_button(ui, AppIcon::ArrowLeft, "Countries", false).clicked() {
                self.show_all_channels_page = false;
                return;
            }
            ui.label(RichText::new("All Channels").size(16.0).strong());

            ui.add(
                egui::TextEdit::singleline(&mut self.all_channels_search)
                    .hint_text("Search all channels...")
                    .desired_width(220.0),
            );
            if !self.all_channels_search.is_empty() && ui.button("Clear").clicked() {
                self.all_channels_search.clear();
            }

            let genre_label = self
                .all_channels_genre
                .as_deref()
                .and_then(|slug| TV_GARDEN_GENRES.iter().find(|(s, _)| *s == slug).map(|(_, l)| *l))
                .unwrap_or("All Genres");
            let prev_genre = self.all_channels_genre.clone();
            egui::ComboBox::from_id_salt("all_channels_genre")
                .selected_text(genre_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.all_channels_genre, None, "All Genres");
                    for (slug, label) in TV_GARDEN_GENRES {
                        ui.selectable_value(
                            &mut self.all_channels_genre,
                            Some((*slug).to_string()),
                            *label,
                        );
                    }
                });
            if self.all_channels_genre != prev_genre {
                self.all_channels_lang = None;
                if let Some(slug) = self.all_channels_genre.clone() {
                    self.trigger_fetch_genre_channels(&slug);
                }
            }

            let active_source: &[Channel] = match &self.all_channels_genre {
                Some(slug) => self
                    .all_channels_genre_cache
                    .get(slug)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                None => &self.all_channels_cache,
            };

            let mut langs: Vec<String> = active_source
                .iter()
                .flat_map(|c| c.languages.iter().cloned())
                .collect();
            langs.sort();
            langs.dedup();

            if !langs.is_empty() || self.all_channels_lang.is_some() {
                let lang_lbl = self
                    .all_channels_lang
                    .as_ref()
                    .map(|l| l.to_ascii_uppercase())
                    .unwrap_or_else(|| "All Lang".to_string());
                egui::ComboBox::from_id_salt("all_channels_lang")
                    .selected_text(lang_lbl)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.all_channels_lang, None, "All Lang");
                        for lang in &langs {
                            ui.selectable_value(
                                &mut self.all_channels_lang,
                                Some(lang.clone()),
                                lang.to_ascii_uppercase(),
                            );
                        }
                    });
            }

            let q = self.all_channels_search.trim().to_ascii_lowercase();
            let filtered_count = active_source
                .iter()
                .filter(|ch| {
                    let match_lang = self
                        .all_channels_lang
                        .as_ref()
                        .is_none_or(|l| ch.languages.contains(l));
                    let match_q = q.is_empty()
                        || ch.name.to_ascii_lowercase().contains(&q)
                        || ch.country_code.to_ascii_lowercase().contains(&q);
                    match_lang && match_q
                })
                .count();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{filtered_count} channels"))
                        .size(12.5)
                        .color(VoltrexTheme::TEXT_SECONDARY),
                );
            });
        });

        ui.add_space(10.0);

        let is_loading = (self.all_channels_genre.is_none()
            && self.all_channels_loading
            && self.all_channels_cache.is_empty())
            || (self.all_channels_genre.is_some()
                && self.all_channels_genre_loading
                && self
                    .all_channels_genre
                    .as_ref()
                    .is_none_or(|s| !self.all_channels_genre_cache.contains_key(s)));

        if is_loading {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Loading channels...").color(VoltrexTheme::TEXT_SECONDARY));
            });
            return;
        }

        let err_opt = if self.all_channels_genre.is_none() {
            self.all_channels_error.as_ref()
        } else {
            self.all_channels_genre_error.as_ref()
        };

        let active_source: Vec<Channel> = match &self.all_channels_genre {
            Some(slug) => self
                .all_channels_genre_cache
                .get(slug)
                .cloned()
                .unwrap_or_default(),
            None => self.all_channels_cache.clone(),
        };

        if let Some(err) = err_opt.cloned() {
            if active_source.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.colored_label(VoltrexTheme::ERROR, format!("Failed to load channels: {err}"));
                    ui.add_space(10.0);
                    if ui.button("Retry").clicked() {
                        match self.all_channels_genre.clone() {
                            Some(slug) => self.trigger_fetch_genre_channels(&slug),
                            None => self.trigger_fetch_all_channels(),
                        }
                    }
                });
                return;
            }
        }

        let q = self.all_channels_search.trim().to_ascii_lowercase();
        let filtered: Vec<Channel> = active_source
            .into_iter()
            .filter(|ch| {
                let match_lang = self
                    .all_channels_lang
                    .as_ref()
                    .is_none_or(|l| ch.languages.contains(l));
                let match_q = q.is_empty()
                    || ch.name.to_ascii_lowercase().contains(&q)
                    || ch.country_code.to_ascii_lowercase().contains(&q);
                match_lang && match_q
            })
            .collect();

        if filtered.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("No channels match your filters.")
                        .color(VoltrexTheme::TEXT_SECONDARY),
                );
            });
            return;
        }

        let min_card_w = 240.0;
        let avail_w = ui.available_width().max(min_card_w);
        let cols = (avail_w / (min_card_w + 10.0)).floor().max(1.0) as usize;
        let card_w = (avail_w - (cols as f32 - 1.0) * 10.0) / cols as f32;
        let row_height = 54.0;
        let total_rows = filtered.len().div_ceil(cols);

        let mut play_requested: Option<Channel> = None;
        let mut fav_toggled: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, row_height, total_rows, |ui, row_range| {
                for row_idx in row_range {
                    let start = row_idx * cols;
                    let end = (start + cols).min(filtered.len());
                    ui.horizontal(|ui| {
                        for ch in &filtered[start..end] {
                            let is_fav = self.favourite_ids.contains(&ch.id);
                            let avail = self.availability_map.get(&ch.id);
                            ui.allocate_ui(Vec2::new(card_w, row_height - 6.0), |ui| {
                                let (resp, clicked_fav) = Design::channel_row(
                                    ui,
                                    ch,
                                    false,
                                    false,
                                    is_fav,
                                    avail,
                                    row_height - 4.0,
                                );
                                if clicked_fav {
                                    fav_toggled = Some(ch.id.clone());
                                }
                                if resp.clicked() {
                                    play_requested = Some(ch.clone());
                                }
                            });
                        }
                    });
                }
            });

        if let Some(id) = fav_toggled {
            self.toggle_favourite(&id);
        }
        if let Some(ch) = play_requested {
            self.start_channel(ch);
        }
    }

    fn ensure_video_fbo(&mut self, frame: &mut eframe::Frame, w: i32, h: i32) -> Option<egui::TextureId> {
        let gl = self.gl_ctx.as_ref()?;
        let mut guard = self.video_fbo.lock().ok()?;
        if let Some(state) = guard.as_ref() {
            return Some(state.tex_id);
        }
        unsafe {
            let fbo = gl.create_framebuffer().ok()?;
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w.max(1),
                h.max(1),
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);

            let tex_id = frame.register_native_glow_texture(texture);
            *guard = Some(VideoFboState {
                fbo,
                texture,
                tex_id,
                width: w.max(1),
                height: h.max(1),
            });
            Some(tex_id)
        }
    }

    fn render_player_view(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
    ) {
        let video_rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(video_rect, Sense::click_and_drag());

        if response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.overlay_last_activity = Instant::now();
        }
        if response.double_clicked() {
            self.set_media_fullscreen(ctx, !self.media_fullscreen);
        }

        // Paint black video backdrop
        ui.painter().rect_filled(video_rect, 0.0, Color32::BLACK);

        let ppp = ctx.pixels_per_point();
        let target_w = (video_rect.width() * ppp).round().max(1.0) as i32;
        let target_h = (video_rect.height() * ppp).round().max(1.0) as i32;

        if let Some(tex_id) = self.ensure_video_fbo(frame, target_w, target_h) {
            let player_arc = Arc::clone(&self.player);
            let fbo_arc = Arc::clone(&self.video_fbo);

            let cb = egui::PaintCallback {
                rect: video_rect,
                callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_info, painter| {
                    let gl = painter.gl();
                    unsafe {
                        let prev_fbo = gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING);
                        let prev_scissor = gl.is_enabled(glow::SCISSOR_TEST);

                        if let Ok(mut fbo_guard) = fbo_arc.lock() {
                            if let Some(fbo_state) = fbo_guard.as_mut() {
                                if fbo_state.width != target_w || fbo_state.height != target_h {
                                    gl.bind_texture(glow::TEXTURE_2D, Some(fbo_state.texture));
                                    gl.tex_image_2d(
                                        glow::TEXTURE_2D,
                                        0,
                                        glow::RGBA8 as i32,
                                        target_w,
                                        target_h,
                                        0,
                                        glow::RGBA,
                                        glow::UNSIGNED_BYTE,
                                        glow::PixelUnpackData::Slice(None),
                                    );
                                    gl.bind_texture(glow::TEXTURE_2D, None);
                                    fbo_state.width = target_w;
                                    fbo_state.height = target_h;
                                }

                                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo_state.fbo));
                                gl.disable(glow::SCISSOR_TEST);
                                gl.viewport(0, 0, target_w, target_h);

                                if let Ok(mut guard) = player_arc.lock() {
                                    if let Some(player) = guard.as_mut() {
                                        if !player.has_gl_context() {
                                            if let Err(e) = player.init_gl_render_context() {
                                                tracing::error!(
                                                    "Failed to init mpv GL render context: {e}"
                                                );
                                            }
                                        }
                                        if player.has_gl_context() {
                                            let fbo_id = fbo_state.fbo.0.get() as i32;
                                            player.render_to_fbo(fbo_id, target_w, target_h, false);
                                        }
                                    }
                                }
                            }
                        }

                        let restore_fbo =
                            NonZeroU32::new(prev_fbo as u32).map(glow::NativeFramebuffer);
                        gl.bind_framebuffer(glow::FRAMEBUFFER, restore_fbo);
                        if prev_scissor {
                            gl.enable(glow::SCISSOR_TEST);
                        }
                    }
                })),
            };
            ui.painter().add(cb);
            ui.painter().image(
                tex_id,
                video_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // Determine overlay visibility
        let timeout = Duration::from_secs_f32(self.settings.overlay_timeout_secs.max(1.5));
        let overlay_visible = self.overlay_pinned
            || self.last_error_banner.is_some()
            || self.overlay_last_activity.elapsed() < timeout;

        // Auto-hide cursor in fullscreen when overlay is hidden
        let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if !overlay_visible && is_fs && response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }

        if !overlay_visible {
            return;
        }

        // Top playback overlay bar
        let top_rect = egui::Rect::from_min_max(
            video_rect.min + egui::vec2(14.0, 14.0),
            egui::pos2(video_rect.max.x - 14.0, video_rect.min.y + 72.0),
        );
        egui::Area::new(ui.make_persistent_id("player_overlay_top"))
            .fixed_pos(top_rect.min)
            .show(ctx, |ui| {
                ui.set_width(top_rect.width());
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(13, 17, 23, 215))
                    .stroke(Stroke::new(1.0, VoltrexTheme::BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if Design::action_button(
                                ui,
                                AppIcon::ArrowLeft,
                                "Countries",
                                false,
                            )
                            .clicked()
                            {
                                self.stop_playback_and_return(ctx);
                                return;
                            }
                            if Design::action_button(
                                ui,
                                AppIcon::Sidebar,
                                if self.sidebar_collapsed {
                                    "Show Channels"
                                } else {
                                    "Hide Channels"
                                },
                                !self.sidebar_collapsed,
                            )
                            .clicked()
                            {
                                self.sidebar_collapsed = !self.sidebar_collapsed;
                            }

                            ui.separator();

                            if let Some(ch) = &self.active_channel {
                                let flag = self.icons.flag_texture(&self.rt, ctx, &ch.country_code);
                                Design::country_flag(
                                    ui,
                                    flag.as_ref(),
                                    &ch.country_code,
                                    Vec2::new(22.0, 15.0),
                                );
                                ui.label(RichText::new(&ch.name).size(16.0).strong());
                            }

                            let (status_dot, status_lbl) = if self.last_error_banner.is_some() {
                                (VoltrexTheme::ERROR, "DOWN")
                            } else {
                                let st = self
                                    .player
                                    .lock()
                                    .ok()
                                    .and_then(|g| g.as_ref().map(|p| p.status.clone()))
                                    .unwrap_or(PlaybackStatus::Idle);
                                match st {
                                    PlaybackStatus::Playing | PlaybackStatus::Paused => {
                                        (VoltrexTheme::PRIMARY_ACCENT, "LIVE")
                                    }
                                    PlaybackStatus::Error(_) => (VoltrexTheme::ERROR, "DOWN"),
                                    PlaybackStatus::Loading
                                    | PlaybackStatus::Buffering
                                    | PlaybackStatus::Reconnecting { .. } => {
                                        (VoltrexTheme::FAVOURITE, "CONNECTING")
                                    }
                                    PlaybackStatus::Idle => (VoltrexTheme::TEXT_SECONDARY, "IDLE"),
                                }
                            };
                            Design::status_pill(ui, status_dot, status_lbl);

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Design::icon_button(
                                    ui,
                                    if self.media_fullscreen {
                                        AppIcon::ExitFullscreen
                                    } else {
                                        AppIcon::Fullscreen
                                    },
                                    if self.media_fullscreen {
                                        "Exit Media Fullscreen (Esc)"
                                    } else {
                                        "Channel Media Fullscreen"
                                    },
                                    self.media_fullscreen,
                                )
                                .clicked()
                                {
                                    self.set_media_fullscreen(ctx, !self.media_fullscreen);
                                }
                                if Design::icon_button(
                                    ui,
                                    AppIcon::ChartBar,
                                    "Playback Diagnostics",
                                    self.show_diagnostics,
                                )
                                .clicked()
                                {
                                    self.show_diagnostics = !self.show_diagnostics;
                                }

                                if let Ok(guard) = self.player.lock() {
                                    if let Some(p) = guard.as_ref() {
                                        if p.diagnostics.width > 0 && p.diagnostics.height > 0 {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}x{} · {:.0}fps · {}",
                                                    p.diagnostics.width,
                                                    p.diagnostics.height,
                                                    p.diagnostics.fps,
                                                    p.diagnostics.hwdec_current
                                                ))
                                                .size(12.0)
                                                .color(VoltrexTheme::TEXT_SECONDARY),
                                            );
                                        }
                                    }
                                }
                            });
                        });
                    });
            });

        // Error / Recovery banner if needed
        if let Some(err) = self.last_error_banner.clone() {
            egui::Area::new(ui.make_persistent_id("player_error_banner"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(19, 24, 32, 240))
                        .stroke(Stroke::new(1.5, VoltrexTheme::ERROR))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_max_width(460.0);
                            ui.label(
                                RichText::new("Stream Playback Notice")
                                    .size(16.0)
                                    .strong()
                                    .color(VoltrexTheme::ERROR),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new(&err).color(VoltrexTheme::TEXT_PRIMARY));
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if ui.button("Retry Channel").clicked() {
                                    if let Some(ch) = self.active_channel.clone() {
                                        self.start_channel(ch);
                                    }
                                }
                                if ui.button("Back to Countries").clicked() {
                                    self.stop_playback_and_return(ctx);
                                }
                            });
                        });
                });
        }

        // Bottom playback controls bar
        let bot_pos = egui::pos2(video_rect.min.x + 14.0, video_rect.max.y - 72.0);
        egui::Area::new(ui.make_persistent_id("player_overlay_bottom"))
            .fixed_pos(bot_pos)
            .show(ctx, |ui| {
                ui.set_width((video_rect.width() - 28.0).max(200.0));
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(13, 17, 23, 215))
                    .stroke(Stroke::new(1.0, VoltrexTheme::BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if Design::action_button(
                                ui,
                                AppIcon::Prev,
                                "Prev",
                                false,
                            )
                            .clicked()
                            {
                                self.switch_channel_relative(-1);
                            }

                            let is_paused = self
                                .player
                                .lock()
                                .ok()
                                .and_then(|g| g.as_ref().map(|p| p.is_paused()))
                                .unwrap_or(false);
                            if Design::action_button(
                                ui,
                                if is_paused {
                                    AppIcon::Play
                                } else {
                                    AppIcon::Pause
                                },
                                if is_paused { "Play" } else { "Pause" },
                                !is_paused,
                            )
                            .clicked()
                            {
                                if let Ok(mut guard) = self.player.lock() {
                                    if let Some(p) = guard.as_mut() {
                                        p.set_paused(!is_paused);
                                    }
                                }
                            }

                            if Design::action_button(
                                ui,
                                AppIcon::Next,
                                "Next",
                                false,
                            )
                            .clicked()
                            {
                                self.switch_channel_relative(1);
                            }

                            ui.separator();

                            if Design::icon_button(
                                ui,
                                if self.settings.muted {
                                    AppIcon::VolumeMuted
                                } else {
                                    AppIcon::VolumeHigh
                                },
                                "Toggle Mute (Ctrl+M)",
                                self.settings.muted,
                            )
                            .clicked()
                            {
                                self.settings.muted = !self.settings.muted;
                                if let Ok(guard) = self.player.lock() {
                                    if let Some(p) = guard.as_ref() {
                                        p.set_mute(self.settings.muted);
                                    }
                                }
                                let _ = self.storage.save_settings(&self.settings);
                            }

                            let mut vol = self.settings.volume as f32;
                            if ui
                                .add(egui::Slider::new(&mut vol, 0.0..=130.0).show_value(false))
                                .changed()
                            {
                                self.settings.volume = f64::from(vol);
                                if let Ok(guard) = self.player.lock() {
                                    if let Some(p) = guard.as_ref() {
                                        p.set_volume(self.settings.volume);
                                    }
                                }
                                let _ = self.storage.save_settings(&self.settings);
                            }
                            ui.label(
                                RichText::new(format!("{:.0}%", self.settings.volume))
                                    .size(12.0)
                                    .color(VoltrexTheme::TEXT_SECONDARY),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(ch) = self.active_channel.clone() {
                                    let is_fav = self.favourite_ids.contains(&ch.id);
                                    if Design::icon_button(
                                        ui,
                                        if is_fav {
                                            AppIcon::StarFilled
                                        } else {
                                            AppIcon::StarOutline
                                        },
                                        "Toggle Favourite (Ctrl+D)",
                                        is_fav,
                                    )
                                    .clicked()
                                    {
                                        self.toggle_favourite(&ch.id);
                                    }
                                }

                                if Design::action_button(
                                    ui,
                                    AppIcon::AspectRatio,
                                    self.aspect_mode.label(),
                                    self.aspect_mode != AspectRatioMode::Auto,
                                )
                                .clicked()
                                {
                                    self.aspect_mode = self.aspect_mode.next();
                                    if let Ok(guard) = self.player.lock() {
                                        if let Some(p) = guard.as_ref() {
                                            p.set_aspect_ratio(self.aspect_mode);
                                        }
                                    }
                                }
                            });
                        });
                    });
            });
    }

    fn render_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        egui::Window::new("Voltrex TV Settings")
            .open(&mut open)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.heading("Hardware Video Decoding");
                ui.add_space(4.0);
                let prev_hw = self.settings.hwdec_mode;
                egui::ComboBox::from_id_salt("hwdec_select")
                    .selected_text(self.settings.hwdec_mode.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.hwdec_mode,
                            HwDecMode::Auto,
                            HwDecMode::Auto.label(),
                        );
                        for &backend in HwDecBackend::platform_backends() {
                            let mode = HwDecMode::Preferred(backend);
                            ui.selectable_value(&mut self.settings.hwdec_mode, mode, mode.label());
                        }
                        ui.selectable_value(
                            &mut self.settings.hwdec_mode,
                            HwDecMode::SoftwareFallback,
                            HwDecMode::SoftwareFallback.label(),
                        );
                        ui.selectable_value(
                            &mut self.settings.hwdec_mode,
                            HwDecMode::Disabled,
                            HwDecMode::Disabled.label(),
                        );
                    });
                if self.settings.hwdec_mode != prev_hw {
                    if let Ok(guard) = self.player.lock() {
                        if let Some(p) = guard.as_ref() {
                            p.set_hwdec(self.settings.hwdec_mode);
                        }
                    }
                    let _ = self.storage.save_settings(&self.settings);
                }

                ui.separator();
                ui.heading("Interface & Accessibility");
                let prev_scale = self.settings.ui_scale;
                ui.add(
                    egui::Slider::new(&mut self.settings.ui_scale, 0.8..=1.6)
                        .text("Interface Scale"),
                );
                if (self.settings.ui_scale - prev_scale).abs() > 0.01 {
                    VoltrexTheme::apply(ctx, self.settings.ui_scale);
                    let _ = self.storage.save_settings(&self.settings);
                }

                ui.add(
                    egui::Slider::new(&mut self.settings.overlay_timeout_secs, 2.0..=12.0)
                        .text("Overlay Auto-Hide (sec)"),
                );

                ui.separator();
                ui.heading("Playback & Provider");
                ui.label(format!(
                    "Database: {}",
                    self.storage.db_path().display()
                ));
                ui.label("Data Source: TV Garden (Famelack Data, MIT License)");
                if let Some(err) = &self.player_init_error {
                    ui.colored_label(VoltrexTheme::ERROR, err);
                }

                ui.separator();
                ui.horizontal(|ui| {
                    paint_logo_badge(ui, 32.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Voltrex TV — Desktop Edition")
                                .strong()
                                .color(VoltrexTheme::TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new("Developed by Mohomed Ziard | Voltrex Digital")
                                .size(12.5)
                                .color(VoltrexTheme::PRIMARY_ACCENT),
                        );
                    });
                });
            });
        self.show_settings = open;
    }

    fn render_diagnostics_window(&mut self, ctx: &egui::Context) {
        if !self.show_diagnostics {
            return;
        }
        let mut open = self.show_diagnostics;
        egui::Window::new("Playback Diagnostics")
            .open(&mut open)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                if let Ok(guard) = self.player.lock() {
                    if let Some(p) = guard.as_ref() {
                        ui.label(format!("libmpv: {}", p.diagnostics.libmpv_path));
                        ui.label(format!(
                            "Active Decoder: {}",
                            if p.diagnostics.hwdec_current.is_empty() {
                                "inactive"
                            } else {
                                &p.diagnostics.hwdec_current
                            }
                        ));
                        ui.label(format!("Codec: {}", p.diagnostics.video_codec));
                        ui.label(format!(
                            "Resolution: {}x{} @ {:.1} fps",
                            p.diagnostics.width, p.diagnostics.height, p.diagnostics.fps
                        ));
                        ui.label(format!("Bitrate: {} kbps", p.diagnostics.bitrate_kbps));
                        ui.label(format!("Seekable: {}", p.diagnostics.seekable));
                    } else {
                        ui.colored_label(
                            VoltrexTheme::ERROR,
                            "libmpv not loaded on this system.",
                        );
                    }
                }
            });
        self.show_diagnostics = open;
    }
    fn render_splash_screen(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let elapsed = self.splash_started_at.elapsed().as_secs_f32();
        let min_duration = 1.35;
        let max_duration = 2.6;
        let synced = self.connection_state != ConnectionState::Connecting || !self.countries.is_empty();

        if (elapsed >= min_duration && synced) || elapsed >= max_duration {
            self.splash_done = true;
            return;
        }

        // Allow skipping splash with click or key press
        let skip = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.key_pressed(Key::Enter)
                || i.key_pressed(Key::Space)
                || i.key_pressed(Key::Escape)
        });
        if skip && elapsed > 0.25 {
            self.splash_done = true;
            return;
        }

        ctx.request_repaint();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(VoltrexTheme::MAIN_BG))
            .show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                let center = rect.center();

                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(rect),
                    |ui| {
                        ui.vertical_centered(|ui| {
                            let top_pad = (rect.height() * 0.5 - 145.0).max(24.0);
                            ui.add_space(top_pad);

                            paint_logo_badge(ui, 96.0);
                            ui.add_space(18.0);

                            ui.label(
                                RichText::new("VOLTREX TV")
                                    .size(28.0)
                                    .strong()
                                    .color(VoltrexTheme::TEXT_PRIMARY),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("DESKTOP EDITION")
                                    .size(12.5)
                                    .strong()
                                    .color(VoltrexTheme::PRIMARY_ACCENT),
                            );
                            ui.add_space(22.0);

                            // Smooth progress bar
                            let progress = (elapsed / min_duration).clamp(0.0, 1.0);
                            let bar_w = 240.0;
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(bar_w, 5.0), Sense::hover());
                            ui.painter().rect_filled(
                                bar_rect,
                                CornerRadius::same(3),
                                VoltrexTheme::CARD_BG,
                            );
                            let fill_rect = Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new(bar_w * progress, bar_rect.height()),
                            );
                            ui.painter().rect_filled(
                                fill_rect,
                                CornerRadius::same(3),
                                VoltrexTheme::PRIMARY_ACCENT,
                            );

                            ui.add_space(12.0);
                            let status = if self.player_init_error.is_some() {
                                "Starting interface (libmpv unavailable)..."
                            } else if !synced {
                                "Syncing TV Garden channel directory..."
                            } else {
                                "Ready — Loading workspace..."
                            };
                            ui.label(
                                RichText::new(status)
                                    .size(12.5)
                                    .color(VoltrexTheme::TEXT_SECONDARY),
                            );
                        });
                    },
                );

                // Bottom developer credit
                ui.painter().text(
                    pos2(center.x, rect.max.y - 26.0),
                    Align2::CENTER_CENTER,
                    "Developed by Mohomed Ziard | Voltrex Digital",
                    egui::FontId::proportional(12.0),
                    VoltrexTheme::TEXT_SECONDARY,
                );
            });
    }
}

impl eframe::App for VoltrexApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.icons.poll(&ctx);
        self.process_bg_messages();
        self.poll_player_and_recovery(&ctx);

        if !self.splash_done {
            self.render_splash_screen(&ctx, ui);
            return;
        }

        self.handle_inputs(&ctx);

        if !(self.playback_mode && self.media_fullscreen) {
            self.render_header(ui);
            self.render_footer(ui);
            self.render_sidebar(ui);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(VoltrexTheme::MAIN_BG)
                    .inner_margin(if self.playback_mode {
                        egui::Margin::ZERO
                    } else {
                        egui::Margin::same(14)
                    }),
            )
            .show(ui, |ui| {
                if self.playback_mode {
                    self.render_player_view(&ctx, ui, frame);
                } else if self.show_all_channels_page {
                    self.render_all_channels_page(ui);
                } else {
                    self.render_country_browser(ui);
                }
            });

        self.render_settings_window(&ctx);
        self.render_diagnostics_window(&ctx);
    }
}
