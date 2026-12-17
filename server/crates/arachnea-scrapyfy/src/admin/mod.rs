//! Administration service: state, access control, and route registration.
//!
//! The API is mounted under `api/admin/<operation>` over HTTP and exposed to
//! the desktop frontend through the Tauri invoke handler under the same
//! command names. Sources are addressed by the composite pair
//! `(service_store_id, service_id)`. The reusable [`crate::admin::ScrapyfyAdminRuntimeAdapter`]
//! owns shared configuration, credentials and proxy administration. Executables
//! supply paths, handles and narrow [`crate::admin::AdminApplicationRuntime`] reconstruction
//! hooks. Custom [`crate::admin::AdminRuntimeAdapter`] implementations remain supported.

pub mod auth;
/// Shared administrator configuration persistence.
pub mod configuration;
pub mod dto;
/// Generic composition with application-specific reconstruction hooks.
pub mod runtime;
pub use runtime::{AdminApplicationRuntime, ScrapyfyAdminRuntimeAdapter};
mod ops;
pub mod proxy;
/// Generic validation and reporting primitives for service-group reloads.
pub mod reload;

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use serde::de::DeserializeOwned;

use arachnea_core::controler::{
    deserialize_input,
    options::{ApplicationMode, CoreApplicationOptions, ServerNetworkMode, SettingSource},
    ControlerJsonInput, ControlerJsonOutput, ControlerService, JsonControlerFunction,
    RequestControlerContext,
};
use arachnea_core::crypt::generate_random_password;
use arachnea_core::persistence::TypedEntityStore;

use crate::scrapyfy::{
    PersistenceSourceEnabled, ScraperAdminSettings, SourceServiceKey, SourceServiceRecord,
};

use auth::{LoginRateLimiter, SessionStore};

pub use auth::ADMIN_SESSION_COOKIE;
pub use ops::{register_admin_service, AdminError, AdminReply};
pub use reload::{
    prepare_group_reload, ReloadCoordinator, ReloadGroupReport, ReloadSummary, RuntimeReloadReport,
    TrayReloadSummary, ValidatedReloadGroup,
};

use crate::ADMIN_TEMPORARY_PASSWORD_LENGTH as TEMPORARY_PASSWORD_LENGTH;

/// Report of a hot application attempt of the server settings.
#[derive(Clone, Debug)]
pub struct AdminServerSettingsReport {
    /// Whether the target settings are now active on the running server.
    pub applied: bool,
    /// Failure context when the settings could not be applied.
    pub apply_error: Option<String>,
    /// Effective port after the application attempt.
    pub server_port: u16,
    /// Effective network mode after the application attempt.
    pub network_mode: String,
    /// Effective entrypoint root after the application attempt.
    pub entrypoint_root: Option<String>,
}

/// Declaration of one administrable service store (group).
///
/// Group titles and descriptions are frontend locale data and intentionally
/// absent from this structure.
#[derive(Clone, Debug)]
pub struct AdminServiceGroupConfig {
    /// Technical identifier of the group, used as the persistence namespace
    /// qualifier (`service_store_id`).
    pub service_store_id: String,
    /// Services manifest path, relative to application resources when not
    /// absolute.
    pub manifest_path: String,
    /// Shared inventory discovery settings, including legacy branch replacements.
    pub inventory_config: Option<Arc<crate::ServiceInventoryConfig>>,
}

/// Plaintext credential pair exchanged with the adapter.
///
/// The reusable adapter encrypts each credential field before storing it in
/// generic source records; plaintext is only exchanged at the API boundary.
pub type PlaintextCredentials = arachnea_core::persistence::credentials_store::StoredCredentials;

