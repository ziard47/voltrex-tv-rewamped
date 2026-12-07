use directories::ProjectDirs;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use egui_phosphor::regular as ph;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::mpsc;

/// Semantic UI icons backed by Phosphor vector icon font (`egui-phosphor`).
#[derive(Debug, Clone, Copy)]
pub enum AppIcon {
    Play,
    Pause,
    Prev,
    Next,
    VolumeHigh,
    VolumeMuted,
    StarFilled,
    StarOutline,
    Search,
    Refresh,
    Settings,
    Tv,
    Fullscreen,
    ExitFullscreen,
    ArrowLeft,
    ChartBar,
    Globe,
    Broadcast,
    Keyboard,
    Sidebar,
    AspectRatio,
    CheckCircle,
    Warning,
}

impl AppIcon {
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Play => ph::PLAY,
            Self::Pause => ph::PAUSE,
            Self::Prev => ph::SKIP_BACK,
            Self::Next => ph::SKIP_FORWARD,
            Self::VolumeHigh => ph::SPEAKER_HIGH,
            Self::VolumeMuted => ph::SPEAKER_SLASH,
            Self::StarFilled => egui_phosphor::fill::STAR,
            Self::StarOutline => ph::STAR,
            Self::Search => ph::MAGNIFYING_GLASS,
            Self::Refresh => ph::ARROWS_CLOCKWISE,
            Self::Settings => ph::GEAR,
            Self::Tv => ph::TELEVISION,
            Self::Fullscreen => ph::ARROWS_OUT,
            Self::ExitFullscreen => ph::ARROWS_IN,
            Self::ArrowLeft => ph::ARROW_LEFT,
            Self::ChartBar => ph::CHART_BAR,
            Self::Globe => ph::GLOBE,
            Self::Broadcast => ph::BROADCAST,
            Self::Keyboard => ph::KEYBOARD,
            Self::Sidebar => ph::SIDEBAR_SIMPLE,
            Self::AspectRatio => ph::FRAME_CORNERS,
            Self::CheckCircle => ph::CHECK_CIRCLE,
            Self::Warning => ph::WARNING_CIRCLE,
        }
    }
}

enum FlagState {
    Loading,
    Ready(TextureHandle),
    Failed,
}

struct FlagLoadedMsg {
    code: String,
    image: Option<ColorImage>,
}

/// Centralized icon & asset manager handling Phosphor vector fonts and disk-cached country flags.
pub struct IconsManager {
    flags: HashMap<String, FlagState>,
    cache_dir: Option<PathBuf>,
    http: reqwest::Client,
    tx: mpsc::UnboundedSender<FlagLoadedMsg>,
    rx: mpsc::UnboundedReceiver<FlagLoadedMsg>,
}

impl IconsManager {
    /// Registers Phosphor icon fonts and `egui_extras` image loaders on the `egui::Context`.
    pub fn init(ctx: &Context) -> Self {
        egui_extras::install_image_loaders(ctx);

        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Fill);
        ctx.set_fonts(fonts);

        let cache_dir = ProjectDirs::from("com", "Voltrex Digital", "Voltrex TV")
            .map(|d| d.cache_dir().join("flags"));
        if let Some(ref dir) = cache_dir {
            let _ = std::fs::create_dir_all(dir);
        }

        let http = reqwest::Client::builder()
            .user_agent(concat!("VoltrexTV/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let (tx, rx) = mpsc::unbounded_channel();

        Self {
            flags: HashMap::new(),
            cache_dir,
            http,
            tx,
            rx,
        }
    }

    /// Drains completed flag image decodes and uploads them as GPU textures.
    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg.image {
                Some(img) => {
                    let tex = ctx.load_texture(
                        format!("flag_{}", msg.code),
                        img,
                        TextureOptions::LINEAR,
                    );
                    self.flags.insert(msg.code, FlagState::Ready(tex));
                    ctx.request_repaint();
                }
                None => {
                    self.flags.insert(msg.code, FlagState::Failed);
                }
            }
        }
    }

    /// Returns a cached country flag texture if ready, or schedules an async disk/network load.
    pub fn flag_texture(
        &mut self,
        rt: &tokio::runtime::Runtime,
        ctx: &Context,
        country_code: &str,
    ) -> Option<TextureHandle> {
        let code = country_code.trim().to_ascii_lowercase();
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }

        match self.flags.get(&code) {
            Some(FlagState::Ready(tex)) => return Some(tex.clone()),
            Some(FlagState::Loading | FlagState::Failed) => return None,
            None => {}
        }

        self.flags.insert(code.clone(), FlagState::Loading);

        let cache_file = self.cache_dir.as_ref().map(|d| d.join(format!("{code}.png")));
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();

        rt.spawn(async move {
            let bytes = if let Some(ref path) = cache_file {
                if let Ok(disk_bytes) = std::fs::read(path) {
                    Some(disk_bytes)
                } else {
                    fetch_and_cache_flag(&http, &code, Some(path)).await
                }
            } else {
                fetch_and_cache_flag(&http, &code, None).await
            };

            let image = bytes.and_then(|b| decode_rgba(&b));
            let _ = tx.send(FlagLoadedMsg { code, image });
            ctx_clone.request_repaint();
        });

        None
    }
}

async fn fetch_and_cache_flag(
    http: &reqwest::Client,
    code_lower: &str,
    cache_path: Option<&PathBuf>,
) -> Option<Vec<u8>> {
    let cdn_code = match code_lower {
        "uk" => "gb",
        "el" => "gr",
        other => other,
    };
    let url = format!("https://flagcdn.com/w80/{cdn_code}.png");
    let resp = http.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?.to_vec();
    if let Some(path) = cache_path {
        let _ = std::fs::write(path, &bytes);
    }
    Some(bytes)
}

fn decode_rgba(bytes: &[u8]) -> Option<ColorImage> {
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
