#![warn(missing_docs)]
//! Arachnea stream service facade and player resolvers.

/// Persisted common profiles and streaming-domain coordination.
pub mod profiles;

/// Stream-specific hooks and compatibility paths for Scrapyfy administration.
pub mod admin_composition;
/// Global ETag construction and decoding for aggregated responses.
pub mod stream_etag;
pub use stream_etag::{build_global_etag, decode_client_fragments};

/// Stable route facade with validated, atomic scraper reloads.
pub mod reloadable_stream_scraper;
/// Stream service implementations and player resolvers.
pub mod services;
/// Generic YAML-driven stream resolver facade.
pub mod stream_resolver;
/// Stream scraper facade and main entry point.
pub mod stream_scraper;
/// Compatibility path for Scrapyfy's typed encrypted source credentials store.
pub mod typed_service_credentials_store;

pub use reloadable_stream_scraper::ReloadableStreamScraper;
pub use stream_scraper::{StreamScraper, StreamScraperBuildOptions};
pub use typed_service_credentials_store::TypedServiceCredentialsStore;

#[cfg(test)]
#[path = "../tests/support/application.rs"]
mod test_support;

// Crate-owned application and generic facade contracts.

// Application

/// Fallback credentials encryption key; changing these bytes prevents decrypting data written with this key.
pub const DEFAULT_SERVER_CREDENTIALS_KEY: [u8; 32] = *b"hell_hibou-arachnea-key-20260422";

/// Relative configuration path in the writable application data directory.
pub const CONFIGURATION_PATH: &str = "data/config.json";

/// Default application loopback proxy port; zero requests an ephemeral port.
pub use arachnea_proxy::PROXY_LOOPBACK_DEFAULT_PORT as DEFAULT_LOOPBACK_PROXY_PORT;

/// Shared proxy configuration option names, retained for compatibility.
pub use arachnea_scrapyfy::{PROXY_ENABLED_KEY, PROXY_KEYS_KEY, PROXY_NETWORK_KEY, PROXY_PORT_KEY};

// Stream facade and generic resolver

/// Default group name used by the stream scraper crate.
pub const STREAM_SERVICE_GROUP_NAME: &str = "arachnea-stream";

/// Service groups replaced together by one Stream runtime generation.
pub(crate) const STREAM_RUNTIME_SERVICE_GROUPS: [&str; 5] = [
    STREAM_SERVICE_GROUP_NAME,
    STREAM_RESOLVER_GROUP_NAME,
    "arachnea-proxies",
    "arachnea-ip-countries",
    TRANSLATION_SERVICE_GROUP_NAME,
];

/// Stream operations exposed as capabilities by public service metadata.
/// Resolver recognition and provider/internal helper queries are excluded.
pub(crate) const STREAM_PUBLIC_QUERY_NAMES: [&str; 14] = [
    "service_stream_metadata",
    "load_home",
    "get_category",
    "get_section",
    "get_banners",
    "search",
    "get_entry",
    "get_recommendations",
    "get_season",
    "get_episode",
    "get_players",
    "resolve_stream",
    "list_lives",
    "get_live",
];

/// Persistence namespace containing administrator service activation overrides.
pub use arachnea_scrapyfy::SERVICES_STORE_NAME as STREAM_SERVICES_STORE_NAME;

/// Root directory, relative to the application data directory, of the SQLite
/// persistence stores.
pub const PERSISTENCE_DATA_ROOT: &str = "data";

/// Default path used by the services
pub const DEFAULT_SERVICES_CONFIG_PATH: &str = const_format::concatcp!(
    arachnea_scrapyfy::DEFAULT_SERVICES_DIRECTORY,
    "/",
    STREAM_SERVICE_GROUP_NAME,
    "/services.json"
);

/// Stream http proxy command identifier used by routing, persistence or provider requests.
pub(crate) const STREAM_HTTP_PROXY_COMMAND: &str = "proxy";

/// Stream drm license proxy command identifier used by routing, persistence or provider requests.
pub(crate) const STREAM_DRM_LICENSE_PROXY_COMMAND: &str = "get_drm_license";

/// Stream resolver max embed html bytes byte limit.
pub(crate) const STREAM_RESOLVER_MAX_EMBED_HTML_BYTES: usize = 1_048_576;

