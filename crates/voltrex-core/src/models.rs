use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns current Unix timestamp in seconds.
pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Normalized country representation independent of any specific provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Country {
    /// Uppercase ISO 3166-1 alpha-2 code (e.g. "LK", "US", "GB").
    pub code: String,
    pub name: String,
    pub capital: Option<String>,
    pub time_zone: Option<String>,
    pub channel_count: u32,
    pub has_channels: bool,
    pub flag_emoji: String,
    pub last_selected_at: Option<i64>,
}

impl Country {
    /// Converts a two-letter ISO country code into its Unicode regional indicator flag emoji.
    pub fn flag_from_code(code: &str) -> String {
        let upper = code.trim().to_ascii_uppercase();
        let bytes = upper.as_bytes();
        if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic() {
            let c1 = char::from_u32(0x1F1E6 + u32::from(bytes[0] - b'A')).unwrap_or('🏳');
            let c2 = char::from_u32(0x1F1E6 + u32::from(bytes[1] - b'A')).unwrap_or('🏳');
            format!("{c1}{c2}")
        } else {
            "🌐".to_string()
        }
    }
}

/// Classification of a stream URL.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum StreamSourceKind {
    Hls,
    Dash,
    MpegTs,
    HttpProgressive,
    YouTubeEmbed,
    Other,
}

impl StreamSourceKind {
    /// Infers stream kind from URL extension or host.
    pub fn infer(url: &str, is_youtube: bool) -> Self {
        if is_youtube || url.contains("youtube.com/") || url.contains("youtube-nocookie.com/") {
            return Self::YouTubeEmbed;
        }
        let lower = url.to_ascii_lowercase();
        let path_part = lower.split('?').next().unwrap_or(&lower);
        if path_part.ends_with(".m3u8") || lower.contains("m3u8") {
            Self::Hls
        } else if path_part.ends_with(".mpd") || lower.contains(".mpd") {
            Self::Dash
        } else if path_part.ends_with(".ts") || lower.contains("/ts/") {
            Self::MpegTs
        } else if path_part.ends_with(".mp4") || path_part.ends_with(".webm") {
            Self::HttpProgressive
        } else {
            Self::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hls => "HLS",
            Self::Dash => "DASH",
            Self::MpegTs => "MPEG-TS",
            Self::HttpProgressive => "HTTP",
            Self::YouTubeEmbed => "YouTube",
            Self::Other => "Stream",
        }
    }

    /// Direct IPTV streams are playable natively by libmpv without external helpers.
    pub fn is_native_direct(self) -> bool {
        !matches!(self, Self::YouTubeEmbed)
    }
}

/// Authorized stream source for a channel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamSource {
    pub url: String,
    pub kind: StreamSourceKind,
    /// Lower value = higher priority.
    pub priority: u16,
    pub label: String,
}

/// Normalized television channel representation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Channel {
    /// Stable provider identifier (e.g. TV Garden nanoid) used to preserve favourites across updates.
    pub id: String,
    pub name: String,
    /// Uppercase ISO 3166-1 alpha-2 country code.
    pub country_code: String,
    pub languages: Vec<String>,
    pub categories: Vec<String>,
    pub logo_url: Option<String>,
    pub sources: Vec<StreamSource>,
    pub is_geo_blocked: bool,
    pub provider_id: String,
}

impl Channel {
    /// Returns the primary category label if present.
    pub fn primary_category(&self) -> Option<&str> {
        self.categories.first().map(String::as_str)
    }

    /// Returns true if the channel has at least one direct non-YouTube stream.
    pub fn has_direct_stream(&self) -> bool {
        self.sources.iter().any(|s| s.kind.is_native_direct())
    }
}

/// User favourite channel entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Favourite {
    pub channel_id: String,
    pub added_at: i64,
    pub sort_order: i64,
}

/// Recently watched playback history entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaybackHistory {
    pub channel_id: String,
    pub channel_name: String,
    pub country_code: String,
    pub watched_at: i64,
    pub duration_secs: u64,
}

/// Metadata describing an upstream channel provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderMetadata {
    pub id: String,
    pub name: String,
    pub attribution: String,
    pub license: String,
    pub homepage: String,
    pub last_synced_at: Option<i64>,
    pub country_count: usize,
    pub channel_count: usize,
}

/// Cached availability status for a channel's stream.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StreamAvailability {
    Unknown,
    Online {
        checked_at: i64,
        latency_ms: Option<u32>,
    },
    Offline {
        checked_at: i64,
        reason: String,
    },
    GeoBlocked,
}

