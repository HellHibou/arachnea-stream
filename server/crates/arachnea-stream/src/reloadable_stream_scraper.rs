//! Stable route facade with atomic stream scraper reconstruction.
//!
//! Routes are registered once against [`ReloadableStreamScraper`]; every
//! request resolves the active [`StreamScraper`] instance at call time.
//! Validated rebuilds construct a replacement off the request path and swap it
//! in only when construction succeeds, resetting the shared Chrome instance
//! before publishing the replacement and producing a detailed report.

use anyhow::{Context, Result};
use std::sync::{Arc, RwLock};

use arachnea_core::controler::{ControlerService, ControlerServiceExt};
use arachnea_core::persistence::{CredentialsStore, TypedEntityStore};
use arachnea_scrapyfy::admin::RuntimeReloadReport;
use arachnea_scrapyfy::source_params_from_entries;
use arachnea_scrapyfy::{
    ScraperAdminSettings, ScraperRuntimeOptions, ServiceInventory, SourceServiceRecord,
};

use crate::stream_scraper::{
    category_sources_from_request, GetBannersRequest, GetCategoryRequest, GetEntryRequest,
    GetLiveRequest, GetPlayersRequest, GetRecommendationsRequest, GetSeasonRequest,
    GetSectionRequest, GetServiceRequest, GetStreamRequest, ListLivesRequest, LoadHomeRequest,
    SearchRequest, StreamScraper, StreamScraperBuildOptions, DRM_LICENSE_PROXY_COMMAND,
};

/// Endpoints captured when routes are first registered.
///
/// Reloaded instances reuse them so public proxy and DRM license paths stay
/// stable across swaps. The generic `proxy` command resolves the current core
/// at request time instead of keeping the registration-time source runtime.
#[derive(Clone)]
pub(crate) struct RegistrationEndpoints {
    /// Public path for DRM license proxy requests.
    pub(crate) drm_license_public_path: String,
    /// Public path for the generic HTTP proxy stream command.
    pub(crate) http_proxy_public_path: Option<String>,
}

/// Stable facade holding the active [`StreamScraper`] instance.
///
/// All controller routes resolve the active instance at request time, so a
/// successful reload swaps the instance without re-registering routes. In-flight
/// browser operations can be interrupted when the shared Chrome instance is reset.
pub struct ReloadableStreamScraper {
    rebuild: tokio::sync::Mutex<()>,
    options: RwLock<StreamScraperBuildOptions>,
    /// Scrapyfy runtime options (cache sizing) reapplied to every built
    /// instance, so reloads keep the effective configuration of the initial
    /// build.
    runtime_options: RwLock<ScraperRuntimeOptions>,
    registration: RwLock<Option<RegistrationEndpoints>>,
    inner: RwLock<Arc<StreamScraper>>,
}

impl ReloadableStreamScraper {
    /// Creates the facade and builds the initial instance from the options.
    ///
    /// # Arguments
    /// * `options` - Build options describing stores and manifest path.
    /// * `runtime_options` - Scrapyfy runtime options (cache sizing) applied to
    ///   the initial instance and to every reloaded instance.
    ///
    /// # Returns
    /// A reloadable facade with the initial instance active.
    ///
    /// # Errors
    /// Returns an error when the initial instance cannot be built.
    pub fn new(
        options: StreamScraperBuildOptions,
        runtime_options: ScraperRuntimeOptions,
    ) -> Result<Self> {
        let mut instance = StreamScraper::from_options(&options)?;
        runtime_options.apply_to(&mut instance.scraper_agregator);
        Ok(Self {
            rebuild: tokio::sync::Mutex::new(()),
            options: RwLock::new(options),
            runtime_options: RwLock::new(runtime_options),
            registration: RwLock::new(None),
            inner: RwLock::new(Arc::new(instance)),
        })
    }

    /// Wraps an already-built instance, mainly for direct registrations.
    ///
    /// # Arguments
    /// * `scraper` - Active instance to expose.
    /// * `options` - Options that would rebuild an equivalent instance.
    pub(crate) fn from_instance(
        scraper: StreamScraper,
        options: StreamScraperBuildOptions,
    ) -> Self {
        Self {
            rebuild: tokio::sync::Mutex::new(()),
            options: RwLock::new(options),
            runtime_options: RwLock::new(ScraperRuntimeOptions::default()),
            registration: RwLock::new(None),
            inner: RwLock::new(Arc::new(scraper)),
        }
    }

