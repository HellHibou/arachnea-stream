//! Reapplies declared field constraints after sub-queries and generated items.

use super::*;

/// Applies non-null declarations to extracted and post-processed objects.
///
/// Generated items inherit the same child declarations as extracted items.
/// Missing nullable parents are left untouched; empty arrays never gain fake items.
///
/// # Arguments
/// * `entries` - YAML field declarations for this object.
/// * `root` - Output object whose field constraints are being finalized.
pub(super) fn apply_entry_constraints(
    entries: &[&dyn ScraperEntrySpec],
    root: &mut ScraperDataNode,
) {
    for entry in entries {
        let path: Vec<&str> = entry
            .name()
            .split('>')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if path.is_empty() {
            continue;
        }
        if !entry.nullable() {
            let node = walk_mut(root, &path);
            node.nullable = false;
            if node.output_type.is_none() {
                node.output_type = entry.output_type();
            }
        }
        let Some(node) = get_node_mut(root, &path) else {
            continue;
        };
        let children = entry.sub_entries();
        if children.is_empty() {
            continue;
        }
        if node.output_type == Some(ScraperOutputType::ObjectArray) || !node.items.is_empty() {
            for item in &mut node.items {
                apply_entry_constraints(&children, item);
            }
        } else if node.output_type == Some(ScraperOutputType::Object) && !node.children.is_empty() {
            apply_entry_constraints(&children, node);
        }
    }
}
