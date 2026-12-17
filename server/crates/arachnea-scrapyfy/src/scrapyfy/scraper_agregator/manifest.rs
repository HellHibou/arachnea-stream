//! Recursive source manifest expansion with cycle detection.

use super::*;

/// Resolves every source declared by a services manifest into a flattened list,
/// following recursive imports in depth-first declaration order.
///
/// # Arguments
///
/// * `config_path` - Path to the top-level JSON manifest.
///
/// # Returns
///
/// The flattened [`ScraperAggregatorSourceEntry`] list. Each entry keeps its
/// `enabled` state and parameters, and its `path` is resolved relative to the
/// directory containing `config_path`.
///
/// # Errors
///
/// Returns an error when the manifest itself, an imported JSON manifest, or
/// their content is missing or invalid. Error messages name the parent manifest
/// and the offending entry or import path.
pub fn resolve_manifest_sources(
    config_path: impl AsRef<Path>,
) -> Result<Vec<ScraperAggregatorSourceEntry>> {
    super::super::service_inventory::resolve_manifest_source_entries(config_path.as_ref())
}

#[cfg(test)]
#[path = "../../../tests/scrapyfy/scraper_agregator/manifest.rs"]
mod tests;
