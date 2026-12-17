//! Namespaced runtime registration from one shared declarative inventory.

use super::*;

impl ScraperAgregator {
    /// Selects an inventory generation for subsequent composition and provider loads.
    ///
    /// # Arguments
    /// * `inventory` - Already discovered immutable definitions and attributed diagnostics.
    pub fn set_service_inventory(&mut self, inventory: Arc<ServiceInventory>) {
        self.inventory = Some(inventory);
    }

    /// Returns the composition's current declarative inventory, when configured.
    pub fn service_inventory(&self) -> Option<&Arc<ServiceInventory>> {
        self.inventory.as_ref()
    }

    /// Returns a catalog from the generation used to register a group, without file I/O.
    ///
    /// # Arguments
    /// * `group` - Registered group whose disabled and enabled definitions are requested.
    pub fn service_catalog(&self, group: &str) -> Option<ServiceCatalogLoad> {
        self.group_inventories
            .get(group)
            .or(self.inventory.as_ref())
            .map(|inventory| inventory.catalog(group))
    }

    /// Returns the discovery configuration used to register one administrable group.
    ///
    /// # Arguments
    /// * `group` - Registered service group.
    pub fn service_inventory_config(&self, group: &str) -> Option<Arc<ServiceInventoryConfig>> {
        self.group_inventories
            .get(group)
            .or(self.inventory.as_ref())
            .map(|inventory| inventory.config.clone())
    }

