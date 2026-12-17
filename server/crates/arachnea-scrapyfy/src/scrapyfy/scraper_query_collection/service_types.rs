//! Validation of explicit, application-defined service group names.

use anyhow::Result;
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;

/// Deserializes an explicit list while keeping a missing field distinct from an invalid list.
///
/// # Arguments
/// * `deserializer` - Deserializer positioned at a present `service_types` field.
///
/// # Errors
/// Returns an error for a non-list value, an empty list, blank names or duplicates.
pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let groups = Vec::<String>::deserialize(deserializer)?;
    validate(&groups).map_err(serde::de::Error::custom)?;
    Ok(Some(groups))
}

/// Validates an explicit list without restricting names to application-specific groups.
///
/// # Arguments
/// * `groups` - Declared group names in YAML order.
///
/// # Errors
/// Returns an error for an empty list, blank names or duplicate names.
pub(super) fn validate(groups: &[String]) -> Result<()> {
    anyhow::ensure!(!groups.is_empty(), "service_types cannot be empty");
    let mut seen = HashSet::new();
    for group in groups {
        anyhow::ensure!(
            !group.trim().is_empty(),
            "service_types cannot contain blank names"
        );
        anyhow::ensure!(seen.insert(group), "Duplicate service type: {group}");
    }
    Ok(())
}

impl super::ScraperQueryCollectionRaw {
    /// Validates source identity and explicit multitype query names before registration or conversion.
    ///
    /// # Errors
    /// Returns an error for a blank identifier, invalid explicit groups or repeated query names
    /// in a multitype definition. Historical single-type query conversion remains unchanged.
    pub(crate) fn validate_identity(&self) -> Result<()> {
        anyhow::ensure!(!self.id.trim().is_empty(), "Collection id cannot be empty");
        if let Some(groups) = &self.service_types {
            validate(groups)?;
            if groups.len() > 1 {
                let mut names = HashSet::new();
                for query in &self.queries {
                    let name = query.name();
                    anyhow::ensure!(
                        names.insert(name.clone()),
                        "Duplicate query {name} in multitype service {}",
                        self.id
                    );
                }
            }
        }
        Ok(())
    }
}
