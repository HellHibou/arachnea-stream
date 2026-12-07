//! Named query execution retaining recoverable enrichment diagnostics.

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::Result;

use super::super::{RootFetchOutcome, ScraperDataNode};
use super::ScraperQueryCollection;

impl ScraperQueryCollection {
    /// Executes a named query and forwards recoverable optional-query diagnostics.
    ///
    /// # Arguments
    /// * `query_name` - Named primary query.
    /// * `params` - Runtime parameters merged over collection defaults.
    /// * `media_types` - Optional query capability filter.
    /// * `filters` - Optional row filters.
    /// * `fragment` - Incoming source validator.
    /// * `yaml_hash` - Owning source configuration hash.
    /// * `diagnostics` - Per-execution sink for recoverable enrichment failures.
    ///
    /// # Errors
    /// Primary query failures and invalid defaults remain fatal.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_query_collecting_diagnostics(
        &self,
        query_name: &str,
        params: &HashMap<String, String>,
        media_types: Option<&Vec<String>>,
        filters: Option<&HashMap<String, Vec<String>>>,
        fragment: Option<&str>,
        yaml_hash: &str,
        diagnostics: &Mutex<Vec<String>>,
    ) -> Result<(
        Vec<HashMap<String, ScraperDataNode>>,
        Option<RootFetchOutcome>,
    )> {
        let mut params = self.build_execution_params(params);
        params
            .entry("source".into())
            .or_insert_with(|| self.name.clone());
        match self.queries.get(query_name) {
            Some(query) if media_types.is_none_or(|types| query.is_media_type(types)) => {
                query
                    .execute_query_collecting_diagnostics(
                        &params,
                        filters,
                        fragment,
                        yaml_hash,
                        diagnostics,
                    )
                    .await
            }
            _ => Ok((Vec::new(), None)),
        }
    }
}
