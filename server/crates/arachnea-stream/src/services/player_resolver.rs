use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use rand::{distr::Alphanumeric, Rng};
use rquest::header::{HeaderValue, CONTENT_TYPE};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use arachnea_core::persistence::CredentialsStore;
use arachnea_scrapyfy::{ScraperAgregator, ScraperQueryCollectionParameter};

/// Fallback public path of the generic DRM license proxy command.
const DEFAULT_DRM_LICENSE_PUBLIC_PATH: &str = "/api/get_drm_license";

/// Default stream-kind identifier for the generic player resolver.
const DEFAULT_STREAM_KIND: &str = "widevine-license-proxy";

/// Lifetime of generic DRM Today license proxy tokens.
const DRM_TODAY_TOKEN_TTL: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// Timeout for generic forwarded DRM license requests.
const PLAYER_LICENSE_REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

/// Process-wide cache of generic DRM Today license tokens.
static DRM_TODAY_TOKEN_CACHE: OnceLock<Mutex<HashMap<String, CachedDrmTodayLicenseToken>>> =
    OnceLock::new();

/// A single chapter entry within a resolved player stream.
#[derive(Serialize, serde::Deserialize)]
pub(crate) struct Chapter {
    /// Start time of the chapter in seconds.
    pub start: f64,
    /// End time of the chapter in seconds.
    pub end: f64,
    /// Display title of the chapter. When `None`, the frontend resolves a
    /// localized title from the chapter type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Type discriminator for the chapter (e.g. "chapter").
    #[serde(rename = "type")]
    pub chapter_type: String,
}

/// Sprite thumbnail metadata for video storyboards.
#[derive(Serialize, serde::Deserialize)]
pub(crate) struct SpriteThumbnail {
    /// The URL to the sprite thumbnail image.
    pub url: String,
    /// Optional width of each thumbnail in the sprite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Optional height of each thumbnail in the sprite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// The number of columns in the sprite image.
    pub columns: u32,
    /// The number of thumbnail rows in each sprite image.
    pub rows: u32,
    /// Optional index used for the first sprite image in a sequential URL template.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_page_index: Option<u32>,
    /// Optional zero-padding width applied to the substituted `{index}` value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index_padding: Option<u32>,
    /// Optional time interval between thumbnails in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval: Option<f64>,
}

/// A muted preview video sharing the main content's timestamp scale in seconds.
#[derive(Serialize, serde::Deserialize)]
pub(crate) struct VideoStoryboard {
    /// HTTP(S) URL of the seekable preview video, separate from playback variants.
    pub url: String,
    /// Optional frame width in pixels; the client infers omitted dimensions from the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// Optional frame height in pixels; the client preserves the file's aspect ratio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

/// Meaning of a provider-independent relative timeline intensity curve.
#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum TimelineHeatmapMetric {
    /// Relative intensity of repeated viewing within this content.
    Replay,
    /// Relative aggregate engagement within this content.
    Engagement,
    /// Relative editorial or computed importance within this content.
    Highlight,
}

/// One validated, half-open interval on the content timeline, measured in seconds.
#[derive(PartialEq, Serialize, serde::Deserialize)]
struct TimelineHeatmapSegment {
    /// Inclusive finite start time, greater than or equal to zero.
    start: f64,
    /// Exclusive finite end time, strictly greater than the start.
    end: f64,
    /// Finite intensity in the inclusive range zero to one.
    value: f64,
}

impl TimelineHeatmapSegment {
    /// Checks temporal bounds and normalized intensity without coercing source values.
    fn is_valid(&self) -> bool {
        self.start.is_finite()
            && self.end.is_finite()
            && self.value.is_finite()
            && self.start >= 0.0
            && self.end > self.start
            && (0.0..=1.0).contains(&self.value)
    }
}

/// Nonempty normalized curve shared by all variants of one content timeline.
///
/// Private fields ensure construction goes through validation. Segments are ordered,
/// contain no exact duplicates or overlaps, and retain source scores and gaps.
#[derive(Serialize)]
pub(crate) struct TimelineHeatmap {
    /// Semantic meaning of the normalized signal, independent of its provider.
    metric: TimelineHeatmapMetric,
    /// Validated intervals; source bounds are preserved even beyond media duration.
    segments: Vec<TimelineHeatmapSegment>,
}

