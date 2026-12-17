//! Manifest expansion retaining declaration paths, legacy scope and branch diagnostics.

use super::*;
use crate::scraper_agregator::{ScraperAggregatorConfigEntry, ScraperAggregatorSourceEntry};

/// Source inscription with its manifest and inherited compatibility group.
pub(super) struct ManifestSource {
    /// Resolved source or failing manifest path.
    pub path: PathBuf,
    /// Manifest directly declaring the YAML source.
    pub manifest_path: PathBuf,
    /// Compatibility group inherited from the configured branch.
    pub group: Option<String>,
    /// Activation default of this inscription.
    pub enabled: bool,
}

/// Attributed failure retained while unrelated manifest branches keep expanding.
pub(super) struct ManifestFailure {
    /// Resolved source or failing manifest path.
    pub path: PathBuf,
    /// Affected groups; an empty list denotes a root-level failure.
    pub groups: Vec<String>,
    /// Diagnostic naming the failing path and parent import.
    pub message: String,
}

/// Flattened manifest sources and recoverable branch failures.
#[derive(Default)]
pub(super) struct Expansion {
    /// Sources in depth-first declaration order.
    pub sources: Vec<ManifestSource>,
    /// Manifest failures attributed to their branch.
    pub failures: Vec<ManifestFailure>,
}

struct Walker<'a> {
    config: &'a ServiceInventoryConfig,
    root: PathBuf,
    visited: HashSet<(PathBuf, Option<String>)>,
    active: HashSet<PathBuf>,
    expansion: Expansion,
    replaced: HashSet<String>,
}

/// Resolves a resource path without interpreting it relative to the process directory.
///
/// # Arguments
/// * `path` - Absolute path or path relative to the application resource directory.
pub(crate) fn resource_path(path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        arachnea_core::application::get_application_resource_path(&path.to_string_lossy()).into()
    }
}

/// Expands the root, retaining branch failures and attributing legacy YAML to configured groups.
///
/// # Arguments
/// * `config` - Supported manifest branches and any application-selected replacements.
///
/// # Errors
/// Returns an error when the root manifest cannot be read or decoded.
pub(super) fn expand(config: &ServiceInventoryConfig) -> Result<Expansion> {
    let root = resource_path(&config.manifest_path);
    let mut walker = Walker {
        config,
        root: root.clone(),
        visited: HashSet::new(),
        active: HashSet::new(),
        expansion: Expansion::default(),
        replaced: HashSet::new(),
    };
    walker.visit(root, None)?;
    for branch in &config.groups {
        if branch.replacement_path.is_some() && !walker.replaced.contains(&branch.name) {
            walker.expansion.failures.push(ManifestFailure {
                path: walker.root.clone(),
                groups: vec![branch.name.clone()],
                message: format!(
                    "Replacement branch {} for group {} was not imported by {}",
                    branch.manifest_path,
                    branch.name,
                    walker.root.display()
                ),
            });
        }
    }
    Ok(walker.expansion)
}

impl Walker<'_> {
    /// Visits a manifest once per legacy scope and replaces configured branches before expansion.
    fn visit(&mut self, mut path: PathBuf, mut group: Option<String>) -> Result<()> {
        let base = self.root.parent().unwrap_or(Path::new(""));
        for branch in &self.config.groups {
            let branch_path = if branch.manifest_path.is_empty() {
                self.root.clone()
            } else {
                base.join(&branch.manifest_path)
            };
            if identity(&branch_path) == identity(&path) {
                group = Some(branch.name.clone());
                if let Some(replacement) = &branch.replacement_path {
                    path = resource_path(replacement);
                    self.replaced.insert(branch.name.clone());
                }
                break;
            }
        }
        let key = identity(&path);
        if self.active.contains(&key) || !self.visited.insert((key.clone(), group.clone())) {
            tracing::warn!(manifest = %path.display(), "skipping already-imported or cyclic services manifest");
            return Ok(());
        }
        let bytes = std::fs::read(&path)
            .with_context(|| format!("Failed to open manifest file: {}", path.display()))?;
        let entries: Vec<serde_json::Value> = serde_json::from_slice(&bytes)
            .with_context(|| format!("Failed to parse manifest file: {}", path.display()))?;
        self.active.insert(key.clone());
        for (index, raw) in entries.into_iter().enumerate() {
            let result = self.entry(&path, group.clone(), index, raw);
            if let Err(error) = result {
                self.expansion.failures.push(ManifestFailure {
                    path: path.clone(),
                    groups: group.clone().into_iter().collect(),
                    message: format!("{error:#}"),
                });
            }
        }
        self.active.remove(&key);
        Ok(())
    }

    /// Validates and expands one entry while preserving its declaring manifest.
    fn entry(
        &mut self,
        path: &Path,
        group: Option<String>,
        index: usize,
        raw: serde_json::Value,
    ) -> Result<()> {
        let object = raw.as_object().with_context(|| {
            format!(
                "Manifest entry must be a JSON object: {}: entry {index}",
                path.display()
            )
        })?;
        anyhow::ensure!(
            object.contains_key("path") != object.contains_key("import"),
            "Manifest entry must declare exactly one of `path` or `import`: {}: entry {index}",
            path.display()
        );
        let entry: ScraperAggregatorConfigEntry =
            serde_json::from_value(raw).with_context(|| {
                format!(
                    "Failed to parse manifest entry: {}: entry {index}",
                    path.display()
                )
            })?;
        let base = path.parent().unwrap_or(Path::new(""));
        match entry {
            ScraperAggregatorConfigEntry::Source(ScraperAggregatorSourceEntry {
                path: source,
                enabled,
                parameters,
            }) => {
                anyhow::ensure!(parameters.is_empty(), "Manifest {} source {} uses retired parameters; move constants/defaults to its YAML and edit parameters through administration", path.display(), source);
                self.expansion.sources.push(ManifestSource {
                    path: base.join(source),
                    manifest_path: path.to_path_buf(),
                    group,
                    enabled,
                });
            }
            ScraperAggregatorConfigEntry::Import(import) => {
                let child = base.join(&import.import);
                let branch_group = self
                    .config
                    .groups
                    .iter()
                    .find(|branch| {
                        identity(
                            &self
                                .root
                                .parent()
                                .unwrap_or(Path::new(""))
                                .join(&branch.manifest_path),
                        ) == identity(&child)
                    })
                    .map(|branch| branch.name.clone())
                    .or(group);
                if let Err(error) = self.visit(child.clone(), branch_group.clone()) {
                    self.expansion.failures.push(ManifestFailure {
                        path: child,
                        groups: branch_group.into_iter().collect(),
                        message: format!(
                            "Failed to import `{}` from {}: {error:#}",
                            import.import,
                            path.display()
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Compares existing paths canonically and normalizes missing paths lexically for diagnostics.
fn identity(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    normalized.pop();
                }
                component => normalized.push(component.as_os_str()),
            }
        }
        normalized
    })
}
