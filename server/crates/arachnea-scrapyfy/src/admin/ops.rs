//! Request handlers of the administration API.
//!
//! Every operation returns an [`AdminReply`] carrying an explicit status code
//! and response headers, or an [`AdminError`] with a stable `{code,message}`
//! error shape. Access control is applied per operation in this module.

use anyhow::Result;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::sync::Arc;

use arachnea_core::application;
use arachnea_core::controler::{
    options::{ApplicationMode, CoreApplicationOptions, ServerNetworkMode, SettingSource},
    ControlerService, RequestControlerContext,
};
use arachnea_core::persistence::{credentials_store::StoredCredentials, TypedEntityStore};

use super::auth::{
    cleared_session_cookie, constant_time_eq, hash_admin_password, session_cookie,
    session_token_from_cookie, verify_admin_password,
};
use super::dto::*;
use super::register_admin_operation;
use super::{AdminRuntimeAdapter, AdminServiceGroupConfig, AdminState, AdminStateBuild};
use crate::scrapyfy::{
    ScraperAdminSettings, ScraperAgregator, ScraperServiceCatalogEntry, ScraperServiceCredentials,
    SourceServiceRecord, DEFAULT_CACHE_BLOCK_SIZE_KIB, DEFAULT_CACHE_MAX_DISK_KIB,
    DEFAULT_CACHE_MAX_MEMORY_KIB,
};

use crate::ADMIN_APPLY_SETTINGS_DELAY as APPLY_SETTINGS_DELAY;

/// Stable HTTP status error returned by administration operations.
#[derive(Debug)]
pub struct AdminError {
    /// HTTP status code to return.
    status: u16,
    /// Stable machine-readable error code.
    code: &'static str,
    /// Human-readable error message.
    message: String,
}

impl AdminError {
    /// Builds a `400 Bad Request` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: 400,
            code: "bad_request",
            message: message.into(),
        }
    }

    /// Builds a `401 Unauthorized` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: 401,
            code: "unauthorized",
            message: message.into(),
        }
    }

    /// Builds a `403 Forbidden` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self {
            status: 403,
            code: "forbidden",
            message: message.into(),
        }
    }

    /// Builds a `404 Not Found` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: 404,
            code: "not_found",
            message: message.into(),
        }
    }

    /// Builds a `405 Method Not Allowed` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn method_not_allowed(message: impl Into<String>) -> Self {
        Self {
            status: 405,
            code: "method_not_allowed",
            message: message.into(),
        }
    }

    /// Builds a `429 Too Many Requests` error.
    ///
    /// # Arguments
    ///
    /// * `message` - Technical error message returned with the corresponding administration status.
    pub fn rate_limited(message: impl Into<String>) -> Self {
        Self {
            status: 429,
            code: "rate_limited",
            message: message.into(),
        }
    }

    /// Returns the HTTP status code of this error.
    pub(crate) fn status(&self) -> u16 {
        self.status
    }

    /// Builds the JSON error body.
    pub(crate) fn value(&self) -> serde_json::Value {
        serde_json::json!({
            "error": {
                "code": self.code,
                "message": self.message,
            }
        })
    }
}

/// One success reply of an administration operation.
pub struct AdminReply {
    /// HTTP status code to return.
    pub(crate) status: u16,
    /// JSON payload to serialize.
    pub(crate) value: serde_json::Value,
    /// Additional response headers.
    pub(crate) headers: HashMap<String, String>,
}

impl AdminReply {
    /// Builds a `200 OK` reply from a serializable payload.
    ///
    /// # Arguments
    ///
    /// * `value` - Serialized JSON value returned in the successful administration reply.
    pub fn ok<T: Serialize>(value: &T) -> Self {
        Self {
            status: 200,
            value: serde_json::to_value(value).expect("admin responses must serialize"),
            headers: HashMap::new(),
        }
    }

    /// Builds a `200 OK` reply with custom response headers.
    ///
    /// # Arguments
    ///
    /// * `value` - Serialized JSON value returned in the successful administration reply.
    /// * `headers` - Additional response headers, including cookie or session metadata when needed.
    pub fn ok_with_headers<T: Serialize>(value: &T, headers: HashMap<String, String>) -> Self {
        Self {
            status: 200,
            value: serde_json::to_value(value).expect("admin responses must serialize"),
            headers,
        }
    }
}