impl TimelineHeatmap {
    /// Normalizes optional JSON metadata without affecting the playable sources.
    ///
    /// # Arguments
    /// * `value` - A curve object with a supported metric and numeric interval fields.
    ///
    /// # Returns
    /// A sorted, deduplicated curve after invalid segments are discarded, or `None`
    /// for unsupported metrics, malformed containers, empty curves or remaining overlaps.
    pub(crate) fn from_value(value: Value) -> Option<Self> {
        let metric = serde_json::from_value(value.get("metric")?.clone()).ok()?;
        let mut segments: Vec<TimelineHeatmapSegment> = value
            .get("segments")?
            .as_array()?
            .iter()
            .filter_map(|segment| serde_json::from_value(segment.clone()).ok())
            .filter(TimelineHeatmapSegment::is_valid)
            .collect();
        segments.sort_by(|left, right| {
            left.start
                .total_cmp(&right.start)
                .then(left.end.total_cmp(&right.end))
                .then(left.value.total_cmp(&right.value))
        });
        segments.dedup();
        if segments.is_empty() || segments.windows(2).any(|pair| pair[0].end > pair[1].start) {
            return None;
        }
        Some(Self { metric, segments })
    }
}

/// Deserializes optional curve metadata while isolating invalid auxiliary data.
///
/// # Arguments
/// * `deserializer` - Deserializer positioned at the optional heatmap field.
///
/// # Errors
/// Returns an error only when the input cannot be represented as a JSON value.
fn deserialize_timeline_heatmap<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<TimelineHeatmap>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    <Value as serde::Deserialize>::deserialize(deserializer).map(TimelineHeatmap::from_value)
}

/// Link metadata for one resolved player image.
#[derive(Serialize, serde::Deserialize)]
pub(crate) struct ResolvedPlayerImageTitle {
    /// URL of the image resource.
    pub link: String,
}

/// External subtitle track exposed by a resolved player stream.
#[derive(Serialize, serde::Deserialize)]
pub(crate) struct ResolvedPlayerSubtitle {
    /// Language code declared by the source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Human-readable track label displayed by the player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Browser-readable WebVTT URL.
    pub link: String,
    /// Whether the track was generated or translated automatically.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_translate: Option<bool>,
}

/// Playback stream resolved by a source-specific player resolver.
#[derive(Default, Serialize)]
pub(crate) struct ResolvedPlayerStream {
    /// Display title extracted from the player page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Optional title image metadata extracted from the player page.
    #[serde(rename = "image/title", skip_serializing_if = "Option::is_none")]
    pub image_title: Option<ResolvedPlayerImageTitle>,
    /// Video alternatives and shared metadata serialized at the response root.
    #[serde(flatten)]
    pub stream: PlayerStream,
}

/// Interchangeable video sources sharing one content timeline.
#[derive(Default, Serialize, serde::Deserialize)]
pub(crate) struct PlayerStream {
    /// Ordered technical alternatives; sources have no public identifier.
    pub streams: Vec<ResolvedStreamSource>,
    /// Optional WebVTT URL used for storyboard preview thumbnails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storyboard_vtt_url: Option<String>,
    /// Optional sprite storyboard metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storyboard: Option<SpriteThumbnail>,
    /// Optional seekable video preview used when no image storyboard is available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storyboard_video: Option<VideoStoryboard>,
    /// Optional ordered list of chapters extracted from the player metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapters: Option<Vec<Chapter>>,
    /// Optional validated relative intensity curve shared by all variants.
    #[serde(
        default,
        deserialize_with = "deserialize_timeline_heatmap",
        skip_serializing_if = "Option::is_none"
    )]
    pub timeline_heatmap: Option<TimelineHeatmap>,
    /// Optional external subtitle tracks associated with the resolved stream.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<ResolvedPlayerSubtitle>,
}

/// One independently loadable video variant, including its transport and DRM context.
#[derive(Default, Serialize, serde::Deserialize)]
pub(crate) struct ResolvedStreamSource {
    /// Browser-consumable video URL or manifest URL.
    pub url: String,
    /// Canonical content type: hls, dash, mp4, webm or ogg.
    #[serde(rename = "type")]
    pub source_type: String,
    /// Optional quality supplied by the source, such as SD, HD or 1080p.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Optional language of this variant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Headers embedded in this source's proxy URL; never exposed to clients.
    #[serde(default, skip_serializing)]
    pub stream_headers: HashMap<String, String>,
    /// Same-origin DRM license URL for this variant only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
    /// Headers required by this variant's license endpoint.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub license_headers: HashMap<String, String>,
}