    /// Declares one group and publishes its sources only after all enabled definitions convert.
    ///
    /// Identical file/effective-parameter combinations share a compiled `Arc` within this
    /// aggregator. Provider snapshots share declarations but compile with their own handles.
    ///
    /// # Arguments
    /// * `inventory` - Discovery generation shared with catalogs and other group registrations.
    /// * `group` - Supported group to register; other supported groups may be deliberately omitted.
    ///
    /// # Errors
    /// Returns attributed manifest/YAML/conflict errors, invalid stored parameters or conversion errors.
    /// Missing YAML files remain visible in catalog diagnostics and are skipped at runtime.
    pub fn add_service_inventory_group(
        &mut self,
        inventory: Arc<ServiceInventory>,
        group: &str,
    ) -> Result<&mut Self> {
        anyhow::ensure!(
            inventory
                .config
                .groups
                .iter()
                .any(|entry| entry.name == group),
            "Unsupported service group: {group}"
        );
        if self
            .group_inventories
            .get(group)
            .is_some_and(|loaded| Arc::ptr_eq(loaded, &inventory))
        {
            return Ok(self);
        }
        self.queries_collection
            .entry(group.to_string())
            .or_insert_with(|| ScraperQueryService {
                name: group.to_string(),
                services: Vec::new(),
                json_path: inventory.config.manifest_path.clone(),
            });
        if !self.group_order.iter().any(|name| name == group) {
            self.group_order.push(group.to_string());
        }
        inventory.validate_group(group)?;
        for failure in inventory.failures(group) {
            tracing::warn!(group, path = %failure.path.display(), message = %failure.message, "skipping missing service YAML");
        }
        let mut services = Vec::new();
        for registration in inventory.registrations(group) {
            let source = &registration.source;
            let enabled = if let Some(policy) = &self.source_enabled {
                block_on_service_load(policy.is_enabled(source))?
            } else {
                source.default_enabled
            };
            if !enabled {
                continue;
            }
            let mut raw = registration.definition.raw.clone();
            super::super::service_parameters::validate_definitions(&raw.constants, &raw.parameters)
                .with_context(|| format!("Invalid configuration in {}", source.path.display()))?;
            let key = super::super::SourceServiceKey::new(group, &source.id);
            let overrides = block_on_service_load(
                super::super::service_parameters_store::load_parameter_values(
                    self.service_parameters.as_ref(),
                    &key,
                ),
            )?;
            super::super::service_parameters::apply_overrides(&mut raw.parameters, &overrides)
                .with_context(|| {
                    format!(
                        "Invalid stored parameters for {group}/{}; reset them in administration",
                        source.id
                    )
                })?;
            let effective_hash = arachnea_core::crypt::hash62_64(
                serde_yaml::to_string(&(&registration.definition.file_hash, &raw.parameters))?
                    .as_bytes(),
            );
            let cache_key = (source.path.clone(), effective_hash.clone());
            let collection = if let Some(collection) = self.compiled_collections.get(&cache_key) {
                collection.clone()
            } else {
                let mut collection: ScraperQueryCollection = raw.try_into().with_context(|| {
                    format!(
                        "Failed to convert source config to collection: {} ({group})",
                        source.path.display()
                    )
                })?;
                collection.set_yaml_file_hash(registration.definition.file_hash.clone());
                collection.set_yaml_hash(effective_hash);
                collection.set_runtime_handles_with_session_store(
                    self.proxy_handle.clone(),
                    self.local_country.clone(),
                    self.session_store.clone(),
                );
                let collection = Arc::new(collection);
                self.compiled_collections
                    .insert(cache_key, collection.clone());
                collection
            };
            services.push(collection);
        }
        if let Some(existing) = self.queries_collection.get(group) {
            for collection in &services {
                if let Some(previous) = existing
                    .services
                    .iter()
                    .find(|source| source.name() == collection.name())
                {
                    let previous_path = self
                        .group_inventories
                        .get(group)
                        .and_then(|loaded| {
                            loaded
                                .registrations(group)
                                .iter()
                                .find(|source| source.source.id == collection.name())
                        })
                        .map(|source| source.source.path.display().to_string())
                        .unwrap_or_else(|| "<direct reader>".to_string());
                    let current_path = inventory
                        .registrations(group)
                        .iter()
                        .find(|source| source.source.id == collection.name())
                        .map(|source| source.source.path.display().to_string())
                        .unwrap_or_default();
                    anyhow::ensure!(Arc::ptr_eq(previous, collection),
                        "Conflicting runtime source {group}/{}: {} (manifest {}) and {} (manifest {})",
                        collection.name(), previous_path, existing.json_path, current_path, inventory.config.manifest_path);
                }
            }
        }
        let target = self
            .queries_collection
            .get_mut(group)
            .context("service group metadata is missing")?;
        for collection in services {
            if !target
                .services
                .iter()
                .any(|existing| existing.name() == collection.name())
            {
                target.services.push(collection);
            }
        }
        self.group_inventories.insert(group.to_string(), inventory);
        Ok(self)
    }

    /// Registers a provider group from the configured inventory or the bundled standalone composition.
    ///
    /// # Arguments
    /// * `group` - Provider group to register without loading unrelated runtime groups.
    ///
    /// # Errors
    /// Returns root-discovery or selected-group loading errors.
    #[cfg(feature = "arachnea-proxy")]
    pub(crate) fn ensure_provider_group(&mut self, group: &str) -> Result<()> {
        if self.group_inventories.contains_key(group) {
            return Ok(());
        }
        let inventory = match &self.inventory {
            Some(inventory) => inventory.clone(),
            None => {
                let inventory = Arc::new(ServiceInventory::discover(
                    ServiceInventoryConfig::bundled(),
                )?);
                self.inventory = Some(inventory.clone());
                inventory
            }
        };
        self.add_service_inventory_group(inventory, group)?;
        Ok(())
    }
}

/// Completes local-store reads on the calling thread, including within a current-thread Tokio runtime.
fn block_on_service_load<T, F: std::future::Future<Output = Result<T>>>(future: F) -> Result<T> {
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
            tokio::task::block_in_place(|| handle.block_on(future))
        } else {
            let _guard = handle.enter();
            futures::executor::block_on(future)
        }
    } else {
        // Store operations are local and use Tokio's blocking pool when a runtime is available.
        tokio::runtime::Runtime::new()?.block_on(future)
    }
}