/// Administration backend contract supporting both generic and custom adapters.
///
/// [`crate::admin::ScrapyfyAdminRuntimeAdapter`] implements the shared persistence, REST,
/// credentials and proxy policies. Executables normally provide only its
/// [`crate::admin::AdminApplicationRuntime`] hooks; existing custom implementations can retain
/// this contract without depending on a concrete application facade.
#[async_trait]
pub trait AdminRuntimeAdapter: Send + Sync {
    /// Identifies groups rebuilt together by one atomic application runtime replacement.
    ///
    /// # Arguments
    /// * `service_store_id` - Group requesting reconstruction.
    ///
    /// # Returns
    /// A shared application runtime identifier, or `None` to reload this group independently.
    fn shared_reload_scope(&self, _service_store_id: &str) -> Option<&'static str> {
        None
    }

    /// Publishes one replacement for all validated groups in a shared runtime scope.
    ///
    /// # Arguments
    /// * `groups` - Groups validated from the same reload request before any runtime hook runs.
    ///
    /// # Errors
    /// Returns reconstruction failures. Shared scopes must override this method to publish atomically.
    async fn rebuild_validated_groups(
        &self,
        groups: &[ValidatedReloadGroup],
    ) -> anyhow::Result<Option<RuntimeReloadReport>> {
        anyhow::ensure!(
            groups.len() == 1,
            "Shared runtime reload requires an atomic batch implementation"
        );
        self.rebuild_validated_group(&groups[0]).await
    }

    /// Returns proxy configuration when supported by the executable.
    fn proxy_settings(&self) -> anyhow::Result<Option<proxy::ProxySettingsResponse>> {
        Ok(None)
    }

    /// Validates proxy changes without mutating configuration or runtime.
    ///
    /// # Arguments
    /// * `input` - Partial requested proxy settings.
    ///
    /// # Errors
    /// Returns unsupported-operation or validation errors.
    fn validate_proxy_settings(&self, _input: &proxy::ProxySettingsUpdate) -> anyhow::Result<()> {
        anyhow::bail!("Proxy administration is unavailable.")
    }

    /// Validates and applies proxy changes, preserving unrelated configuration.
    ///
    /// # Arguments
    /// * `input` - Partial requested proxy settings.
    ///
    /// # Errors
    /// Returns errors for unsupported, invalid or unapplied changes.
    async fn update_proxy_settings(
        &self,
        _input: &proxy::ProxySettingsUpdate,
    ) -> anyhow::Result<()> {
        anyhow::bail!("Proxy administration is unavailable.")
    }

    /// Generates and persists one proxy key, returning its secret once.
    ///
    /// # Arguments
    /// * `label` - Administrator-supplied key label.
    ///
    /// # Errors
    /// Returns validation or persistence errors.
    async fn create_proxy_key(&self, _label: &str) -> anyhow::Result<proxy::CreatedProxyKey> {
        anyhow::bail!("Proxy administration is unavailable.")
    }

    /// Revokes a user key for future proxy authentications.
    ///
    /// # Arguments
    /// * `id` - Public key identifier.
    ///
    /// # Errors
    /// Returns errors for unknown identifiers or failed persistence.
    async fn delete_proxy_key(&self, _id: &str) -> anyhow::Result<()> {
        anyhow::bail!("Proxy administration is unavailable.")
    }

    /// Reads the persisted application settings.
    ///
    /// # Errors
    /// Returns an error when the persisted configuration cannot be read.
    fn persisted_settings(&self) -> anyhow::Result<CoreApplicationOptions>;

    /// Validates and persists the application settings.
    ///
    /// # Arguments
    ///
    /// * `settings` - Application or scraper settings supplied to the adapter for persistence or application.
    ///
    /// # Errors
    /// Returns an error when a value is invalid or the configuration cannot
    /// be written.
    fn save_persisted_settings(&self, settings: &CoreApplicationOptions) -> anyhow::Result<()>;

    /// Returns the settings the running REST server would apply right now, or
    /// `None` when hot application is unavailable (desktop mode or no REST
    /// handle).
    fn target_server_settings(&self) -> Option<CoreApplicationOptions>;

    /// Applies the target server settings to the running REST server.
    ///
    /// Blocking; only called in server mode when the target settings exist.
    fn apply_server_settings(&self) -> AdminServerSettingsReport;

    /// Returns the stored credentials of one namespaced source, if any.
    ///
    /// # Arguments
    ///
    /// * `service_store_id` - Service-store namespace used to distinguish identical source IDs across groups.
    /// * `service_id` - Source identifier within the selected service store.
    ///
    /// # Errors
    /// Returns an error when the credentials store cannot be read or the
    /// stored values cannot be decrypted.
    fn stored_credentials(
        &self,
        service_store_id: &str,
        service_id: &str,
    ) -> anyhow::Result<Option<PlaintextCredentials>>;

    /// Writes the credentials of one namespaced source.
    ///
    /// # Arguments
    ///
    /// * `service_store_id` - Service-store namespace used to distinguish identical source IDs across groups.
    /// * `service_id` - Source identifier within the selected service store.
    /// * `credentials` - Plaintext credentials passed to the application adapter for encrypted persistence.
    ///
    /// # Errors
    /// Returns an error when the credentials cannot be encrypted or persisted.
    fn set_stored_credentials(
        &self,
        service_store_id: &str,
        service_id: &str,
        credentials: PlaintextCredentials,
    ) -> anyhow::Result<()>;

    /// Removes the credentials of one namespaced source.
    ///
    /// # Arguments
    ///
    /// * `service_store_id` - Service-store namespace used to distinguish identical source IDs across groups.
    /// * `service_id` - Source identifier within the selected service store.
    ///
    /// # Errors
    /// Returns an error when the credentials store cannot be updated.
    fn clear_stored_credentials(
        &self,
        service_store_id: &str,
        service_id: &str,
    ) -> anyhow::Result<()>;

    /// Rebuilds the application-specific runtime of a validated service group.
    ///
    /// Scrapyfy only invokes this hook after validating the group manifest and
    /// synchronizing its activation defaults. Returns `Ok(None)` when the group
    /// has no application-specific runtime. The hook must never partially apply
    /// a failed rebuild.
    ///
    /// # Arguments
    ///
    /// * `group` - Validated service group to rebuild without partially applying a failed update.
    ///
    /// # Errors
    /// Returns an error for unexpected internal failures only.
    async fn rebuild_validated_group(
        &self,
        group: &ValidatedReloadGroup,
    ) -> anyhow::Result<Option<RuntimeReloadReport>>;

    /// Applies the effective scraper runtime overrides (current country and
    /// cache sizing) to the live runtime.
    ///
    /// Called after the overrides have been persisted. The hook applies the
    /// effective merged values (command line wins over persisted). It must
    /// never partially apply a failed update.
    ///
    /// # Arguments
    ///
    /// * `settings` - Application or scraper settings supplied to the adapter for persistence or application.
    ///
    /// # Errors
    /// Returns an error for unexpected internal failures only.
    async fn apply_scraper_settings(&self, settings: &ScraperAdminSettings) -> anyhow::Result<()>;
}