    /// Returns the currently active scraper instance.
    pub fn current(&self) -> Arc<StreamScraper> {
        Arc::clone(&self.inner.read().expect("stream scraper lock poisoned"))
    }

    /// Returns the typed store used for activation overrides.
    pub fn source_enabled_store(&self) -> Arc<dyn TypedEntityStore<SourceServiceRecord>> {
        self.options
            .read()
            .expect("stream scraper options lock poisoned")
            .stores
            .source_enabled
            .clone()
    }

    /// Returns the shared credentials store used by service resolvers.
    pub fn credentials_store(&self) -> Arc<dyn CredentialsStore> {
        self.options
            .read()
            .expect("stream scraper options lock poisoned")
            .credentials_store
            .clone()
    }

    /// Stores the explicit local country used by geo proxy decisions.
    ///
    /// The country is remembered and reapplied to every reloaded instance.
    ///
    /// # Arguments
    /// * `country` - ISO country code for the current outbound location.
    pub async fn set_current_country(&self, country: impl AsRef<str>) {
        let country = country.as_ref().to_string();
        self.options
            .write()
            .expect("stream scraper options lock poisoned")
            .current_country = Some(country.clone());
        self.current().set_current_country(country).await;
    }

    /// Applies the effective scraper runtime overrides to the live runtime.
    ///
    /// The current country is remembered (and reapplied on later reloads) and
    /// the cache sizing is stored in the runtime options. When the cache
    /// sizing changes, the instance is rebuilt so the new bounds apply to the
    /// fresh aggregator.
    ///
    /// # Arguments
    /// * `settings` - Effective scraper settings to apply.
    ///
    /// # Errors
    /// Returns an error when the replacement instance cannot be built.
    pub async fn apply_scraper_settings(&self, settings: &ScraperAdminSettings) -> Result<()> {
        let chrome_executable = settings
            .resolved_chrome_executable()
            .context("Invalid browser executable setting")?;
        if chrome_executable.is_none() {
            tracing::info!(
                pattern = settings.effective_chrome_executable(),
                "Configured browser executable was not found; falling back to CHROME_BIN and system Chrome detection"
            );
        }
        arachnea_scrapyfy::set_chrome_executable(chrome_executable);
        let new_config = settings.scraper_cache_config();
        let cache_changed = {
            let current = self
                .runtime_options
                .read()
                .expect("stream scraper runtime options lock poisoned");
            match (current.cache_config.as_ref(), new_config.as_ref()) {
                (Some(left), Some(right)) => {
                    left.max_disk_bytes != right.max_disk_bytes
                        || left.max_memory_bytes != right.max_memory_bytes
                        || left.block_size_bytes != right.block_size_bytes
                }
                (None, None) => false,
                _ => true,
            }
        };
        if cache_changed {
            self.runtime_options
                .write()
                .expect("stream scraper runtime options lock poisoned")
                .cache_config = new_config;
        }
        if let Some(country) = &settings.current_country {
            self.set_current_country(country).await;
        }
        if cache_changed {
            self.rebuild_validated().await?;
        }
        Ok(())
    }

    /// Prepares endpoints and registers every stream route against this facade.
    ///
    /// Consumes the facade and returns it shared, ready for later reloads.
    ///
    /// # Arguments
    /// * `controler` - Controller receiving the stream routes.
    ///
    /// # Returns
    /// The facade wrapped in an `Arc`, as bound by the registered routes.
    pub fn register_service(mut self, controler: &mut dyn ControlerService) -> Arc<Self> {
        {
            let inner = self.inner.get_mut().expect("stream scraper lock poisoned");
            let scraper =
                Arc::get_mut(inner).expect("stream scraper must not be shared before registration");
            scraper.prepare_registration(controler);
            let endpoints = RegistrationEndpoints {
                drm_license_public_path: scraper
                    .player_resolver_endpoints
                    .drm_license_public_path
                    .clone(),
                http_proxy_public_path: scraper
                    .player_resolver_endpoints
                    .http_proxy_public_path
                    .clone(),
            };
            *self
                .registration
                .get_mut()
                .expect("registration endpoints lock poisoned") = Some(endpoints);
        }

        let shared = Arc::new(self);
        register_routes(&shared, controler);
        shared
    }

