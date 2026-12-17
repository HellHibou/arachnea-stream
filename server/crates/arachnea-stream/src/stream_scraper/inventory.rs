//! Stream construction from one declarative generation, with strict atomic reload validation.

use super::*;
use arachnea_scrapyfy::synchronize_service_defaults;

impl StreamScraper {
    /// Creates a scraper facade from explicit build options.
    ///
    /// The built instance shares the provided persistence store, registers the
    /// persistent activation overrides handler under `arachnea-services`, discovers
    /// the root inventory once, synchronizes missing states for valid groups, and
    /// registers required catalogue/hoster and optional translation/provider groups.
    ///
    /// # Arguments
    /// * `options` - Build options describing stores, manifest path, and sizing.
    ///
    /// # Returns
    /// A configured scraper facade with every declared source loaded.
    ///
    /// # Errors
    /// Returns an error when the catalog or one of the source files cannot be
    /// loaded or parsed, or when service-state synchronization fails.
    pub fn from_options(options: &StreamScraperBuildOptions) -> Result<Self> {
        Self::from_options_with_activation_sync(options, true, None)
    }

    /// Discovers a fresh, strict replacement for scraper settings or proxy transitions.
    ///
    /// Every configured Stream runtime group must validate and its enabled definitions
    /// must compile. Activation defaults are not synchronized by this constructor.
    ///
    /// # Arguments
    /// * `options` - Persistence stores, root configuration, sizing and shared listener.
    ///
    /// # Errors
    /// Returns discovery, parameter or conversion errors without replacing the active runtime.
    pub(crate) fn from_validated_options(options: &StreamScraperBuildOptions) -> Result<Self> {
        Self::from_options_with_activation_sync(options, false, None)
    }

    /// Reconstructs from the exact inventory snapshot accepted by the reload coordinator.
    ///
    /// # Arguments
    /// * `options` - Persistence stores, root configuration and shared listener of the active runtime.
    /// * `inventory` - Validated declarative generation; files are not reread during this build.
    ///
    /// # Errors
    /// Returns configuration mismatch, group validation, parameter or query conversion errors.
    pub(crate) fn from_validated_inventory(
        options: &StreamScraperBuildOptions,
        inventory: Arc<arachnea_scrapyfy::ServiceInventory>,
    ) -> Result<Self> {
        Self::from_options_with_activation_sync(options, false, Some(inventory))
    }

    /// Creates a scraper facade with optional activation-default synchronization.
    ///
    /// # Arguments
    /// * `options` - Build options describing stores, manifest path, and sizing.
    /// * `synchronize_activation_defaults` - Whether missing service states are
    ///   registered before loading sources.
    /// * `inventory` - Optional already validated snapshot, avoiding a second discovery pass.
    ///
    /// # Errors
    /// Returns an error when a configured source file cannot be loaded or parsed,
    /// or when activation-default synchronization fails.
    fn from_options_with_activation_sync(
        options: &StreamScraperBuildOptions,
        synchronize_activation_defaults: bool,
        inventory: Option<Arc<arachnea_scrapyfy::ServiceInventory>>,
    ) -> Result<Self> {
        let mut config = options.service_inventory_config.clone();
        if options.services_config_path != DEFAULT_SERVICES_CONFIG_PATH {
            let branch = config
                .groups
                .iter_mut()
                .find(|group| group.name == STREAM_SERVICE_GROUP_NAME)
                .context("Service inventory does not declare the Stream catalogue branch")?;
            branch.replacement_path = Some(options.services_config_path.clone());
        }
        let inventory = if let Some(inventory) = inventory {
            anyhow::ensure!(
                inventory.config.as_ref() == &config,
                "Validated service inventory does not match the runtime configuration"
            );
            inventory
        } else {
            Arc::new(arachnea_scrapyfy::ServiceInventory::discover(config)?)
        };
        if !synchronize_activation_defaults {
            for group in crate::STREAM_RUNTIME_SERVICE_GROUPS {
                if inventory
                    .config
                    .groups
                    .iter()
                    .any(|entry| entry.name == group)
                {
                    inventory.validate_group(group)?;
                }
            }
        }
        for group in [STREAM_SERVICE_GROUP_NAME, STREAM_RESOLVER_GROUP_NAME] {
            inventory.validate_group(group)?;
        }
        if synchronize_activation_defaults {
            if let Some(failure) = inventory.failures(STREAM_SERVICE_GROUP_NAME).next() {
                anyhow::bail!("{}", failure.message);
            }
            let defaults = inventory
                .config
                .groups
                .iter()
                .filter(|group| inventory.validate_group(&group.name).is_ok())
                .flat_map(|group| {
                    inventory
                        .registrations(&group.name)
                        .iter()
                        .map(|entry| entry.source.clone())
                })
                .collect();
            synchronize_service_defaults(Arc::clone(&options.stores.source_enabled), defaults)?;
        }
        let mut instance = Self::new_with_stores_and_proxy_runtime(
            Arc::clone(&options.credentials_store),
            options.stores.clone(),
            options.proxy_runtime.clone(),
            Some(inventory.clone()),
        );
        for group in [STREAM_SERVICE_GROUP_NAME, STREAM_RESOLVER_GROUP_NAME] {
            instance
                .scraper_agregator
                .add_service_inventory_group(inventory.clone(), group)?;
        }
        instance.register_translation_services();
        if !synchronize_activation_defaults {
            for group in crate::STREAM_RUNTIME_SERVICE_GROUPS {
                if inventory
                    .config
                    .groups
                    .iter()
                    .any(|entry| entry.name == group)
                {
                    instance
                        .scraper_agregator
                        .add_service_inventory_group(inventory.clone(), group)?;
                }
            }
        }
        instance.configure_proxy_insecure_tls_hosts();

        Ok(instance)
    }

    /// Registers the optional translation service group without querying providers.
    ///
    /// Provider metadata is requested later by the catalog holder on first use
    /// and retried when a load publishes no service. A missing or invalid
    /// translation configuration leaves translation unavailable without
    /// preventing the stream and resolver groups from loading.
    fn register_translation_services(&mut self) {
        let group_name = crate::TRANSLATION_SERVICE_GROUP_NAME;
        let Some(inventory) = self.scraper_agregator.service_inventory().cloned() else {
            return;
        };
        if let Err(error) = self
            .scraper_agregator
            .add_service_inventory_group(inventory, group_name)
        {
            tracing::warn!(group = group_name, error = %error, "translation services are unavailable");
        }
    }
}
