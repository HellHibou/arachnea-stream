//! Generation-scoped discovery of immutable service definitions and ordered registrations.

use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{
    ScraperQueryCollectionRaw, ScraperServiceCatalogEntry, ScraperSourceDescriptor,
    ServiceCatalogFailure, ServiceCatalogFailureReason, ServiceCatalogLoad,
};

/// A composition-supported group and its legacy manifest branch.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceGroupManifest {
    /// Technical group identifier used for registration and persistence.
    pub name: String,
    /// Manifest branch relative to the inventory root's directory.
    pub manifest_path: String,
    /// Optional branch replacement; relative paths resolve against application resources.
    pub replacement_path: Option<String>,
}

/// Reproducible discovery settings retained for administration and runtime rebuilds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ServiceInventoryConfig {
    /// Root manifest, relative to application resources unless absolute.
    pub manifest_path: String,
    /// Supported groups in administration display order, also defining legacy fallbacks.
    pub groups: Vec<ServiceGroupManifest>,
    /// Whether explicit group names must belong to this composition; legacy single-group APIs defer this check.
    pub validate_group_names: bool,
}

/// One parsed YAML definition, shared by every registration and runtime context.
pub struct ServiceDefinition {
    /// Canonical YAML path used for identity and diagnostics.
    pub path: PathBuf,
    /// Hash of the exact file bytes before administrator overrides.
    pub file_hash: String,
    /// Immutable declarative configuration parsed once in this generation.
    pub raw: ScraperQueryCollectionRaw,
}

/// One ordered, namespaced registration of a shared definition.
#[derive(Clone)]
pub struct ServiceRegistration {
    /// Activation and namespaced identity of this registration.
    pub source: ScraperSourceDescriptor,
    /// Manifest declaring this YAML, retained independently of the inventory root.
    pub manifest_path: PathBuf,
    /// Parsed configuration shared across all groups referencing this file.
    pub definition: Arc<ServiceDefinition>,
}

/// Immutable discovery generation, including disabled sources and attributed failures.
pub struct ServiceInventory {
    /// Settings used to discover this generation.
    pub config: Arc<ServiceInventoryConfig>,
    registrations: HashMap<String, Vec<ServiceRegistration>>,
    failures: Vec<(Vec<String>, ServiceCatalogFailure)>,
}

impl ServiceInventoryConfig {
    /// Creates the bundled composition; consumers may load only the groups they need.
    pub fn bundled() -> Self {
        Self {
            manifest_path: crate::DEFAULT_SERVICE_INVENTORY_PATH.to_string(),
            validate_group_names: true,
            groups: crate::BUNDLED_SERVICE_GROUPS
                .iter()
                .map(|name| ServiceGroupManifest {
                    name: (*name).to_string(),
                    manifest_path: format!("{name}/services.json"),
                    replacement_path: None,
                })
                .collect(),
        }
    }

    /// Declares a legacy single-group manifest, retaining explicit YAML declarations.
    ///
    /// # Arguments
    /// * `manifest_path` - Manifest path relative to application resources unless absolute.
    /// * `group` - Supported group and fallback for definitions without `service_types`.
    pub fn legacy(manifest_path: &str, group: &str) -> Self {
        Self {
            manifest_path: manifest_path.to_string(),
            validate_group_names: false,
            groups: vec![ServiceGroupManifest {
                name: group.to_string(),
                manifest_path: String::new(),
                replacement_path: None,
            }],
        }
    }
}

impl ServiceInventory {
    /// Reads each canonical YAML once and indexes its declared groups in manifest order.
    ///
    /// # Arguments
    /// * `config` - Composition-supported groups, inventory root and branch replacements.
    ///
    /// # Errors
    /// Returns an error for an invalid root manifest or invalid composition. Branch and
    /// YAML failures remain attributed to their groups for tolerant administration.
    pub fn discover(config: ServiceInventoryConfig) -> Result<Self> {
        Self::discover_with(config, |_, bytes| Ok(serde_yaml::from_slice(bytes)?))
    }

    /// Discovers definitions with a compatibility parser supplied by a legacy caller.
    ///
    /// # Arguments
    /// * `config` - Manifest and supported-group settings.
    /// * `parse` - Parser receiving the canonical path and already-read file bytes.
    ///
    /// # Errors
    /// Returns root-manifest or composition errors; source errors are retained in the inventory.
    pub(crate) fn discover_with<F>(config: ServiceInventoryConfig, parse: F) -> Result<Self>
    where
        F: Fn(&Path, &[u8]) -> Result<ScraperQueryCollectionRaw>,
    {
        let expansion = manifest::expand(&config)?;
        Self::from_expansion(config, expansion, parse)
    }