/// Hardware video decoding mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum HwDecMode {
    /// Automatic safe hardware decoding (`auto-safe` on libmpv).
    #[default]
    Auto,
    /// Prefer a specific hardware decoding backend with software fallback.
    Preferred(HwDecBackend),
    /// Allow copy-back hardware decoding or software fallback.
    SoftwareFallback,
    /// Force software decoding (`hwdec=no`).
    Disabled,
}

impl HwDecMode {
    pub fn mpv_hwdec_value(self) -> &'static str {
        match self {
            Self::Auto => "auto-safe",
            Self::Preferred(backend) => backend.mpv_name(),
            Self::SoftwareFallback => "auto-copy",
            Self::Disabled => "no",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic (Recommended)",
            Self::Preferred(HwDecBackend::D3d11va) => "D3D11VA (Windows)",
            Self::Preferred(HwDecBackend::Dxva2) => "DXVA2 (Windows Legacy)",
            Self::Preferred(HwDecBackend::Nvdec) => "NVIDIA NVDEC",
            Self::Preferred(HwDecBackend::Vaapi) => "VA-API (Linux AMD/Intel)",
            Self::Preferred(HwDecBackend::Vulkan) => "Vulkan Video",
            Self::Preferred(HwDecBackend::VideoToolbox) => "VideoToolbox (macOS)",
            Self::SoftwareFallback => "Auto Copy-Back / Software Fallback",
            Self::Disabled => "Disabled (Software Only)",
        }
    }
}

/// Supported hardware decoding backends.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum HwDecBackend {
    D3d11va,
    Dxva2,
    Nvdec,
    Vaapi,
    Vulkan,
    VideoToolbox,
}

impl HwDecBackend {
    pub fn mpv_name(self) -> &'static str {
        match self {
            Self::D3d11va => "d3d11va",
            Self::Dxva2 => "dxva2",
            Self::Nvdec => "nvdec",
            Self::Vaapi => "vaapi",
            Self::Vulkan => "vulkan",
            Self::VideoToolbox => "videotoolbox",
        }
    }

    pub fn platform_backends() -> &'static [HwDecBackend] {
        #[cfg(target_os = "windows")]
        {
            &[
                HwDecBackend::D3d11va,
                HwDecBackend::Dxva2,
                HwDecBackend::Nvdec,
                HwDecBackend::Vulkan,
            ]
        }
        #[cfg(target_os = "linux")]
        {
            &[
                HwDecBackend::Vaapi,
                HwDecBackend::Nvdec,
                HwDecBackend::Vulkan,
            ]
        }
        #[cfg(target_os = "macos")]
        {
            &[HwDecBackend::VideoToolbox, HwDecBackend::Vulkan]
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        {
            &[HwDecBackend::Vulkan]
        }
    }
}

/// Aspect ratio override modes for playback.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AspectRatioMode {
    #[default]
    Auto,
    Ratio16x9,
    Ratio4x3,
    Ratio21x9,
    Fill,
}

impl AspectRatioMode {
    pub fn mpv_override(self) -> &'static str {
        match self {
            Self::Auto => "-1",
            Self::Ratio16x9 => "16:9",
            Self::Ratio4x3 => "4:3",
            Self::Ratio21x9 => "21:9",
            Self::Fill => "-1",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Ratio16x9 => "16:9",
            Self::Ratio4x3 => "4:3",
            Self::Ratio21x9 => "21:9",
            Self::Fill => "Fill / Crop",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Ratio16x9,
            Self::Ratio16x9 => Self::Ratio4x3,
            Self::Ratio4x3 => Self::Ratio21x9,
            Self::Ratio21x9 => Self::Fill,
            Self::Fill => Self::Auto,
        }
    }
}

/// Country sorting options in the country browser.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum CountrySortMode {
    #[default]
    Alphabetical,
    RecentlySelected,
    ChannelCountDesc,
}

/// Persisted application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_country: Option<String>,
    pub last_country: Option<String>,
    pub ui_scale: f32,
    pub sidebar_width_ratio: f32,
    pub hwdec_mode: HwDecMode,
    pub volume: f64,
    pub muted: bool,
    pub overlay_timeout_secs: f32,
    pub country_sort: CountrySortMode,
    pub prefer_direct_streams: bool,
    pub gamepad_deadzone: f32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_country: None,
            last_country: Some("US".to_string()),
            ui_scale: 1.0,
            sidebar_width_ratio: 0.30,
            hwdec_mode: HwDecMode::Auto,
            volume: 85.0,
            muted: false,
            overlay_timeout_secs: 4.0,
            country_sort: CountrySortMode::Alphabetical,
            prefer_direct_streams: true,
            gamepad_deadzone: 0.28,
        }
    }
}