/// Converts an `anyhow` error into a contextualized bad-request error.
///
/// # Arguments
///
/// * `error` - Underlying error wrapped with the administration operation status.
fn admin_err(error: anyhow::Error) -> AdminError {
    AdminError::bad_request(format!("{error:#}"))
}

/// Returns whether the caller is allowed to reach an administration operation.
///
/// Desktop clients are always authorized. In server mode, loopback clients are
/// authorized; any other caller must hold a valid session.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
pub(crate) async fn require_authorized(
    state: &AdminState,
    context: &RequestControlerContext,
) -> Result<(), AdminError> {
    match state.mode() {
        ApplicationMode::Desktop => Ok(()),
        ApplicationMode::Server => {
            let is_loopback = context
                .remote_addr()
                .map(|addr| addr.ip().is_loopback())
                .unwrap_or(false);
            if is_loopback {
                return Ok(());
            }
            if let Some(token) = session_token_from_cookie(context.get_header("cookie")) {
                if state.sessions().validate(&token) {
                    return Ok(());
                }
            }
            Err(AdminError::unauthorized(
                "Administrator authentication required.",
            ))
        }
    }
}

/// Validates the transport context of a write operation.
///
/// Writes must arrive over `POST` and, when a browser `Origin` or `Referer`
/// header is present, must originate from the same host as the `Host` header.
/// Requests without an origin header (CLI tooling) are accepted.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
pub(crate) fn verify_write(
    state: &AdminState,
    context: &RequestControlerContext,
) -> Result<(), AdminError> {
    if state.mode() == ApplicationMode::Desktop {
        return Ok(());
    }
    if let Some(method) = context.method() {
        if !method.eq_ignore_ascii_case("POST") {
            return Err(AdminError::method_not_allowed(
                "Administration writes require the POST method.",
            ));
        }
    }

    let origin = context
        .get_header("origin")
        .or_else(|| context.get_header("referer"));
    if let Some(origin) = origin {
        let host = context.get_header("host").map(str::to_string);
        if !origin_matches_host(origin, host.as_deref()) {
            return Err(AdminError::forbidden(
                "Cross-site administration requests are refused.",
            ));
        }
    }
    Ok(())
}

/// Returns whether the origin host matches the request `Host` header.
///
/// Ports equal to the scheme default (`80`/`443`) are treated as implicit.
///
/// # Arguments
///
/// * `origin` - Origin header value to compare with the request Host header.
/// * `host_header` - Host header value, including an optional port.
fn origin_matches_host(origin: &str, host_header: Option<&str>) -> bool {
    let Some(host) = host_header else {
        return true;
    };
    let Ok(url) = url::Url::parse(origin) else {
        return false;
    };
    let Some(origin_host) = url.host_str() else {
        return false;
    };
    let (host_only, host_port) = split_host(host);
    if !host_only.eq_ignore_ascii_case(origin_host) {
        return false;
    }
    match (host_port, url.port_or_known_default()) {
        (Some(actual), Some(expected)) => actual == expected,
        (None, None) => true,
        (Some(actual), None) => actual == 80 || actual == 443,
        (None, Some(expected)) => expected == 80 || expected == 443,
    }
}

/// Splits a `Host` header value into its host name and optional port.
///
/// # Arguments
///
/// * `host` - Host value split into hostname and optional port.
fn split_host(host: &str) -> (String, Option<u16>) {
    match host.rsplit_once(':') {
        Some((name, port)) => match port.parse::<u16>() {
            Ok(port) => (name.to_string(), Some(port)),
            Err(_) => (host.to_string(), None),
        },
        None => (host.to_string(), None),
    }
}

/// One source resolved against the declared service stores.
struct ResolvedSource {
    /// Service store (group) owning the source.
    service_store_id: String,
    /// Catalog entry of the source.
    entry: ScraperServiceCatalogEntry,
}