    /// Discovers explicit YAML paths through the same file identity, hashing and validation pipeline.
    ///
    /// # Arguments
    /// * `group` - Legacy fallback and selected group for declarations without explicit types.
    /// * `paths` - YAML paths with the legacy direct-file interpretation.
    ///
    /// # Errors
    /// Returns composition errors; file errors remain in the projected catalog.
    pub(crate) fn from_yaml_files(group: &str, paths: &[String]) -> Result<Self> {
        let config = ServiceInventoryConfig::legacy("", group);
        let expansion = manifest::Expansion {
            sources: paths
                .iter()
                .map(|path| manifest::ManifestSource {
                    path: PathBuf::from(path),
                    manifest_path: PathBuf::new(),
                    group: Some(group.to_string()),
                    enabled: true,
                })
                .collect(),
            failures: Vec::new(),
        };
        Self::from_expansion(config, expansion, |_, bytes| {
            Ok(serde_yaml::from_slice(bytes)?)
        })
    }

    /// Indexes one expanded generation while sharing parsed file identities across registrations.
    fn from_expansion<F>(
        config: ServiceInventoryConfig,
        expansion: manifest::Expansion,
        parse: F,
    ) -> Result<Self>
    where
        F: Fn(&Path, &[u8]) -> Result<ScraperQueryCollectionRaw>,
    {
        let mut supported = HashSet::new();
        for group in &config.groups {
            anyhow::ensure!(
                !group.name.trim().is_empty() && supported.insert(group.name.clone()),
                "Invalid or repeated inventory group: {}",
                group.name
            );
        }
        let mut inventory = Self {
            config: Arc::new(config),
            registrations: HashMap::new(),
            failures: Vec::new(),
        };
        for failure in expansion.failures {
            inventory.record_failure(
                failure.groups,
                failure.path,
                None,
                ServiceCatalogFailureReason::Invalid,
                failure.message,
            );
        }
        let mut definitions: HashMap<PathBuf, Arc<ServiceDefinition>> = HashMap::new();
        let mut unreadable: HashMap<PathBuf, (ServiceCatalogFailureReason, String)> =
            HashMap::new();
        for source in expansion.sources {
            let path = source
                .path
                .canonicalize()
                .unwrap_or_else(|_| source.path.clone());
            let fallback = source.group.into_iter().collect::<Vec<_>>();
            if !definitions.contains_key(&path) && !unreadable.contains_key(&path) {
                let result = std::fs::read(&path)
                    .with_context(|| format!("Failed to read service YAML {}", path.display()))
                    .and_then(|bytes| {
                        let mut raw = parse(&path, &bytes).with_context(|| {
                            format!("Failed to parse service YAML {}", path.display())
                        })?;
                        raw.id = raw.id.trim().to_string();
                        Ok(Arc::new(ServiceDefinition {
                            path: path.clone(),
                            file_hash: arachnea_core::crypt::hash62_64(&bytes),
                            raw,
                        }))
                    });
                match result {
                    Ok(definition) => {
                        definitions.insert(path.clone(), definition);
                    }
                    Err(error) => {
                        let reason = if error
                            .downcast_ref::<std::io::Error>()
                            .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
                        {
                            ServiceCatalogFailureReason::Missing
                        } else {
                            ServiceCatalogFailureReason::Invalid
                        };
                        unreadable.insert(path.clone(), (reason, format!("{error:#}")));
                    }
                }
            }
            if let Some((reason, message)) = unreadable.get(&path) {
                inventory.record_failure(fallback, path.clone(), None, *reason, message.clone());
                continue;
            }
            let definition = definitions[&path].clone();
            let groups = definition
                .raw
                .service_types
                .as_ref()
                .unwrap_or(&fallback)
                .clone();
            let unknown = groups
                .iter()
                .filter(|name| !supported.contains(*name))
                .collect::<Vec<_>>();
            if groups.is_empty() || (inventory.config.validate_group_names && !unknown.is_empty()) {
                let mut affected = groups
                    .iter()
                    .filter(|name| supported.contains(*name))
                    .cloned()
                    .collect::<Vec<_>>();
                affected.extend(fallback);
                inventory.record_failure(
                    affected,
                    path.clone(),
                    Some(definition.raw.id.clone()),
                    ServiceCatalogFailureReason::Invalid,
                    format!(
                        "Unknown or missing service_types {:?} in {} (manifest {})",
                        groups,
                        path.display(),
                        source.manifest_path.display()
                    ),
                );
                continue;
            }
            if let Err(error) = definition.raw.validate_identity() {
                inventory.record_failure(
                    groups,
                    path.clone(),
                    Some(definition.raw.id.clone()),
                    ServiceCatalogFailureReason::Invalid,
                    format!(
                        "Invalid service YAML {} (manifest {}): {error:#}",
                        path.display(),
                        source.manifest_path.display()
                    ),
                );
                continue;
            }
            for group in groups {
                let registrations = inventory.registrations.entry(group.clone()).or_default();
                if let Some(existing) = registrations
                    .iter()
                    .find(|entry| entry.source.id == definition.raw.id)
                {
                    if existing.source.path == path
                        && existing.source.default_enabled == source.enabled
                    {
                        continue;
                    }
                    let message = format!("Conflicting registration {group}/{}: {} (manifest {}, enabled={}) and {} (manifest {}, enabled={})",
                        definition.raw.id, existing.source.path.display(), existing.manifest_path.display(), existing.source.default_enabled,
                        path.display(), source.manifest_path.display(), source.enabled);
                    inventory.record_failure(
                        vec![group],
                        path.clone(),
                        Some(definition.raw.id.clone()),
                        ServiceCatalogFailureReason::Duplicate,
                        message,
                    );
                    continue;
                }
                registrations.push(ServiceRegistration {
                    source: ScraperSourceDescriptor {
                        service_store_id: group,
                        id: definition.raw.id.clone(),
                        path: path.clone(),
                        default_enabled: source.enabled,
                        parameters: Vec::new(),
                    },
                    manifest_path: source.manifest_path.clone(),
                    definition: definition.clone(),
                });
            }
        }
        Ok(inventory)
    }

