//! Polymorphic execution of concrete query definitions.

use super::*;

impl ScraperQueryDefinition {
    /// Executes the query and returns the extracted rows.
    ///
    /// All query types (HTML, JSON, Static) are dispatched through the
    /// unified polymorphic executor `scraper::query_executor::execute_query_items`.
    /// When `result_item_field` is set, the returned rows are flattened by
    /// promoting the group's items to top-level entries.
    ///
    /// # Arguments
    ///
    /// * `params` - Runtime parameters available to query templates and action pipelines.
    /// * `fields_filters` - Field filters applied to produced rows and included in their cache identity.
    pub async fn execute_query(
        &self,
        params: &HashMap<String, String>,
        fields_filters: Option<&HashMap<String, Vec<String>>>,
    ) -> Result<Vec<HashMap<String, ScraperDataNode>>> {
        self.execute_query_with_validation(params, fields_filters, None, "")
            .await
            .map(|(rows, _)| rows)
    }

    /// Executes the query with optional conditional validation of its root request.
    ///
    /// When `client_fragment` is provided, conditional headers (`If-None-Match`
    /// / `If-Modified-Since`) are applied to the source's first request and a
    /// `304` or identical content hash skips parsing entirely.
    ///
    /// # Arguments
    ///
    /// * `params` - Runtime values used to format the query URL template.
    /// * `fields_filters` - Root fields filter list or None.
    /// * `client_fragment` - Client-provided validator fragment for this source.
    /// * `yaml_hash` - Base62 hash of the source YAML document, embedded in
    ///   every outgoing validator fragment.
    ///
    /// # Returns
    ///
    /// The extracted rows alongside the root-fetch outcome, when the query
    /// performed an HTTP fetch.
    ///
    /// # Errors
    ///
    /// Returns an error if query execution fails.
    pub async fn execute_query_with_validation(
        &self,
        params: &HashMap<String, String>,
        fields_filters: Option<&HashMap<String, Vec<String>>>,
        client_fragment: Option<&str>,
        yaml_hash: &str,
    ) -> Result<(
        Vec<HashMap<String, ScraperDataNode>>,
        Option<crate::scrapyfy::RootFetchOutcome>,
    )> {
        let diagnostics = std::sync::Mutex::new(Vec::new());
        let result = self
            .execute_query_collecting_diagnostics(
                params,
                fields_filters,
                client_fragment,
                yaml_hash,
                &diagnostics,
            )
            .await;
        for message in diagnostics.into_inner().unwrap_or_default() {
            tracing::warn!(error = %message, "optional enrichment failed");
        }
        result
    }