/// Group name used by the translation service configuration.
pub const TRANSLATION_SERVICE_GROUP_NAME: &str = "arachnea-translation";

/// Default path used by the translation services configuration.
pub const DEFAULT_TRANSLATION_SERVICE_CONFIG_PATH: &str = const_format::concatcp!(
    arachnea_scrapyfy::DEFAULT_SERVICES_DIRECTORY,
    "/",
    TRANSLATION_SERVICE_GROUP_NAME,
    "/services.json"
);

/// Group name used by the stream hoster configuration.
pub const STREAM_RESOLVER_GROUP_NAME: &str = "arachnea-stream-hoster";

/// Default path used by the stream resolver services configuration.
pub const STREAM_RESOLVER_CONFIG_PATH: &str = const_format::concatcp!(
    arachnea_scrapyfy::DEFAULT_SERVICES_DIRECTORY,
    "/",
    STREAM_RESOLVER_GROUP_NAME,
    "/services.json"
);

/// Name of the `resolve_stream` YAML query.
pub(crate) const STREAM_RESOLVER_RESOLVE_STREAM_QUERY_NAME: &str = "resolve_stream";

/// Name of the optional `can_resolve_url` YAML query.
pub(crate) const STREAM_RESOLVER_CAN_RESOLVE_URL_QUERY_NAME: &str = "can_resolve_url";

/// Name of the optional `can_resolve_html` YAML query.
pub(crate) const STREAM_RESOLVER_CAN_RESOLVE_HTML_QUERY_NAME: &str = "can_resolve_html";

/// Resolver identifier used by the flat YAML player descriptor.
pub const GENERIC_STREAM_RESOLVER_ID: &str = "stream-resolver";

/// Resolver identifier for a service-owned YAML `resolve_stream` query.
pub const SCRAPER_QUERY_STREAM_RESOLVER_ID: &str = "scraper-query";

/// Default first page used when a stream catalog request omits pagination.
pub(crate) const STREAM_DEFAULT_PAGE: usize = 1;

// Defaults shared by several service resolvers.

/// Alphanumeric character count of opaque in-memory DRM license proxy tokens.
pub(crate) const PLAYER_PROXY_TOKEN_LENGTH: usize = 32;

/// Default browser identity shared by resolvers without a provider-specific user-agent.
pub(crate) const PLAYER_DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:148.0) Gecko/20100101 Firefox/148.0";

/// Maximum diagnostic response preview length in Unicode characters across service resolvers.
pub(crate) const PLAYER_ERROR_BODY_PREVIEW_LENGTH: usize = 300;

// Test-only source-check contract and runner bounds.

/// Supported version of the independent source-check YAML schema.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_SCHEMA_VERSION: u32 = 1;
/// Maximum number of facade steps in one source contract.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_MAX_STEPS: usize = 32;
/// Default per-step deadline in seconds.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_STEP_TIMEOUT_SECONDS: u64 = 60;
/// Maximum per-step deadline in seconds.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_MAX_STEP_TIMEOUT_SECONDS: u64 = 120;
/// Default per-source deadline in seconds.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_TIMEOUT_SECONDS: u64 = 300;
/// Maximum per-source deadline in seconds.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_MAX_TIMEOUT_SECONDS: u64 = 900;

/// Crate-relative location of independent source-check contracts.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_FIXTURES_DIRECTORY: &str = "tests/fixtures/services";

/// Maximum cache shutdown wait in seconds after a source-check operation ends.
#[cfg(test)]
pub(crate) const SOURCE_CHECK_CLEANUP_TIMEOUT_SECONDS: u64 = 5;

/// Runtime parameter controlling the administrator selection order.
pub const TRANSLATION_ORDER_PARAMETER: &str = "translation_selection_order";

/// Runtime parameter marking the preferred translation provider.
pub const TRANSLATION_PREFERRED_PARAMETER: &str = "translation_preferred";

/// Runtime parameter bounding concurrent provider requests.
pub const TRANSLATION_MAX_CONCURRENT_PARAMETER: &str = "translation_max_concurrent_requests";

/// Runtime parameter bounding provider units per quota window.
pub const TRANSLATION_MAX_UNITS_PER_WINDOW_PARAMETER: &str = "translation_max_units_per_window";

/// Runtime parameter declaring the quota window in seconds.
pub const TRANSLATION_BUDGET_WINDOW_SECONDS_PARAMETER: &str = "translation_budget_window_seconds";