/// Shared administration state bound to the registered routes.
pub struct AdminState {
    /// Serializes configuration read/modify/write operations across admin routes.
    pub(crate) settings_write: tokio::sync::Mutex<()>,
    settings: RwLock<CoreApplicationOptions>,
    temp_password: Option<String>,
    sessions: SessionStore,
    login_limiter: LoginRateLimiter,
    source_enabled: Arc<dyn TypedEntityStore<SourceServiceRecord>>,
    service_parameters: Arc<dyn TypedEntityStore<crate::ServiceParametersRecord>>,
    groups: Vec<AdminServiceGroupConfig>,
    adapter: Arc<dyn AdminRuntimeAdapter>,
    reload_coordinator: Arc<ReloadCoordinator>,
    /// Command-line-pinned scraper overrides used to compute effective values.
    cli_scraper: ScraperAdminSettings,
}

/// Outcome of the administration state construction.
pub struct AdminStateBuild {
    /// Shared administration state.
    pub state: Arc<AdminState>,
    /// Shared coordinator used by both the administration endpoint and tray callbacks.
    pub reload_coordinator: Arc<ReloadCoordinator>,
    /// Newly generated temporary administrator password, when the server mode
    /// runs without a permanent password hash. It must be displayed once and
    /// never persisted.
    pub temporary_password: Option<String>,
}