/// Resolves a source across the declared service stores.
///
/// When `service_store_id` is given, only that group is searched; otherwise
/// every group is searched in declaration order and an identifier present in
/// several groups is rejected with a bad request asking for qualification.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `service_store_id` - Service-store namespace used to distinguish identical source IDs across groups.
/// * `service_id` - Source identifier within the selected service store.
async fn resolve_source(
    state: &AdminState,
    service_store_id: Option<&str>,
    service_id: &str,
) -> Result<ResolvedSource, AdminError> {
    let mut found: Option<ResolvedSource> = None;
    let mut catalogs = super::catalog::CatalogGeneration::default();
    for group in state.groups() {
        if let Some(requested) = service_store_id {
            if group.service_store_id != requested {
                continue;
            }
        }
        let catalog = catalogs.load(group).map_err(admin_err)?;
        if let Some(entry) = catalog
            .entries
            .into_iter()
            .find(|entry| entry.source.id == service_id)
        {
            if found.is_some() {
                return Err(AdminError::bad_request(format!(
                    "Service identifier {service_id} exists in several service stores; \
                     specify service_store_id."
                )));
            }
            found = Some(ResolvedSource {
                service_store_id: group.service_store_id.clone(),
                entry,
            });
        }
    }
    found.ok_or_else(|| AdminError::not_found(format!("Unknown service {service_id}.")))
}

/// Builds the `status` operation reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `_input` - Unused input accepted for compatibility with the administration handler signature.
pub(crate) async fn op_status(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    _input: AdminEmptyRequest,
) -> Result<AdminReply, AdminError> {
    let peer_local = state.mode() == ApplicationMode::Desktop
        || context
            .remote_addr()
            .map(|addr| addr.ip().is_loopback())
            .unwrap_or(false);
    let authenticated = peer_local
        || session_token_from_cookie(context.get_header("cookie"))
            .map(|token| state.sessions().validate(&token))
            .unwrap_or(false);
    let password_configured = state
        .adapter()
        .persisted_settings()
        .map_err(admin_err)?
        .password_hash
        .is_some();

    let response = StatusResponse {
        mode: match state.mode() {
            ApplicationMode::Desktop => "desktop",
            ApplicationMode::Server => "server",
        }
        .to_string(),
        auth_required: state.mode() == ApplicationMode::Server && !peer_local,
        authenticated,
        password_configured,
        capabilities: StatusCapabilities {
            services: true,
            credentials: true,
            settings: state.mode() == ApplicationMode::Server,
            admin_password: true,
            reload: true,
        },
    };
    Ok(AdminReply::ok(&response))
}

/// Builds the `login` operation reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_login(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: LoginRequest,
) -> Result<AdminReply, AdminError> {
    if state.mode() == ApplicationMode::Desktop {
        // No authentication is required from a desktop client.
        return Ok(AdminReply::ok(&LoginResponse {
            authenticated: true,
        }));
    }

    let peer_ip: Option<IpAddr> = context.remote_addr().map(|addr| addr.ip());
    if let Some(ip) = peer_ip {
        if state.login_limiter().is_limited(ip) {
            return Err(AdminError::rate_limited(
                "Too many login attempts. Try again later.",
            ));
        }
    }

    let stored_hash = state
        .adapter()
        .persisted_settings()
        .map_err(admin_err)?
        .password_hash;
    let valid = if let Some(hash) = stored_hash.as_deref() {
        verify_admin_password(&input.password, hash)
    } else if let Some(temp) = state.temp_password() {
        constant_time_eq(&input.password, temp)
    } else {
        false
    };

    if !valid {
        if let Some(ip) = peer_ip {
            state.login_limiter().record_failure(ip);
        }
        return Err(AdminError::unauthorized("Invalid administrator password."));
    }
    if let Some(ip) = peer_ip {
        state.login_limiter().clear(ip);
    }

    let token = state.sessions().create();
    let mut headers = HashMap::new();
    headers.insert("Set-Cookie".to_string(), session_cookie(&token));
    Ok(AdminReply::ok_with_headers(
        &LoginResponse {
            authenticated: true,
        },
        headers,
    ))
}

/// Builds the `logout` operation reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `_input` - Unused input accepted for compatibility with the administration handler signature.
pub(crate) async fn op_logout(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    _input: AdminEmptyRequest,
) -> Result<AdminReply, AdminError> {
    if let Some(token) = session_token_from_cookie(context.get_header("cookie")) {
        state.sessions().remove(&token);
    }
    let mut headers = HashMap::new();
    headers.insert("Set-Cookie".to_string(), cleared_session_cookie());
    Ok(AdminReply::ok_with_headers(
        &LoginResponse {
            authenticated: false,
        },
        headers,
    ))
}

