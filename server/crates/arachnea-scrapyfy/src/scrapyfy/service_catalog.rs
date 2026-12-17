//! Read-only service catalog loading from recursive manifests and YAML files.

use anyhow::Result;
use std::path::{Path, PathBuf};

use super::{
    ScraperServiceCredentials, ScraperSourceDescriptor, ServiceInventory, ServiceInventoryConfig,
};

/// Metadata for one declared service, including services disabled by default.
#[derive(Clone, Debug)]
pub struct ScraperServiceCatalogEntry {
    /// Source activation descriptor.
    pub source: ScraperSourceDescriptor,
    /// Manifest that directly declares this YAML registration.
    pub manifest_path: PathBuf,
    /// Human-readable title, when declared.
    pub title: Option<String>,
    /// Logo URL/template, when declared.
    pub logo: Option<String>,
    /// Localized descriptions.
    pub description: std::collections::HashMap<String, String>,
    /// Optional account requirements.
    pub credentials: Option<ScraperServiceCredentials>,
    /// Optional service-specific tag values.
    pub metadata: std::collections::HashMap<String, Vec<String>>,
    /// Values owned exclusively by the YAML.
    pub constants: Vec<super::ScraperQueryCollectionParameter>,
    /// Editable definitions and YAML defaults.
    pub parameters: Vec<super::ScraperQueryCollectionParameter>,
}

/// Failure reason for one catalog source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceCatalogFailureReason {
    /// The YAML file declared by the manifest does not exist.
    Missing,
    /// A source or imported manifest is invalid for this group.
    Invalid,
    /// Conflicting file identities or manifest defaults overlap in this group.
    Duplicate,
}

/// One source that could not be added to the service catalog.
#[derive(Clone, Debug)]
pub struct ServiceCatalogFailure {
    /// YAML file path involved in the failure.
    pub path: PathBuf,
    /// Parsed identifier, when the YAML was readable far enough to provide one.
    pub id: Option<String>,
    /// Qualified failure reason.
    pub reason: ServiceCatalogFailureReason,
    /// Human-readable error message.
    pub message: String,
}

/// Outcome of a tolerant catalog load that keeps per-source failures.
#[derive(Clone, Debug, Default)]
pub struct ServiceCatalogLoad {
    /// Successfully parsed entries, including sources disabled by default.
    pub entries: Vec<ScraperServiceCatalogEntry>,
    /// Sources that could not be loaded, with their failure reason.
    pub failures: Vec<ServiceCatalogFailure>,
}

/// Loads every YAML source declared by a recursive services manifest.
///
/// # Arguments
/// * `config_path` - Path to the root services manifest JSON file.
/// * `service_store_id` - Requested group and fallback for legacy declarations.
///
/// # Errors
/// Returns root-manifest errors or the first attributed catalog failure, including missing files.
pub fn load_service_catalog(
    config_path: impl AsRef<Path>,
    service_store_id: &str,
) -> Result<Vec<ScraperServiceCatalogEntry>> {
    let load = load_service_catalog_detailed(config_path, service_store_id)?;
    if let Some(failure) = load.failures.first() {
        anyhow::bail!("{}", failure.message);
    }
    Ok(load.entries)
}

/// Loads every YAML source declared by a recursive services manifest, keeping
/// per-source failures instead of aborting on the first broken entry.
///
/// Root-manifest read/JSON errors remain fatal; imported-branch failures are retained.
///
/// # Arguments
/// * `config_path` - Path to the root services manifest JSON file.
/// * `service_store_id` - Service store (group) identifier owning the sources.
///
/// # Returns
/// A [`ServiceCatalogLoad`] with the successfully parsed entries and the
/// qualified failures for the remaining sources.
///
/// # Errors
/// Returns an error when the root manifest cannot be opened or decoded.
pub fn load_service_catalog_detailed(
    config_path: impl AsRef<Path>,
    service_store_id: &str,
) -> Result<ServiceCatalogLoad> {
    let config =
        ServiceInventoryConfig::legacy(&config_path.as_ref().to_string_lossy(), service_store_id);
    Ok(ServiceInventory::discover(config)?.catalog(service_store_id))
}