impl AdminState {
    /// Creates the administration state shared by all admin operations.
    ///
    /// A temporary password is generated through the stateless core primitive
    /// when the server runs without a permanent hash; it is returned to the
    /// caller for one-time display instead of being printed from this crate.
    ///
    /// # Arguments
    ///
    /// * `settings` - Effective runtime settings of the running server.
    /// * `groups` - Declared service stores, in display order.
    /// * `source_enabled` - Typed store holding the `arachnea-services`
    ///   records, qualified by `(service_store_id, source_id)`.
    /// * `service_parameters` - Atomic per-service raw parameter overrides.
    /// * `adapter` - Application adapter for persisted settings, hot apply,
    ///   credentials, and runtime rebuilds.
    /// * `cli_scraper` - Command-line scraper overrides, which take precedence over persisted settings.
    ///
    /// # Errors
    /// Returns an error when the persisted settings cannot be read.
    pub fn build(
        settings: CoreApplicationOptions,
        groups: Vec<AdminServiceGroupConfig>,
        source_enabled: Arc<dyn TypedEntityStore<SourceServiceRecord>>,
        service_parameters: Arc<dyn TypedEntityStore<crate::ServiceParametersRecord>>,
        adapter: Arc<dyn AdminRuntimeAdapter>,
        cli_scraper: ScraperAdminSettings,
    ) -> anyhow::Result<AdminStateBuild> {
        let temporary_password = if settings.application_mode.unwrap_or_default()
            == ApplicationMode::Server
            && adapter.persisted_settings()?.password_hash.is_none()
        {
            Some(generate_random_password(TEMPORARY_PASSWORD_LENGTH))
        } else {
            None
        };
        let reload_coordinator = Arc::new(ReloadCoordinator::new(
            groups.clone(),
            Arc::clone(&source_enabled),
            Arc::clone(&adapter),
        ));
        let state = Arc::new(Self {
            settings_write: tokio::sync::Mutex::new(()),
            settings: RwLock::new(settings),
            temp_password: temporary_password.clone(),
            sessions: SessionStore::new(),
            login_limiter: LoginRateLimiter::new(),
            source_enabled,
            service_parameters,
            groups,
            adapter,
            reload_coordinator: Arc::clone(&reload_coordinator),
            cli_scraper,
        });
        Ok(AdminStateBuild {
            state,
            reload_coordinator,
            temporary_password,
        })
    }

    /// Returns the effective runtime settings.
    pub(crate) fn settings(&self) -> CoreApplicationOptions {
        self.settings
            .read()
            .expect("admin settings lock poisoned")
            .clone()
    }

    /// Returns the runtime mode.
    pub(crate) fn mode(&self) -> ApplicationMode {
        self.settings().application_mode.unwrap_or_default()
    }

    /// Returns the temporary administrator password, when one was generated.
    pub(crate) fn temp_password(&self) -> Option<&str> {
        self.temp_password.as_deref()
    }

    /// Returns the declared service stores, in display order.
    pub(crate) fn groups(&self) -> &[AdminServiceGroupConfig] {
        &self.groups
    }

    /// Returns the application runtime adapter.
    pub(crate) fn adapter(&self) -> &Arc<dyn AdminRuntimeAdapter> {
        &self.adapter
    }

    /// Returns the command-line-pinned scraper overrides.
    pub(crate) fn cli_scraper_settings(&self) -> &ScraperAdminSettings {
        &self.cli_scraper
    }

    /// Returns the shared reload coordinator used by every reload entry point.
    pub(crate) fn reload_coordinator(&self) -> &Arc<ReloadCoordinator> {
        &self.reload_coordinator
    }

    /// Updates the effective server settings after a hot application.
    ///
    /// Only the values that actually changed are updated, and their provenance
    /// becomes `Configuration`. Callers supply effective values after resolving
    /// command-line precedence; this method does not enforce pinning itself.
    ///
    /// # Arguments
    ///
    /// * `server_port` - Effective HTTP listening port displayed by the administration state.
    /// * `network_mode` - Effective network exposure mode of the running server.
    /// * `entrypoint_root` - Effective root path or entry-point prefix of the running controller.
    pub(crate) fn update_effective_server_settings(
        &self,
        server_port: u16,
        network_mode: ServerNetworkMode,
        entrypoint_root: Option<String>,
    ) {
        let mut settings = self.settings.write().expect("admin settings lock poisoned");
        if settings.server_port != Some(server_port) {
            settings.server_port = Some(server_port);
            settings.server_port_source = SettingSource::Configuration;
        }
        if settings.network_mode != Some(network_mode) {
            settings.network_mode = Some(network_mode);
            settings.network_mode_source = SettingSource::Configuration;
        }
        if settings.entrypoint_root != entrypoint_root {
            settings.entrypoint_root = entrypoint_root;
            settings.entrypoint_root_source = SettingSource::Configuration;
        }
    }

    /// Authorizes an application-owned admin operation using existing admin policy.
    ///
    /// # Arguments
    /// * `context` - Trusted controller request metadata.
    /// * `write` - Whether to also enforce administration write protections.
    ///
    /// # Errors
    /// Returns an authorization, method or origin rejection.
    pub async fn authorize_application_operation(
        &self,
        context: &RequestControlerContext,
        write: bool,
    ) -> Result<(), AdminError> {
        ops::require_authorized(self, context).await?;
        if write {
            ops::verify_write(self, context)?;
        }
        Ok(())
    }