/// Selects the description for the requested language.
///
/// Prefers the requested language, then English, then French, then the first
/// available declaration.
///
/// # Arguments
///
/// * `descriptions` - Localized descriptions indexed by language code.
/// * `requested_lang` - Optional preferred language; fallback is English, French, then any available value.
fn localized_description(
    descriptions: &HashMap<String, String>,
    requested_lang: Option<&str>,
) -> Option<String> {
    let requested = requested_lang.and_then(|lang| descriptions.get(lang));
    requested
        .or_else(|| descriptions.get("en"))
        .or_else(|| descriptions.get("fr"))
        .or_else(|| descriptions.values().next())
        .cloned()
}

/// Masks a stored login, keeping the first character.
///
/// # Arguments
///
/// * `login` - Stored login whose first character is retained while masking the remainder.
fn mask_login(login: &str) -> String {
    let first = login.chars().next().unwrap_or('*');
    format!("{first}***")
}

/// Builds the `services` catalog reply across every declared service store.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_services(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: ServicesRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;

    let policy = state.activation_policy();
    let adapter = Arc::clone(state.adapter());
    let requested_lang = input.lang.as_deref();
    let mut service_stores = Vec::with_capacity(state.groups().len());

    let mut catalogs = super::catalog::CatalogGeneration::default();
    for group in state.groups() {
        let catalog = catalogs.load(group).map_err(admin_err)?;
        let mut services = Vec::with_capacity(catalog.entries.len());
        for entry in catalog.entries {
            let key = state.source_key(&group.service_store_id, &entry.source.id);
            let override_value = policy.override_for(&key).await.map_err(admin_err)?;
            let has_override = override_value.is_some();
            let enabled = override_value
                .map(|record| record.enabled)
                .unwrap_or(entry.source.default_enabled);
            let stored = adapter
                .stored_credentials(&group.service_store_id, &entry.source.id)
                .ok()
                .flatten();

            let key = state.source_key(&group.service_store_id, &entry.source.id);
            let overrides = crate::scrapyfy::service_parameters_store::load_parameter_values(
                state.service_parameters.as_ref(),
                &key,
            )
            .await
            .map_err(admin_err)?;
            let effective = parameters::effective_values(&entry, Some(&overrides));
            let configuration_error = effective.as_ref().err().map(|error| format!("{error:#}"));
            let logo = effective.ok().and_then(|values| {
                entry
                    .logo
                    .as_ref()
                    .map(|logo| {
                        crate::scrapyfy::query_helpers::replace_template_placeholders(logo, &values)
                            .0
                    })
                    .filter(|logo| !logo.contains('{'))
            });
            services.push(AdminServiceEntry {
                service_store_id: group.service_store_id.clone(),
                id: entry.source.id.clone(),
                title: entry.title.clone(),
                logo,
                metadata: entry.metadata.clone(),
                has_parameters: !entry.parameters.is_empty(),
                configuration_error,
                description: localized_description(&entry.description, requested_lang),
                credentials: entry.credentials.as_ref().map(|declared| CredentialInfo {
                    required: declared.required,
                    signup_url: declared.signup_url.clone(),
                    configured: stored.is_some(),
                    login_masked: stored.as_ref().map(|value| mask_login(&value.login)),
                }),
                default_enabled: entry.source.default_enabled,
                enabled,
                has_override,
                unavailable: false,
            });
        }

        let unavailable = catalog
            .failures
            .into_iter()
            .map(|failure| AdminUnavailableSource {
                id: failure.id,
                path: failure.path.display().to_string(),
                message: failure.message,
            })
            .collect::<Vec<_>>();

        service_stores.push(AdminServiceStore {
            service_store_id: group.service_store_id.clone(),
            services,
            unavailable,
        });
    }

    Ok(AdminReply::ok(&ServicesResponse { service_stores }))
}

/// Builds the `set-service-enabled` reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_set_service_enabled(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: SetServiceEnabledRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;
    verify_write(&state, &context)?;

    let resolved =
        resolve_source(&state, input.service_store_id.as_deref(), &input.service_id).await?;
    state
        .activation_policy()
        .set_enabled(
            &state.source_key(&resolved.service_store_id, &resolved.entry.source.id),
            input.enabled,
        )
        .await
        .map_err(admin_err)?;

    Ok(AdminReply::ok(&ServiceEnabledResponse {
        service_store_id: resolved.service_store_id,
        service_id: resolved.entry.source.id,
        enabled: Some(input.enabled),
        reload_required: true,
    }))
}