/// Binary response returned by a resolver-owned stream proxy.
pub(crate) struct ProxiedStreamResponse {
    /// Response body forwarded to the media player.
    pub body: Vec<u8>,
    /// MIME type returned to the caller.
    pub content_type: String,
    /// Additional response headers.
    pub headers: HashMap<String, String>,
}

/// Browser-facing stream endpoints available to source-specific resolvers.
#[derive(Clone)]
pub(crate) struct PlayerResolverEndpoints {
    /// Public path for the generic HTTP proxy stream command.
    pub http_proxy_public_path: Option<String>,
    /// Public path for DRM license proxy requests.
    pub drm_license_public_path: String,
}

impl Default for PlayerResolverEndpoints {
    fn default() -> Self {
        Self {
            http_proxy_public_path: None,
            drm_license_public_path: DEFAULT_DRM_LICENSE_PUBLIC_PATH.to_string(),
        }
    }
}

impl PlayerResolverEndpoints {
    /// Builds the public URL for one source-owned DRM license token.
    ///
    /// # Arguments
    /// * `service_id` - Source identifier inserted as a path segment.
    /// * `token_id` - License token inserted as the final path segment.
    ///
    /// # Returns
    /// The public license proxy URL with surrounding slashes trimmed from both
    /// identifiers.
    pub fn drm_license_url(&self, service_id: &str, token_id: &str) -> String {
        format!(
            "{}/{}/{}",
            self.drm_license_public_path.trim_end_matches('/'),
            service_id.trim_matches('/'),
            token_id.trim_matches('/')
        )
    }
}

/// Borrowed YAML descriptor inputs for one protected playback request.
pub(crate) struct PlayerStreamRequest<'a> {
    /// Resolver identifier selected by the YAML descriptor.
    pub resolver: &'a str,
    /// Source-specific video, channel or content identifier.
    pub target: &'a str,
    /// Collection parameters defined by the descriptor.
    pub service_parameters: &'a [ScraperQueryCollectionParameter],
    /// Countries selected for outbound routing.
    pub proxy_countries: &'a [String],
}

/// Common contract implemented by source-specific protected playback resolvers.
#[async_trait]
pub(crate) trait PlayerStreamResolver: Send + Sync {
    /// Stable service/source identifier used by YAML and stream routing.
    fn source_id(&self) -> &'static str;

    /// Globally unique resolver identifiers handled by this implementation.
    fn resolver_ids(&self) -> &'static [&'static str];

    /// Resolves one YAML player descriptor into a playable stream.
    ///
    /// # Arguments
    /// * `scraper_agregator` - Aggregator used to create HTTP clients.
    /// * `credentials_store` - Store providing source-specific credentials.
    /// * `request` - Borrowed resolver identifier, target, descriptor parameters and routing countries.
    /// * `endpoints` - Public endpoint settings used to build proxy URLs.
    ///
    /// # Errors
    /// Returns an error when the resolver is unsupported or playback
    /// negotiation fails.
    ///
    /// # Returns
    /// The resolved player stream.
    async fn get_stream(
        &self,
        scraper_agregator: &ScraperAgregator,
        credentials_store: &dyn CredentialsStore,
        request: PlayerStreamRequest<'_>,
        endpoints: &PlayerResolverEndpoints,
    ) -> Result<ResolvedPlayerStream>;

    /// Handles a follow-up binary stream request owned by this resolver.
    ///
    /// # Arguments
    /// * `scraper_agregator` - Aggregator available to resolver-specific proxy
    ///   implementations.
    /// * `stream_token` - Public token identifying the cached stream request.
    /// * `body` - Raw request body forwarded to the upstream service.
    ///
    /// # Errors
    /// Returns an error when the token is missing, expired or unsupported, or
    /// when the upstream request fails.
    ///
    /// # Returns
    /// The framed response returned to the player.
    async fn get_drm_license(
        &self,
        scraper_agregator: &ScraperAgregator,
        stream_token: &str,
        body: &[u8],
    ) -> Result<ProxiedStreamResponse>;
}

/// Cached generic DRM Today license token with its expiry instant.
#[derive(Clone)]
struct CachedDrmTodayLicenseToken {
    token: DrmTodayLicenseToken,
    expires_at: Instant,
}

/// Generic DRM Today license request data stored behind a public token.
#[derive(Clone)]
struct DrmTodayLicenseToken {
    auth_token: String,
    stream_kind: String,
    license_url: String,
    customer_name: Option<String>,
}