    /// Returns the session store.
    pub(crate) fn sessions(&self) -> &SessionStore {
        &self.sessions
    }

    /// Returns the login rate limiter.
    pub(crate) fn login_limiter(&self) -> &LoginRateLimiter {
        &self.login_limiter
    }

    /// Builds the persistent activation policy over the services namespace.
    pub(crate) fn activation_policy(&self) -> PersistenceSourceEnabled {
        PersistenceSourceEnabled::with_typed_store(Arc::clone(&self.source_enabled))
    }

    /// Builds the composite identity of one source.
    ///
    /// # Arguments
    ///
    /// * `service_store_id` - Service-store namespace used to distinguish identical source IDs across groups.
    /// * `source_id` - Source identifier within the selected service store.
    pub(crate) fn source_key(&self, service_store_id: &str, source_id: &str) -> SourceServiceKey {
        SourceServiceKey::new(service_store_id, source_id)
    }
}

/// Registers one admin operation under `admin/<operation>`.
///
/// The operation accepts both JSON (POST/invoke) and query-string (GET)
/// payloads. Every reply carries `Cache-Control: no-store`.
///
/// # Arguments
///
/// * `controler` - Controller service on which the administration operation is registered.
/// * `state` - Shared administration state providing settings, sessions, stores and runtime hooks.
/// * `operation` - Administration operation name registered beneath the admin command prefix.
/// * `handler` - Asynchronous handler invoked for the registered operation.
fn register_admin_operation<I, F, Fut>(
    controler: &mut dyn ControlerService,
    state: &Arc<AdminState>,
    operation: &str,
    handler: F,
) where
    I: DeserializeOwned + Send + 'static,
    F: Fn(Arc<AdminState>, RequestControlerContext, I) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<AdminReply, AdminError>> + Send + 'static,
{
    let name = format!("admin/{operation}");
    let state_ref = Arc::clone(state);
    let handler_ref = Arc::new(handler);
    let call: JsonControlerFunction = Arc::new(move |input: ControlerJsonInput| {
        let state = Arc::clone(&state_ref);
        let handler = Arc::clone(&handler_ref);
        Box::pin(async move {
            let reply = match deserialize_input::<I>(input.payload) {
                Ok(payload) => handler(state, input.context, payload).await,
                Err(error) => Err(AdminError::bad_request(error)),
            };
            Ok(reply_to_output(reply))
        })
    });
    controler.register_json_function(&name, call);
}

/// Turns an operation result into a header-aware JSON output.
///
/// # Arguments
///
/// * `reply` - Administration reply converted into the controller JSON response.
fn reply_to_output(reply: Result<AdminReply, AdminError>) -> ControlerJsonOutput {
    let (status, value, mut headers) = match reply {
        Ok(reply) => (reply.status, reply.value, reply.headers),
        Err(error) => (error.status(), error.value(), HashMap::new()),
    };
    headers.insert("cache-control".to_string(), "no-store".to_string());
    ControlerJsonOutput {
        value,
        status,
        headers,
    }
}

impl AdminState {
    /// Reads an application-owned option from the authoritative persisted snapshot.
    ///
    /// # Arguments
    /// * `key` - Additional option owned and validated by the application.
    ///
    /// # Errors
    /// Returns configuration read errors.
    pub fn application_option(&self, key: &str) -> anyhow::Result<Option<String>> {
        Ok(self
            .adapter
            .persisted_settings()?
            .additional_option(key)
            .map(str::to_owned))
    }

    /// Serializes an application-only configuration mutation with all admin writes.
    ///
    /// The callback validates and edits the latest candidate. Persistence precedes
    /// publication; this operation never reconstructs the scraper.
    ///
    /// # Arguments
    /// * `update` - Application validator/mutator, run under the shared write guard.
    ///
    /// # Errors
    /// Returns validation or persistence errors without publishing failed changes.
    pub async fn update_application_options<T>(
        &self,
        update: impl FnOnce(&mut CoreApplicationOptions) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        let _write = self.settings_write.lock().await;
        let mut candidate = self.adapter.persisted_settings()?;
        let result = update(&mut candidate)?;
        self.adapter.save_persisted_settings(&candidate)?;
        Ok(result)
    }
}

mod catalog;