    /// Executes one query while retaining recoverable enrichment failures.
    ///
    /// # Arguments
    /// * `params` - Effective runtime template parameters.
    /// * `fields_filters` - Optional output filters.
    /// * `client_fragment` - Validator of the complete result for enriched queries.
    /// * `yaml_hash` - Owning source configuration hash.
    /// * `diagnostics` - Sink for nonfatal optional enrichment errors.
    ///
    /// # Errors
    /// Primary fetch, parsing and output rendering errors remain fatal.
    pub async fn execute_query_collecting_diagnostics(
        &self,
        params: &HashMap<String, String>,
        fields_filters: Option<&HashMap<String, Vec<String>>>,
        client_fragment: Option<&str>,
        yaml_hash: &str,
        diagnostics: &std::sync::Mutex<Vec<String>>,
    ) -> Result<(
        Vec<HashMap<String, ScraperDataNode>>,
        Option<crate::scrapyfy::RootFetchOutcome>,
    )> {
        // Apply query_param_mappings before creating the context
        let (query_ref, result_item_field, execution_params) = match self {
            ScraperQueryDefinition::Html(query) => {
                let mappings = &query.query_param_mappings;
                let base_url = query.base_url();
                let execution_params = crate::scrapyfy::query_helpers::build_query_execution_params(
                    base_url, params, mappings,
                );
                (
                    query as &dyn crate::scrapyfy::scraper::query_trait::ScraperQuery,
                    query.result_item_field(),
                    execution_params,
                )
            }
            ScraperQueryDefinition::Json(query) => {
                let mappings = &query.query_param_mappings;
                let base_url = query.base_url();
                let execution_params = crate::scrapyfy::query_helpers::build_query_execution_params(
                    base_url, params, mappings,
                );
                (
                    query as &dyn crate::scrapyfy::scraper::query_trait::ScraperQuery,
                    query.result_item_field(),
                    execution_params,
                )
            }
            ScraperQueryDefinition::Static(query) => {
                let execution_params =
                    crate::scrapyfy::query_helpers::resolve_nested_template_params(params);
                (
                    query as &dyn crate::scrapyfy::scraper::query_trait::ScraperQuery,
                    query.result_item_field(),
                    execution_params,
                )
            }
            ScraperQueryDefinition::Text(query) => {
                let mappings = &query.query_param_mappings;
                let base_url = query.base_url();
                let execution_params = crate::scrapyfy::query_helpers::build_query_execution_params(
                    base_url, params, mappings,
                );
                (
                    query as &dyn crate::scrapyfy::scraper::query_trait::ScraperQuery,
                    query.result_item_field(),
                    execution_params,
                )
            }
        };

        let dynamic_template_variables =
            std::sync::Mutex::new(crate::scrapyfy::query_helpers::DynamicTemplateVariables::new());
        let mut execution_http_config = query_ref.http_config().clone();
        execution_http_config.resolve_collection_params(
            "runtime query",
            query_ref.name(),
            &execution_params,
        )?;
        let execution_http_client = query_ref.http_client().configured(execution_http_config);
        let optional_state = crate::scrapyfy::optional_queries::OptionalQueryState::default();
        anyhow::ensure!(!query_ref.optional(), "primary queries cannot be optional");
        let enriched = contains_optional(query_ref);
        let validation_slot = crate::scrapyfy::ValidationSlot::new(
            client_fragment.map(str::to_string),
            yaml_hash.to_string(),
        );
        let context = crate::scrapyfy::scraper::query_executor::QueryContext {
            params: &execution_params,
            dynamic_template_variables: &dynamic_template_variables,
            request_url: "",
            response_body: None,
            http_client: &execution_http_client,
            fields_filters,
            parent_response: None,
            validation: if enriched {
                None
            } else {
                Some(&validation_slot)
            },
            optional_state: Some(&optional_state),
        };

        let rows =
            crate::scrapyfy::scraper::query_executor::execute_query_items(query_ref, &context)
                .await?;
        let mut outcome = validation_slot.take();

        let mut rows = match result_item_field {
            Some(result_item_field) => flatten_result_item_field(rows, result_item_field),
            None => rows,
        };
        let messages = optional_state.take();
        if enriched && messages.is_empty() {
            let ordered: Vec<std::collections::BTreeMap<_, _>> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|(key, value)| Ok((key, serde_json::to_value(value)?)))
                        .collect::<Result<_>>()
                })
                .collect::<Result<_>>()?;
            let body = serde_json::to_string(&ordered)?;
            let fragment = crate::scrapyfy::fragment_from_response(yaml_hash, None, None, &body);
            let unchanged = client_fragment == Some(fragment.as_str());
            outcome = Some(crate::scrapyfy::RootFetchOutcome {
                not_modified: unchanged,
                etag_fragment: fragment,
            });
            if unchanged {
                rows.clear();
            }
        }
        if !messages.is_empty() {
            outcome = None;
        }
        diagnostics.lock().unwrap().extend(messages);
        Ok((rows, outcome))
    }
}

/// Finds opt-in dependencies whose responses must participate in final validation.
fn contains_optional(query: &dyn crate::scrapyfy::scraper::ScraperQuery) -> bool {
    fn entries_have_optional(
        entries: Vec<&dyn crate::scrapyfy::scraper::ScraperEntrySpec>,
    ) -> bool {
        entries.into_iter().any(|entry| {
            entry.sub_queries().into_iter().any(contains_optional)
                || entries_have_optional(entry.sub_entries())
        })
    }
    query.optional()
        || query.post_processes().iter().any(|p| {
            matches!(
                p,
                crate::scrapyfy::ScraperPostProcess::JoinItems { .. }
                    | crate::scrapyfy::ScraperPostProcess::NormalizeIntervals { .. }
            )
        })
        || query.sub_queries().into_iter().any(contains_optional)
        || entries_have_optional(query.entries())
}
