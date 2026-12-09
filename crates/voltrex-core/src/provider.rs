use crate::error::ProviderError;
use crate::models::{Channel, Country, ProviderMetadata, StreamSource, StreamSourceKind};
use serde::Deserialize;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Abstraction for channel providers (TV Garden, future M3U/IPTV-org providers, etc.).
///
/// Implementations are completely decoupled from the GUI layer.
pub trait ChannelProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn metadata(&self) -> ProviderMetadata;
    fn fetch_countries(&self) -> BoxFuture<'_, Result<Vec<Country>, ProviderError>>;
    fn fetch_channels_for_country(
        &self,
        country_code: &str,
    ) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>>;
    fn fetch_all_channels(&self) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>>;
    fn fetch_channels_by_category(
        &self,
        category: &str,
    ) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>>;

    /// Orders and resolves playable stream sources for a channel.
    fn resolve_stream_sources(&self, channel: &Channel, prefer_direct: bool) -> Vec<StreamSource> {
        let mut sources = channel.sources.clone();
        sources.sort_by_key(|s| {
            let direct_penalty = if prefer_direct && !s.kind.is_native_direct() {
                1000
            } else {
                0
            };
            direct_penalty + s.priority
        });
        sources
    }
}

/// Official TV Garden public dataset provider backed by `famelack/famelack-data` (MIT License).
pub struct TvGardenProvider {
    client: reqwest::Client,
    base_url: String,
}

impl TvGardenProvider {
    pub const PROVIDER_ID: &'static str = "tv-garden";
    pub const DEFAULT_BASE_URL: &'static str =
        "https://raw.githubusercontent.com/famelack/famelack-data/main/tv";

    pub fn new() -> Result<Self, ProviderError> {
        #[allow(unused_mut)]
        let mut builder = reqwest::Client::builder()
            .user_agent(concat!("VoltrexTV/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(90))
            .read_timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10));

        #[cfg(target_os = "android")]
        {
            let root_store = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            let tls_cfg = rustls::ClientConfig::builder()
                .with_root_certificates(root_store)
                .with_no_client_auth();
            builder = builder.use_preconfigured_tls(tls_cfg);
        }

        let client = builder.build()?;
        Ok(Self {
            client,
            base_url: Self::DEFAULT_BASE_URL.to_string(),
        })
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, ProviderError> {
        let mut provider = Self::new()?;
        provider.base_url = base_url.into().trim_end_matches('/').to_string();
        Ok(provider)
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<T, ProviderError> {
        let mut last_err: Option<reqwest::Error> = None;
        for attempt in 0..2 {
            match self.client.get(url).send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if !status.is_success() {
                        return Err(ProviderError::HttpStatus {
                            status: status.as_u16(),
                            url: url.to_string(),
                        });
                    }
                    match resp.text().await {
                        Ok(text) => return Ok(serde_json::from_str(&text)?),
                        Err(e)
                            if attempt == 0
                                && (e.is_timeout() || e.is_body() || e.is_decode()) =>
                        {
                            last_err = Some(e);
                        }
                        Err(e) => return Err(ProviderError::Network(e)),
                    }
                }
                Err(e)
                    if attempt == 0
                        && (e.is_timeout() || e.is_connect() || e.is_request()) =>
                {
                    last_err = Some(e);
                }
                Err(e) => return Err(ProviderError::Network(e)),
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        Err(ProviderError::Network(last_err.expect("retry loop always sets last_err")))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCountryMeta {
    country: String,
    #[serde(default)]
    capital: Option<String>,
    #[serde(default)]
    time_zone: Option<String>,
    #[serde(default)]
    has_channels: bool,
    #[serde(default)]
    channel_count: u32,
}

#[derive(Debug, Deserialize, Default)]
struct RawSources {
    #[serde(default)]
    streams: Vec<String>,
    #[serde(default)]
    youtube: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawChannel {
    nanoid: String,
    name: String,
    #[serde(default)]
    sources: RawSources,
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    logo: Option<String>,
    #[serde(default)]
    country: String,
    #[serde(default)]
    is_geo_blocked: bool,
}

fn normalize_channel(raw: RawChannel, fallback_country: Option<&str>) -> Channel {
    let mut sources = Vec::new();
    let mut priority = 0u16;

    for url in raw.sources.streams {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            continue;
        }
        let kind = StreamSourceKind::infer(trimmed, false);
        sources.push(StreamSource {
            url: trimmed.to_string(),
            kind,
            priority,
            label: format!("{} #{}", kind.label(), priority + 1),
        });
        priority = priority.saturating_add(1);
    }

    for url in raw.sources.youtube {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            continue;
        }
        let kind = StreamSourceKind::YouTubeEmbed;
        sources.push(StreamSource {
            url: trimmed.to_string(),
            kind,
            priority: 500 + priority,
            label: format!("YouTube Embed #{}", priority + 1),
        });
        priority = priority.saturating_add(1);
    }

    let country_code = if raw.country.trim().is_empty() {
        fallback_country.unwrap_or("XX").to_ascii_uppercase()
    } else {
        raw.country.trim().to_ascii_uppercase()
    };

    Channel {
        id: raw.nanoid,
        name: raw.name.trim().to_string(),
        country_code,
        languages: raw.languages,
        categories: raw.categories,
        logo_url: raw.logo.filter(|l| !l.trim().is_empty()),
        sources,
        is_geo_blocked: raw.is_geo_blocked,
        provider_id: TvGardenProvider::PROVIDER_ID.to_string(),
    }
}

impl ChannelProvider for TvGardenProvider {
    fn id(&self) -> &'static str {
        Self::PROVIDER_ID
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            id: Self::PROVIDER_ID.to_string(),
            name: "TV Garden".to_string(),
            attribution: "TV Garden / Famelack Data".to_string(),
            license: "MIT License (Famelack LLC)".to_string(),
            homepage: "https://tv.garden/".to_string(),
            last_synced_at: None,
            country_count: 0,
            channel_count: 0,
        }
    }

    fn fetch_countries(&self) -> BoxFuture<'_, Result<Vec<Country>, ProviderError>> {
        Box::pin(async move {
            let url = format!("{}/countries_metadata.json", self.base_url);
            let map: HashMap<String, RawCountryMeta> = self.get_json(&url).await?;
            let mut countries: Vec<Country> = map
                .into_iter()
                .filter(|(_, meta)| meta.has_channels && meta.channel_count > 0)
                .map(|(code, meta)| {
                    let upper = code.trim().to_ascii_uppercase();
                    Country {
                        flag_emoji: Country::flag_from_code(&upper),
                        code: upper,
                        name: meta.country,
                        capital: meta.capital,
                        time_zone: meta.time_zone,
                        channel_count: meta.channel_count,
                        has_channels: meta.has_channels,
                        last_selected_at: None,
                    }
                })
                .collect();
            countries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(countries)
        })
    }