/// Normalizes a resolver stream kind to the default supported DRM proxy kind.
///
/// # Arguments
/// * `stream_kind` - Optional caller-selected stream kind.
///
/// # Returns
/// The trimmed non-empty stream kind, or `DEFAULT_STREAM_KIND` when absent or
/// blank.
pub(crate) fn normalize_stream_kind(stream_kind: Option<String>) -> String {
    stream_kind
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_STREAM_KIND.to_string())
}

/// Stores a DRM Today token and returns the same-origin proxy URL exposed to the frontend.
///
/// # Arguments
/// * `endpoints` - Public endpoint settings used to build the proxy URL.
/// * `service_id` - Source identifier inserted into the proxy URL.
/// * `auth_token` - DRM Today authentication token.
/// * `stream_kind` - Stream kind validated when the token is used.
/// * `license_url` - Upstream Widevine license URL.
/// * `customer_name` - Optional DRM Today customer identifier.
///
/// # Returns
/// The public license proxy URL containing the generated token.
pub(crate) fn save_drm_today_license_proxy_url(
    endpoints: &PlayerResolverEndpoints,
    service_id: &str,
    auth_token: &str,
    stream_kind: &str,
    license_url: &str,
    customer_name: Option<&str>,
) -> String {
    let token_id = save_drm_today_license_token(
        auth_token,
        stream_kind,
        license_url,
        customer_name.map(str::to_string),
    );

    endpoints.drm_license_url(service_id, &token_id)
}

/// Proxies one Widevine challenge to DRM Today using the cached source token.
///
/// # Arguments
/// * `token_id` - Public token identifying the cached license request.
/// * `challenge_body` - Raw Widevine challenge bytes.
///
/// # Errors
/// Returns an error when the token is empty, expired or unsupported, or when
/// the upstream license request fails.
///
/// # Returns
/// The normalized upstream license response.
pub(crate) async fn proxy_drm_today_license_request(
    token_id: &str,
    challenge_body: &[u8],
) -> Result<ProxiedStreamResponse> {
    let normalized_token_id = token_id.trim();
    if normalized_token_id.is_empty() {
        bail!("Missing DRM Today license token identifier.");
    }

    let cached_token = load_cached_drm_today_license_token(normalized_token_id)
        .context("Expired or missing DRM Today stream token.")?;

    match cached_token.stream_kind.as_str() {
        DEFAULT_STREAM_KIND => proxy_license_request(&cached_token, challenge_body).await,
        stream_kind => bail!("Unsupported DRM Today stream kind `{}`.", stream_kind),
    }
}

/// Stores a DRM Today license request under a newly generated public token.
///
/// # Arguments
/// * `auth_token` - DRM Today authentication token.
/// * `stream_kind` - Stream kind validated when the token is used.
/// * `license_url` - Upstream Widevine license URL.
/// * `customer_name` - Optional DRM Today customer identifier.
///
/// # Returns
/// The generated token. The entry is not stored when the cache mutex is
/// poisoned.
fn save_drm_today_license_token(
    auth_token: &str,
    stream_kind: &str,
    license_url: &str,
    customer_name: Option<String>,
) -> String {
    let cache = DRM_TODAY_TOKEN_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let token_id: String = rand::rng()
        .sample_iter(&Alphanumeric)
        .take(crate::PLAYER_PROXY_TOKEN_LENGTH)
        .map(char::from)
        .collect();

    let Ok(mut cache_guard) = cache.lock() else {
        return token_id;
    };

    let now = Instant::now();
    cache_guard.retain(|_, entry| entry.expires_at > now);
    cache_guard.insert(
        token_id.clone(),
        CachedDrmTodayLicenseToken {
            token: DrmTodayLicenseToken {
                auth_token: auth_token.to_string(),
                stream_kind: stream_kind.to_string(),
                license_url: license_url.to_string(),
                customer_name,
            },
            expires_at: now + DRM_TODAY_TOKEN_TTL,
        },
    );

    token_id
}

/// Loads a non-expired DRM Today token, pruning expired entries.
///
/// # Arguments
/// * `token_id` - Public token used as the cache key.
///
/// # Returns
/// The cached license request, or `None` when absent, expired, or the cache
/// mutex is poisoned.
fn load_cached_drm_today_license_token(token_id: &str) -> Option<DrmTodayLicenseToken> {
    let cache = DRM_TODAY_TOKEN_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let Ok(mut cache_guard) = cache.lock() else {
        return None;
    };

    let now = Instant::now();
    cache_guard.retain(|_, entry| entry.expires_at > now);
    cache_guard.get(token_id).map(|entry| entry.token.clone())
}

