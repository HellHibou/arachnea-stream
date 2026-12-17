//! Fresh discovery shared by all group projections within one administration operation.

use super::AdminServiceGroupConfig;
use crate::{ServiceCatalogLoad, ServiceInventory, ServiceInventoryConfig};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;

/// Discovery cache scoped to one administration operation.
#[derive(Default)]
pub(super) struct CatalogGeneration {
    inventories: HashMap<InventoryKey, Result<Arc<ServiceInventory>, String>>,
}

#[derive(Hash, PartialEq, Eq)]
enum InventoryKey {
    Shared(ServiceInventoryConfig),
    Legacy(String, String),
}

impl CatalogGeneration {
    /// Loads a group from a fresh inventory, reusing discovery across projections in this operation.
    ///
    /// # Arguments
    /// * `group` - Administration namespace and the discovery configuration used by its runtime.
    ///
    /// # Errors
    /// Returns root-manifest errors; attributed source and branch errors stay in the catalog.
    pub(super) fn load(&mut self, group: &AdminServiceGroupConfig) -> Result<ServiceCatalogLoad> {
        Ok(self.inventory(group)?.catalog(&group.service_store_id))
    }

    /// Returns the same discovery snapshot for every projection, caching root failures as well.
    ///
    /// # Arguments
    /// * `group` - Group whose shared or legacy discovery configuration identifies the snapshot.
    ///
    /// # Errors
    /// Returns the cached root-manifest discovery error when the generation cannot be read.
    pub(super) fn inventory(
        &mut self,
        group: &AdminServiceGroupConfig,
    ) -> Result<Arc<ServiceInventory>> {
        let key = match &group.inventory_config {
            Some(config) => InventoryKey::Shared(config.as_ref().clone()),
            None => {
                InventoryKey::Legacy(group.manifest_path.clone(), group.service_store_id.clone())
            }
        };
        let result = self.inventories.entry(key).or_insert_with(|| {
            let config = group
                .inventory_config
                .as_deref()
                .cloned()
                .unwrap_or_else(|| {
                    ServiceInventoryConfig::legacy(&group.manifest_path, &group.service_store_id)
                });
            ServiceInventory::discover(config)
                .map(Arc::new)
                .map_err(|error| format!("{error:#}"))
        });
        result
            .as_ref()
            .map(Arc::clone)
            .map_err(|error| anyhow::anyhow!("{error}"))
    }
}