    /// Returns every registration in one group, including disabled definitions, in manifest order.
    ///
    /// # Arguments
    /// * `group` - Composition-supported group to project.
    pub fn registrations(&self, group: &str) -> &[ServiceRegistration] {
        self.registrations
            .get(group)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// Returns source and manifest failures affecting one group, including root-level failures.
    ///
    /// # Arguments
    /// * `group` - Group whose attributed diagnostics are requested.
    pub fn failures<'a>(
        &'a self,
        group: &'a str,
    ) -> impl Iterator<Item = &'a ServiceCatalogFailure> + 'a {
        self.failures
            .iter()
            .filter(move |(groups, _)| groups.is_empty() || groups.iter().any(|name| name == group))
            .map(|(_, failure)| failure)
    }

    /// Checks whether one supported group may be registered without changing other groups.
    ///
    /// # Arguments
    /// * `group` - Composition-supported group to validate.
    ///
    /// # Errors
    /// Returns unsupported-group, invalid-source, manifest and conflict errors. Missing YAML
    /// files remain catalog diagnostics and do not prevent runtime registration.
    pub fn validate_group(&self, group: &str) -> Result<()> {
        anyhow::ensure!(
            self.config.groups.iter().any(|entry| entry.name == group),
            "Unsupported service group: {group}"
        );
        if let Some(failure) = self
            .failures(group)
            .find(|failure| failure.reason != ServiceCatalogFailureReason::Missing)
        {
            anyhow::bail!("{}", failure.message);
        }
        Ok(())
    }

    /// Projects a tolerant administration catalog without reading or parsing files again.
    ///
    /// # Arguments
    /// * `group` - Group whose definitions and attributed failures are requested.
    pub fn catalog(&self, group: &str) -> ServiceCatalogLoad {
        ServiceCatalogLoad {
            entries: self
                .registrations(group)
                .iter()
                .map(|entry| {
                    let raw = &entry.definition.raw;
                    ScraperServiceCatalogEntry {
                        source: entry.source.clone(),
                        manifest_path: entry.manifest_path.clone(),
                        title: raw.title.clone(),
                        logo: raw.logo.clone(),
                        description: raw.description.clone(),
                        credentials: raw.credentials.clone(),
                        metadata: raw.metadata.clone(),
                        constants: raw.constants.clone(),
                        parameters: raw.parameters.clone(),
                    }
                })
                .collect(),
            failures: self.failures(group).cloned().collect(),
        }
    }

    fn record_failure(
        &mut self,
        groups: Vec<String>,
        path: PathBuf,
        id: Option<String>,
        reason: ServiceCatalogFailureReason,
        message: String,
    ) {
        self.failures.push((
            groups,
            ServiceCatalogFailure {
                path,
                id,
                reason,
                message,
            },
        ));
    }
}

mod manifest;

/// Expands a legacy manifest through the common resolver while preserving relative source paths.
///
/// # Arguments
/// * `path` - Manifest path, interpreted relative to the process directory by this legacy API.
///
/// # Errors
/// Returns any manifest expansion error, including errors in imported branches.
pub(crate) fn resolve_manifest_source_entries(
    path: &Path,
) -> Result<Vec<super::scraper_agregator::ScraperAggregatorSourceEntry>> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let config = ServiceInventoryConfig {
        manifest_path: path.to_string_lossy().into_owned(),
        groups: Vec::new(),
        validate_group_names: false,
    };
    let expanded = manifest::expand(&config)?;
    if let Some(failure) = expanded.failures.first() {
        anyhow::bail!("{}", failure.message);
    }
    let base = path.parent().unwrap_or(Path::new(""));
    expanded
        .sources
        .into_iter()
        .map(|source| {
            Ok(super::scraper_agregator::ScraperAggregatorSourceEntry {
                path: source
                    .path
                    .strip_prefix(base)?
                    .to_string_lossy()
                    .replace('\\', "/"),
                enabled: source.enabled,
                parameters: Vec::new(),
            })
        })
        .collect()
}