/// Builds the `reset-service-enabled` reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_reset_service_enabled(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: ResetServiceEnabledRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;
    verify_write(&state, &context)?;

    let resolved =
        resolve_source(&state, input.service_store_id.as_deref(), &input.service_id).await?;
    state
        .activation_policy()
        .clear_enabled(&state.source_key(&resolved.service_store_id, &resolved.entry.source.id))
        .await
        .map_err(admin_err)?;

    Ok(AdminReply::ok(&ServiceEnabledResponse {
        service_store_id: resolved.service_store_id,
        service_id: resolved.entry.source.id,
        enabled: Some(resolved.entry.source.default_enabled),
        reload_required: true,
    }))
}

/// Builds the `credentials` operation reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_credentials(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: CredentialsRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;

    let adapter = Arc::clone(state.adapter());
    let mut credentials = BTreeMap::new();
    let mut key_counts: HashMap<String, usize> = HashMap::new();
    let mut pairs: Vec<(
        String,
        String,
        Option<ScraperServiceCredentials>,
        Option<StoredCredentials>,
    )> = Vec::new();

    let mut catalogs = super::catalog::CatalogGeneration::default();
    for group in state.groups() {
        if let Some(requested_store) = input.service_store_id.as_deref() {
            if group.service_store_id != requested_store {
                continue;
            }
        }
        let catalog = catalogs.load(group).map_err(admin_err)?;
        for entry in catalog.entries {
            if let Some(requested) = input.service_id.as_deref() {
                if entry.source.id != requested {
                    continue;
                }
            }
            let stored = adapter
                .stored_credentials(&group.service_store_id, &entry.source.id)
                .ok()
                .flatten();
            key_counts
                .entry(entry.source.id.clone())
                .and_modify(|count| *count += 1)
                .or_insert(1);
            pairs.push((
                group.service_store_id.clone(),
                entry.source.id,
                entry.credentials,
                stored,
            ));
        }
    }

    if let Some(requested) = input.service_id.as_deref() {
        if pairs.is_empty() {
            return Err(AdminError::not_found(format!(
                "Unknown service {requested}."
            )));
        }
    }

    for (store, id, declared, stored) in pairs {
        let key = if key_counts.get(&id).copied().unwrap_or(1) > 1 {
            format!("{store}/{id}")
        } else {
            id.clone()
        };
        credentials.insert(
            key,
            CredentialInfo {
                required: declared.as_ref().map(|d| d.required).unwrap_or(false),
                signup_url: declared.and_then(|d| d.signup_url),
                configured: stored.is_some(),
                login_masked: stored.map(|value| mask_login(&value.login)),
            },
        );
    }

    Ok(AdminReply::ok(&CredentialsResponse { credentials }))
}

/// Builds the `set-credentials` reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_set_credentials(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: SetCredentialsRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;
    verify_write(&state, &context)?;

    let resolved =
        resolve_source(&state, input.service_store_id.as_deref(), &input.service_id).await?;
    if input.login.trim().is_empty() || input.password.trim().is_empty() {
        return Err(AdminError::bad_request(
            "Service login and password must not be empty.",
        ));
    }

    state
        .adapter()
        .set_stored_credentials(
            &resolved.service_store_id,
            &resolved.entry.source.id,
            StoredCredentials {
                login: input.login,
                password: input.password,
            },
        )
        .map_err(admin_err)?;

    Ok(AdminReply::ok(&ServiceEnabledResponse {
        service_store_id: resolved.service_store_id,
        service_id: resolved.entry.source.id,
        enabled: None,
        reload_required: false,
    }))
}

/// Builds the `clear-credentials` reply.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `input` - Deserialized input for the administration operation.
pub(crate) async fn op_clear_credentials(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    input: ClearCredentialsRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;
    verify_write(&state, &context)?;

    let resolved =
        resolve_source(&state, input.service_store_id.as_deref(), &input.service_id).await?;
    state
        .adapter()
        .clear_stored_credentials(&resolved.service_store_id, &resolved.entry.source.id)
        .map_err(admin_err)?;

    Ok(AdminReply::ok(&ServiceEnabledResponse {
        service_store_id: resolved.service_store_id,
        service_id: resolved.entry.source.id,
        enabled: None,
        reload_required: false,
    }))
}

