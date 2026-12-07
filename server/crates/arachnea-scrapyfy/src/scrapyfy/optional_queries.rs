//! Request-scoped recovery for explicitly optional enrichment sub-queries.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Shared diagnostics and lazy total enrichment deadline for one source execution.
#[derive(Default)]
pub struct OptionalQueryState {
    messages: Mutex<Vec<String>>,
    deadline: OnceLock<tokio::time::Instant>,
}

impl OptionalQueryState {
    /// Returns the shared deadline, starting the budget at the first enrichment.
    pub(crate) fn deadline(&self) -> tokio::time::Instant {
        *self.deadline.get_or_init(|| {
            tokio::time::Instant::now() + Duration::from_millis(crate::QUERY_ENRICHMENT_TIMEOUT_MS)
        })
    }

    /// Records a recoverable failure without logging response payloads.
    ///
    /// # Arguments
    /// * `query` - Failing sub-query name.
    /// * `reason` - Contextual execution failure or deadline diagnostic.
    pub(crate) fn record(&self, query: &str, reason: impl std::fmt::Display) {
        self.messages
            .lock()
            .unwrap()
            .push(format!("optional enrichment `{query}` failed: {reason}"));
    }

    /// Checks rows, explicit array items and repeated scalar slots in a fetched subtree.
    ///
    /// # Arguments
    /// * `rows` - Staged rows that have not yet been committed to the parent.
    ///
    /// # Errors
    /// Rejects results exceeding the generic enrichment item budget.
    pub(crate) fn check_items(&self, rows: &[super::ScraperDataNode]) -> anyhow::Result<()> {
        fn count(node: &super::ScraperDataNode) -> usize {
            node.items
                .len()
                .saturating_add(node.values.len().saturating_sub(1))
                .saturating_add(
                    node.items
                        .iter()
                        .map(count)
                        .fold(0usize, usize::saturating_add),
                )
                .saturating_add(
                    node.children
                        .values()
                        .map(count)
                        .fold(0usize, usize::saturating_add),
                )
        }
        anyhow::ensure!(
            rows.len()
                .saturating_add(rows.iter().map(count).fold(0usize, usize::saturating_add))
                <= crate::QUERY_ENRICHMENT_MAX_ITEMS,
            "enrichment item budget exceeded"
        );
        Ok(())
    }

    /// Removes accumulated recoverable diagnostics after execution.
    pub(crate) fn take(&self) -> Vec<String> {
        self.messages.lock().unwrap().drain(..).collect()
    }
}