/// Sends a Widevine challenge to the cached DRM Today license endpoint.
///
/// # Arguments
/// * `token` - Cached authentication and routing data.
/// * `challenge_body` - Raw Widevine challenge bytes.
///
/// # Errors
/// Returns an error when the token data is incomplete, the client cannot be
/// built, the upstream request fails, or the response is unsuccessful or
/// invalid.
///
/// # Returns
/// The normalized license bytes with a binary content type and `no-store`
/// cache policy.
async fn proxy_license_request(
    token: &DrmTodayLicenseToken,
    challenge_body: &[u8],
) -> Result<ProxiedStreamResponse> {
    let normalized_upfront_token = token.auth_token.trim();
    if normalized_upfront_token.is_empty() {
        bail!("Missing DRM Today auth token.");
    }

    let normalized_license_url = token.license_url.trim();
    if normalized_license_url.is_empty() {
        bail!("Missing DRM Today license URL.");
    }

    let mut request = rquest::Client::builder()
        .user_agent(crate::PLAYER_DEFAULT_USER_AGENT)
        .timeout(PLAYER_LICENSE_REQUEST_TIMEOUT)
        .build()
        .context("Failed to build the DRM Today license proxy client.")?
        .post(normalized_license_url)
        .header("x-dt-auth-token", normalized_upfront_token)
        .header(
            CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        );

    if let Some(customer_name) = token
        .customer_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        request = request.header("x-customer-name", customer_name);
    }

    let response = request
        .body(challenge_body.to_vec())
        .send()
        .await
        .context("Failed to call the DRM Today Widevine license server.")?;

    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string())
        .unwrap_or_else(|| "application/octet-stream".to_string());

    let body = response
        .bytes()
        .await
        .context("Failed to read the DRM Today Widevine license response.")?
        .to_vec();

    if !status.is_success() {
        let details = String::from_utf8(body)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("HTTP {}", status));
        bail!("DRM Today Widevine license request failed: {}", details);
    }

    let body = normalize_license_response(body, &content_type)?;

    Ok(ProxiedStreamResponse {
        body,
        content_type: "application/octet-stream".to_string(),
        headers: HashMap::from([("cache-control".to_string(), "no-store".to_string())]),
    })
}

/// Normalizes a DRM Today response into raw license bytes.
///
/// # Arguments
/// * `body` - Raw upstream response body.
/// * `content_type` - Upstream response content type.
///
/// # Errors
/// Returns an error when a JSON-wrapped license is invalid.
///
/// # Returns
/// The decoded license when the response wraps one in JSON, otherwise the
/// original body.
fn normalize_license_response(body: Vec<u8>, content_type: &str) -> Result<Vec<u8>> {
    if let Some(decoded_license) = try_extract_wrapped_license(&body, content_type)? {
        return Ok(decoded_license);
    }

    Ok(body)
}

/// Extracts and base64-decodes a license wrapped in a JSON response.
///
/// # Arguments
/// * `body` - Raw upstream response body.
/// * `content_type` - Upstream response content type.
///
/// # Errors
/// Returns an error when the body looks like JSON but is invalid, lacks a
/// usable `license` field, or contains invalid base64.
///
/// # Returns
/// The decoded license for a wrapped response, or `None` when the body is not
/// UTF-8, is blank, or is not JSON-shaped.
fn try_extract_wrapped_license(body: &[u8], content_type: &str) -> Result<Option<Vec<u8>>> {
    let body_as_text = match std::str::from_utf8(body) {
        Ok(value) => value.trim(),
        Err(_) => return Ok(None),
    };

    if body_as_text.is_empty() {
        return Ok(None);
    }

    let looks_like_json = content_type.contains("json")
        || body_as_text.starts_with('{')
        || body_as_text.starts_with('[');
    if !looks_like_json {
        return Ok(None);
    }

    let payload: Value = serde_json::from_str(body_as_text)
        .context("Invalid JSON returned by the DRM Today Widevine license server.")?;

    let Some(encoded_license) = payload
        .get("license")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        bail!(
            "DRM Today Widevine server returned JSON without a usable `license` field: {}",
            body_as_text
        );
    };

    let decoded_license = BASE64_STANDARD
        .decode(encoded_license)
        .context("Invalid base64 license returned by the DRM Today Widevine server.")?;

    Ok(Some(decoded_license))
}