/// Builds the `reload` reply.
///
/// Every declared group is validated before any application-specific runtime
/// hook runs. A failing group keeps its runtime untouched and is reported with
/// its identifier.
///
/// # Arguments
///
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `context` - Incoming controller context used for access checks and request metadata.
/// * `_input` - Unused input accepted for compatibility with the administration handler signature.
pub(crate) async fn op_reload(
    state: Arc<AdminState>,
    context: RequestControlerContext,
    _input: AdminEmptyRequest,
) -> Result<AdminReply, AdminError> {
    require_authorized(&state, &context).await?;
    verify_write(&state, &context)?;

    // Legacy flat view: report the first declared group so single-group
    // clients keep their contract.
    let summary = state.reload_coordinator().reload_all().await;
    let first = summary.primary();
    let response = ReloadResponse {
        applied: first.as_ref().map(|report| report.applied).unwrap_or(false),
        build_error: first.and_then(|report| report.build_error),
        groups: summary.groups,
    };

    Ok(AdminReply::ok(&response))
}

/// Registers every administration operation against the controller.
///
/// # Arguments
/// * `settings` - Effective runtime settings of the running server.
/// * `scraper_agregator` - Aggregator supplying the administrable service groups.
/// * `source_enabled` - Typed store holding source activation overrides.
/// * `adapter` - Application adapter for settings, credentials, and reloads.
/// * `cli_scraper` - Command-line-pinned scraper overrides; used to compute
///   effective values and to reject edits on pinned fields.
/// * `controler` - Controller receiving the `admin/*` routes.
///
/// # Errors
///
/// Returns an error when the administration state cannot be built.
pub fn register_admin_service(
    settings: CoreApplicationOptions,
    scraper_agregator: &ScraperAgregator,
    source_enabled: Arc<dyn TypedEntityStore<SourceServiceRecord>>,
    adapter: Arc<dyn AdminRuntimeAdapter>,
    cli_scraper: ScraperAdminSettings,
    controler: &mut dyn ControlerService,
) -> Result<AdminStateBuild> {
    let groups = scraper_agregator
        .query_services()
        .map(|service| AdminServiceGroupConfig {
            service_store_id: service.name.clone(),
            manifest_path: service.json_path.clone(),
            inventory_config: scraper_agregator.service_inventory_config(&service.name),
        })
        .collect();
    let state = AdminState::build(
        settings,
        groups,
        source_enabled,
        scraper_agregator.service_parameters(),
        adapter,
        cli_scraper,
    )?;

    register_admin_operation(controler, &state.state, "status", op_status);
    register_admin_operation(controler, &state.state, "login", op_login);
    register_admin_operation(controler, &state.state, "logout", op_logout);
    register_admin_operation(controler, &state.state, "services", op_services);
    register_admin_operation(
        controler,
        &state.state,
        "service-parameters",
        parameters::op_parameters,
    );
    register_admin_operation(
        controler,
        &state.state,
        "save-service-parameters",
        parameters::op_save_parameters,
    );
    register_admin_operation(
        controler,
        &state.state,
        "reset-service-parameters",
        parameters::op_reset_parameters,
    );
    register_admin_operation(
        controler,
        &state.state,
        "set-service-enabled",
        op_set_service_enabled,
    );
    register_admin_operation(
        controler,
        &state.state,
        "reset-service-enabled",
        op_reset_service_enabled,
    );
    register_admin_operation(controler, &state.state, "credentials", op_credentials);
    register_admin_operation(
        controler,
        &state.state,
        "set-credentials",
        op_set_credentials,
    );
    register_admin_operation(
        controler,
        &state.state,
        "clear-credentials",
        op_clear_credentials,
    );
    register_admin_operation(controler, &state.state, "settings", op_settings);
    register_admin_operation(
        controler,
        &state.state,
        "create-proxy-key",
        proxy::op_create_proxy_key,
    );
    register_admin_operation(
        controler,
        &state.state,
        "delete-proxy-key",
        proxy::op_delete_proxy_key,
    );
    register_admin_operation(
        controler,
        &state.state,
        "update-settings",
        op_update_settings,
    );
    register_admin_operation(
        controler,
        &state.state,
        "set-admin-password",
        op_set_admin_password,
    );
    register_admin_operation(controler, &state.state, "reload", op_reload);

    if let Some(password) = &state.temporary_password {
        println!("Temporary administrator password for remote administration: {password}");
    }

    Ok(state)
}

mod proxy;
mod settings;
use settings::*;

mod parameters;