    fn fetch_channels_for_country(
        &self,
        country_code: &str,
    ) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>> {
        let code_lower = country_code.trim().to_ascii_lowercase();
        let code_upper = country_code.trim().to_ascii_uppercase();
        Box::pin(async move {
            let url = format!("{}/countries/{}.json", self.base_url, code_lower);
            let raw_channels: Vec<RawChannel> = match self.get_json(&url).await {
                Ok(v) => v,
                Err(ProviderError::HttpStatus { status: 404, .. }) => {
                    return Err(ProviderError::CountryNotFound(code_upper));
                }
                Err(e) => return Err(e),
            };
            let mut channels: Vec<Channel> = raw_channels
                .into_iter()
                .map(|raw| normalize_channel(raw, Some(&code_upper)))
                .collect();
            channels.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(channels)
        })
    }

    fn fetch_all_channels(&self) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>> {
        Box::pin(async move {
            let url = format!("{}/categories/all.json", self.base_url);
            let raw_channels: Vec<RawChannel> = self.get_json(&url).await?;
            let mut channels: Vec<Channel> = raw_channels
                .into_iter()
                .map(|raw| normalize_channel(raw, None))
                .collect();
            channels.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(channels)
        })
    }

    fn fetch_channels_by_category(
        &self,
        category: &str,
    ) -> BoxFuture<'_, Result<Vec<Channel>, ProviderError>> {
        let slug = category.trim().to_ascii_lowercase();
        Box::pin(async move {
            let url = format!("{}/categories/{}.json", self.base_url, slug);
            let raw_channels: Vec<RawChannel> = self.get_json(&url).await?;
            let mut channels: Vec<Channel> = raw_channels
                .into_iter()
                .map(|raw| {
                    let mut ch = normalize_channel(raw, None);
                    if ch.categories.is_empty() {
                        ch.categories.push(slug.clone());
                    }
                    ch
                })
                .collect();
            channels.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(channels)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_raw_tv_garden_channel() {
        let json = r#"{
            "nanoid": "8GtOpx9EPmjKvR",
            "name": "Hiru TV",
            "sources": {
                "streams": ["https://tv.hiruhost.com:1936/8012/8012/playlist.m3u8"],
                "youtube": ["https://www.youtube-nocookie.com/embed/12345"]
            },
            "languages": ["sin"],
            "country": "lk",
            "isGeoBlocked": true
        }"#;
        let raw: RawChannel = serde_json::from_str(json).expect("valid raw channel");
        let ch = normalize_channel(raw, None);
        assert_eq!(ch.id, "8GtOpx9EPmjKvR");
        assert_eq!(ch.country_code, "LK");
        assert_eq!(ch.sources.len(), 2);
        assert_eq!(ch.sources[0].kind, StreamSourceKind::Hls);
        assert!(ch.sources[0].kind.is_native_direct());
        assert_eq!(ch.sources[1].kind, StreamSourceKind::YouTubeEmbed);
        assert!(!ch.sources[1].kind.is_native_direct());
        assert!(ch.is_geo_blocked);
    }
}