    /// Builds a strict replacement from fresh discovery, then swaps all runtime groups together.
    ///
    /// The sequence is replacement construction off the request path, restoration
    /// of registration-time endpoints and runtime options, shared Chrome reset,
    /// then the atomic swap.
    /// The active instance keeps serving requests while the replacement is built.
    ///
    /// # Returns
    /// A [`RuntimeReloadReport`] stating whether the replacement instance was
    /// applied and, when applicable, the build failure context. `applied` is
    /// `false` when construction failed, in which case the active instance is
    /// left untouched.
    ///
    /// # Errors
    /// Returns an error for unexpected internal failures such as a panicked
    /// build task, or when shared Chrome cleanup fails.
    pub async fn rebuild_validated(&self) -> Result<RuntimeReloadReport> {
        let _guard = self.rebuild.lock().await;
        self.rebuild_current(None).await
    }

    /// Replaces all Stream groups using the coordinator's immutable discovery generation.
    ///
    /// # Arguments
    /// * `inventory` - Validated snapshot also used by provider snapshots and public metadata.
    ///
    /// # Errors
    /// Returns worker, browser-reset or route publication failures; rejected builds keep the old instance.
    pub(crate) async fn rebuild_inventory(
        &self,
        inventory: Arc<ServiceInventory>,
    ) -> Result<RuntimeReloadReport> {
        let _guard = self.rebuild.lock().await;
        self.rebuild_current(Some(inventory)).await
    }

    /// Applies proxy policy and rebuilds transports when their endpoint changes.
    ///
    /// # Arguments
    /// * `settings` - Validated effective proxy settings.
    /// * `keys` - User-key verifiers shared by all listener generations.
    /// * `previous_keys` - Previous verifiers restored if reconstruction fails.
    ///
    /// # Errors
    /// Returns bind, reconstruction or rollback failures.
    pub async fn apply_proxy_settings(
        &self,
        settings: arachnea_proxy::server::ProxyListenerSettings,
        keys: Vec<arachnea_proxy::server::ProxyApiKey>,
        previous_keys: Vec<arachnea_proxy::server::ProxyApiKey>,
    ) -> Result<()> {
        let _guard = self.rebuild.lock().await;
        let runtime = self.current().proxy_handle().proxy_runtime();
        arachnea_scrapyfy::admin::proxy::apply_proxy_runtime(
            &runtime,
            settings,
            keys,
            previous_keys,
            || self.rebuild_current(None),
        )
        .await
    }

    /// Constructs a scraper, resets Chrome, and publishes it under the rebuild mutex.
    ///
    /// # Arguments
    /// * `inventory` - Validated snapshot, or `None` to discover a fresh generation for settings changes.
    ///
    /// # Errors
    /// Returns worker, Chrome reset or default proxy-route publication failures.
    async fn rebuild_current(
        &self,
        inventory: Option<Arc<ServiceInventory>>,
    ) -> Result<RuntimeReloadReport> {
        let options = self
            .options
            .read()
            .expect("stream scraper options lock poisoned")
            .clone();

        // Build the replacement off the request path; the active instance
        // keeps serving while this runs.
        let build_options = options.clone();
        let built = tokio::task::spawn_blocking(move || match inventory {
            Some(inventory) => StreamScraper::from_validated_inventory(&build_options, inventory),
            None => StreamScraper::from_validated_options(&build_options),
        })
        .await
        .map_err(|error| anyhow::anyhow!("Reload build task failed: {error}"))?;

        let mut report = RuntimeReloadReport {
            applied: false,
            build_error: None,
        };
        match built {
            Ok(mut scraper) => {
                if let Some(endpoints) = self
                    .registration
                    .read()
                    .expect("registration endpoints lock poisoned")
                    .as_ref()
                {
                    scraper.apply_registration_endpoints(endpoints);
                }
                if let Some(country) = &options.current_country {
                    scraper.set_current_country(country).await;
                }
                self.runtime_options
                    .read()
                    .expect("stream scraper runtime options lock poisoned")
                    .apply_to(&mut scraper.scraper_agregator);
                arachnea_http::engine::chaser_cf::reset_shared_browser()
                    .await
                    .context("Failed to reset the shared chaser-cf browser during reload")?;
                scraper.proxy_handle().publish_default_route()?;
                *self.inner.write().expect("stream scraper lock poisoned") = Arc::new(scraper);
                report.applied = true;
                tracing::info!("stream scraper reloaded");
            }
            Err(error) => {
                report.applied = false;
                report.build_error = Some(format!("{error:#}"));
                tracing::error!(error = %error, "stream scraper reload failed");
            }
        }

        Ok(report)
    }
}

