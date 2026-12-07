//! Generic identity joins and half-open interval filtering for nested arrays.

use std::collections::{HashMap, HashSet};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use super::node_helpers::{get_node, get_node_mut};
use super::{ScraperDataNode, ScraperPostProcessContext};

/// Explicit left-join field paths; unmatched base items are retained.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinItems {
    /// Path of the base array.
    pub source: String,
    /// Direct identity field on each base item.
    pub key: String,
    /// Path of the enrichment array.
    pub enrichment: String,
    /// Direct foreign identity field on each enrichment item.
    pub foreign_key: String,
    /// Direct array field receiving matching items on each base item.
    pub target: String,
}

/// Interval normalization paths with explicit timestamp and metadata fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormalizeIntervals {
    /// Path of the base array.
    pub source: String,
    /// Direct interval-array field on each base item.
    pub nested_source: String,
    /// Required nonblank title field on each interval.
    pub title: String,
    /// Optional provider identity, falling back to the start within each base item.
    pub key: String,
    /// Integral Unix-second start field.
    pub start: String,
    /// Optional integral Unix-second end field.
    pub end: String,
}

fn scalar<'a>(item: &'a ScraperDataNode, name: &str) -> Option<&'a str> {
    item.children.get(name)?.trimmed_value()
}

impl JoinItems {
    /// Rejects empty join field names at configuration loading.
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            [
                &self.source,
                &self.key,
                &self.enrichment,
                &self.foreign_key,
                &self.target
            ]
            .iter()
            .all(|v| !v.trim().is_empty()),
            "join_items requires nonempty field names"
        );
        Ok(())
    }

    /// Appends matching enrichment rows without creating or removing base items.
    ///
    /// # Arguments
    /// * `root` - Extracted query tree containing both arrays.
    pub(super) fn apply(&self, root: &mut ScraperDataNode) {
        let mut groups: HashMap<String, Vec<ScraperDataNode>> = HashMap::new();
        if let Some(enrichment) = get_node(root, &self.enrichment) {
            for item in &enrichment.items {
                if let Some(key) = scalar(item, &self.foreign_key) {
                    groups.entry(key.into()).or_default().push(item.clone());
                }
            }
        }
        if let Some(base) = get_node_mut(root, &self.source) {
            for item in &mut base.items {
                let key = scalar(item, &self.key).map(str::to_owned);
                if let Some(additions) = key.and_then(|key| groups.get(&key)) {
                    let target = item.children.entry(self.target.clone()).or_default();
                    target.output_type = Some(crate::ScraperOutputType::ObjectArray);
                    target.items.extend(additions.iter().cloned());
                }
            }
        }
    }
}

impl NormalizeIntervals {
    /// Rejects empty interval field names at configuration loading.
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            [
                &self.source,
                &self.nested_source,
                &self.title,
                &self.key,
                &self.start,
                &self.end
            ]
            .iter()
            .all(|v| !v.trim().is_empty()),
            "normalize_intervals requires nonempty field names"
        );
        Ok(())
    }

    /// Validates, deduplicates, sorts and restricts intervals without removing base items.
    ///
    /// # Arguments
    /// * `root` - Extracted base array with explicitly declared interval fields.
    /// * `context` - Runtime parameters containing numeric `start` and `end` bounds.
    ///
    /// # Errors
    /// Missing or invalid window parameters are configuration/execution errors.
    pub(super) fn apply(
        &self,
        root: &mut ScraperDataNode,
        context: &ScraperPostProcessContext<'_>,
    ) -> Result<()> {
        let start = context
            .params
            .get("start")
            .context("normalize_intervals requires start")?
            .parse::<i64>()?;
        let end = context
            .params
            .get("end")
            .context("normalize_intervals requires end")?
            .parse::<i64>()?;
        crate::scrapyfy::temporal::validate_window(start, end)?;
        let Some(base) = get_node_mut(root, &self.source) else {
            return Ok(());
        };
        for item in &mut base.items {
            let Some(intervals) = item.children.get_mut(&self.nested_source) else {
                continue;
            };
            for interval in &mut intervals.items {
                if interval.children.get(&self.end).is_some_and(|node| {
                    node.values.is_empty() && node.items.is_empty() && node.children.is_empty()
                }) {
                    interval.children.remove(&self.end);
                }
            }
            let mut seen = HashSet::new();
            intervals.items.retain(|entry| {
                let Some(from) = scalar(entry, &self.start)
                    .and_then(|v| v.parse::<i64>().ok())
                    .filter(|v| chrono::DateTime::from_timestamp(*v, 0).is_some())
                else {
                    return false;
                };
                if scalar(entry, &self.title).is_none() {
                    return false;
                }
                let to = scalar(entry, &self.end).and_then(|v| v.parse::<i64>().ok());
                if entry.children.contains_key(&self.end)
                    && to.is_none_or(|v| {
                        v <= from || chrono::DateTime::from_timestamp(v, 0).is_none()
                    })
                {
                    return false;
                }
                if from >= end || to.map_or(from < start, |to| to <= start) {
                    return false;
                }
                let key = scalar(entry, &self.key)
                    .map(|key| format!("key:{key}"))
                    .unwrap_or_else(|| format!("start:{from}"));
                seen.insert(key)
            });
            for interval in &mut intervals.items {
                for name in [&self.start, &self.end] {
                    if let Some(node) = interval.children.get_mut(name) {
                        node.output_type = Some(crate::ScraperOutputType::Number);
                    }
                }
            }
            intervals.items.sort_by_key(|entry| {
                scalar(entry, &self.start).and_then(|v| v.parse::<i64>().ok())
            });
        }
        Ok(())
    }
}