/// Default selection order when a service does not declare one.
pub const DEFAULT_TRANSLATION_ORDER: u64 = 1_000;

/// Default maximum concurrent provider requests.
pub const DEFAULT_TRANSLATION_MAX_CONCURRENT_REQUESTS: usize = 1;

/// Default account quota window: 30 days.
pub const DEFAULT_TRANSLATION_BUDGET_WINDOW_SECONDS: u64 = 2_592_000;

// Account/profile persistence.

/// Physical store name for accounts and all profile data.
pub const PROFILES_STORE_NAME: &str = "profiles";
/// Initial version of persisted profile documents.
pub const PROFILE_DOCUMENT_VERSION: i64 = 1;

/// Maximum number of parent categories in a stored custom-home category reference.
pub(crate) const CUSTOM_HOME_MAX_CATEGORY_ANCESTORS: usize = 8;
/// Largest revision exactly representable by JavaScript/JSON clients.
pub const PROFILE_MAX_REVISION: i64 = 9_007_199_254_740_991;
/// Common onboarding scope stored without service-specific data.
pub const PROFILE_COMMON_SCOPE: &str = "common";
/// Streaming onboarding scope; initialized on first streaming use only.
pub const PROFILE_STREAM_SCOPE: &str = "arachnea-stream";

/// Public login minimum length in ASCII bytes.
pub const PUBLIC_LOGIN_MIN_LENGTH: usize = 3;
/// Public login maximum length in ASCII bytes.
pub const PUBLIC_LOGIN_MAX_LENGTH: usize = 64;
/// Public password minimum length in Unicode scalar values; the front shows a separate complexity indicator.
pub const PUBLIC_PASSWORD_MIN_LENGTH: usize = 4;
/// Public password maximum length in Unicode scalar values.
pub const PUBLIC_PASSWORD_MAX_LENGTH: usize = 128;
/// Public session idle expiration, 30 days in milliseconds.
pub const PUBLIC_SESSION_IDLE_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// Minimum interval between persisted session activity updates, in milliseconds.
const PUBLIC_SESSION_ACTIVITY_INTERVAL_MS: i64 = 60 * 60 * 1000;
/// Browser cookie lifetime in seconds. The server enforces the shorter idle deadline.
const PUBLIC_SESSION_COOKIE_MAX_AGE_SECONDS: i64 = 365 * 24 * 60 * 60;
/// Public session cookie name, separate from the administrator cookie.
pub const PUBLIC_SESSION_COOKIE: &str = "arachnea_public_session";

/// Payload-free native event invalidating public session views across webviews.
pub const PUBLIC_SESSION_CHANGED_EVENT: &str = "arachnea-public-session-changed";
/// OS credential service namespace prefix; changing it invalidates native resume.
pub const PUBLIC_NATIVE_VAULT_SERVICE_PREFIX: &str = "arachnea.public";
/// OS credential account containing the selected public account UUID.
pub const PUBLIC_NATIVE_VAULT_ACTIVE_ACCOUNT: &str = "active-account";

/// Default maximum number of common profiles per public account.
pub const DEFAULT_MAX_PROFILES_PER_USER: usize = 3;
/// Additional application configuration key for the live profile quota.
pub const MAX_PROFILES_PER_USER_KEY: &str = "max_profiles_per_user";

/// Supported common UI locales, aligned with the public locale index.
pub(crate) const PROFILE_UI_LANGUAGES: &[&str] = &["en", "fr"];
/// Common theme identities, aligned with the public theme catalogue.
pub(crate) const PROFILE_THEME_KEYS: &[&str] = &[
    "arachnea-blue",
    "purple-twitch",
    "rumble-green",
    "yellow-molotov",
    "orange-crunchy",
    "pink-odysee",
    "red-flix",
];
/// Maximum ordered audio combinations: one per catalogued language plus original.
pub(crate) const PROFILE_MAX_TRACK_PROFILES: usize = 184;
/// Supported Video.js subtitle appearance keys.
pub(crate) const PROFILE_TEXT_TRACK_KEYS: &[&str] = &[
    "backgroundColor",
    "backgroundOpacity",
    "color",
    "edgeStyle",
    "fontFamily",
    "fontPercent",
    "textOpacity",
    "windowColor",
    "windowOpacity",
];