/// Registers every stream route so each request resolves the active instance.
///
/// # Arguments
/// * `reloadable` - Shared reloadable scraper runtime.
/// * `controler` - Controller receiving the stream routes.
fn register_routes(
    reloadable: &Arc<ReloadableStreamScraper>,
    controler: &mut dyn ControlerService,
) {
    if reloadable.current().proxy_http_core.is_some() {
        controler.register_stream_function_with_state(
            "proxy",
            Arc::clone(reloadable),
            |reloadable, input| async move {
                let scraper = reloadable.current();
                let core = scraper
                    .proxy_http_core
                    .as_ref()
                    .ok_or_else(|| "HTTP proxy core is unavailable".to_string())?;
                arachnea_proxy::core::http::handle_proxy_http(Arc::new(core.clone()), input, true)
                    .await
            },
        );
    }
    controler.register_result_function_with_state(
        "search",
        Arc::clone(reloadable),
        |reloadable, context, input: SearchRequest| async move {
            reloadable
                .current()
                .search(
                    context,
                    input.query,
                    input.media_types,
                    input.themes,
                    input.page,
                    source_params_from_entries(input.source_params),
                    input.sources,
                )
                .await
        },
    );

    controler.register_result_function_with_state(
        "load_home",
        Arc::clone(reloadable),
        |reloadable, context, input: LoadHomeRequest| async move {
            reloadable.current().load_home(context, input.sources).await
        },
    );

    controler.register_result_function_with_state(
        "get_service",
        Arc::clone(reloadable),
        |reloadable, context, _input: GetServiceRequest| async move {
            reloadable.current().get_service(context).await
        },
    );

    controler.register_result_function_with_state(
        "list_lives",
        Arc::clone(reloadable),
        |reloadable, context, input: ListLivesRequest| async move {
            reloadable
                .current()
                .list_lives(context, input.start, input.end)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_category",
        Arc::clone(reloadable),
        |reloadable, context, input: GetCategoryRequest| async move {
            reloadable
                .current()
                .get_category(
                    context,
                    category_sources_from_request(input.source, input.sources),
                    input.page,
                    source_params_from_entries(input.source_params),
                )
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_section",
        Arc::clone(reloadable),
        |reloadable, context, input: GetSectionRequest| async move {
            reloadable
                .current()
                .get_section(
                    context,
                    input.source,
                    input.link,
                    input.page,
                    source_params_from_entries(input.source_params),
                )
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_recommendations",
        Arc::clone(reloadable),
        |reloadable, context, input: GetRecommendationsRequest| async move {
            reloadable
                .current()
                .get_recommendations(
                    context,
                    input.source,
                    input.link,
                    input.page,
                    source_params_from_entries(input.source_params),
                )
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_banners",
        Arc::clone(reloadable),
        |reloadable, context, input: GetBannersRequest| async move {
            reloadable
                .current()
                .get_banners(context, input.source, input.link)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_players",
        Arc::clone(reloadable),
        |reloadable, context, input: GetPlayersRequest| async move {
            reloadable
                .current()
                .get_players(context, input.source, input.link)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_entry",
        Arc::clone(reloadable),
        |reloadable, context, input: GetEntryRequest| async move {
            reloadable
                .current()
                .get_entry(context, input.source, input.entry)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_season",
        Arc::clone(reloadable),
        |reloadable, context, input: GetSeasonRequest| async move {
            reloadable
                .current()
                .get_season(context, input.source, input.season, input.page)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_live",
        Arc::clone(reloadable),
        |reloadable, context, input: GetLiveRequest| async move {
            reloadable
                .current()
                .get_live(context, input.source, input.channel)
                .await
        },
    );

    controler.register_result_function_with_state(
        "get_stream",
        Arc::clone(reloadable),
        |reloadable, _context, input: GetStreamRequest| async move {
            reloadable
                .current()
                .get_stream(
                    input.resolver,
                    input.target,
                    input.source,
                    input.proxy_countries,
                    input.proxy_rewrite_manifest_urls,
                )
                .await
                .map(|result| (result, None::<String>))
        },
    );

    controler.register_stream_function_with_state(
        DRM_LICENSE_PROXY_COMMAND,
        Arc::clone(reloadable),
        |reloadable, input| async move { reloadable.current().get_drm_license(input).await },
    );

    arachnea_translation::api::register_routes(
        controler,
        {
            let reloadable = Arc::clone(reloadable);
            move || reloadable.current()
        },
        Some("translation"),
    )
    .expect("static translation route prefix is valid");
}
