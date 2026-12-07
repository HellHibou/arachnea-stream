//! Common configuration types and defaults for all scraper query types.
//!
//! This module provides shared types and utilities used by both HTML and JSON
//! scraper configurations to reduce code duplication and ensure consistency.

use anyhow::Result;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::HashMap;

use crate::scrapyfy::query_helpers::{self, QueryTemplateParamMapping};
use crate::scrapyfy::scraper_html::entry::HtmlScraperSelectMode;
use crate::scrapyfy::{PreProcessAction, ScraperAction, ScraperHttpConfig, ScraperPostProcess};

/// Endpoint identity and media types supplied to JSON and text query constructors.
///
/// Strings remain borrowed until the constructor copies them into its runtime query;
/// the existing media-type vector moves into the query without cloning.
pub struct QueryEndpoint<'a> {
    /// Query identifier used to find the query within its collection.
    pub name: &'a str,
    /// Resolved source base URL, also exposed to templates as `{base_url}`.
    pub base_url: &'a str,
    /// Media types produced by the query, moved into the runtime configuration.
    pub media_types: Vec<String>,
    /// URL template used to construct requests for this query.
    pub query_url: &'a str,
}

/// Explicit concurrency limits for a programmatically constructed JSON query.
///
/// Every limit must be greater than zero; the query constructor validates them
/// after validating its row pointer. No defaults or normalization are applied here.
#[derive(Clone, Copy)]
pub struct JsonQueryConcurrency {
    /// Maximum number of sibling sub-queries executed together.
    pub sibling_sub_query_concurrency: usize,
    /// Maximum number of sub-query contexts executed together.
    pub sub_query_context_concurrency: usize,
    /// Maximum number of follow-up HTTP requests executed together.
    pub sub_query_fetch_concurrency: usize,
}

// ---------------------------------------------------------------------------
// Default value helpers
// ---------------------------------------------------------------------------

/// Defaults to [`HtmlScraperSelectMode::All`].
pub fn default_select_mode() -> HtmlScraperSelectMode {
    crate::SCRAPER_DEFAULT_SELECT_MODE
}

/// Defaults to [`ScraperRequestMethod::Get`].
pub fn default_request_method() -> ScraperRequestMethod {
    crate::SCRAPER_DEFAULT_REQUEST_METHOD
}

// ---------------------------------------------------------------------------
// HTTP request types
// ---------------------------------------------------------------------------

/// Supported HTTP methods for scraper requests.
///
/// Defines the HTTP methods that can be used when making requests to scrape data.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScraperRequestMethod {
    /// GET request.
    ///
    /// Used for retrieving data without side effects.
    Get,
    /// POST request.
    ///
    /// Used for sending data to the server, typically for form submissions or API calls.
    Post,
}

impl Default for ScraperRequestMethod {
    fn default() -> Self {
        crate::SCRAPER_DEFAULT_REQUEST_METHOD
    }
}

impl ScraperRequestMethod {
    /// Converts this enum variant into the corresponding [`http::Method`].
    ///
    /// # Returns
    ///
    /// The equivalent `http::Method` for use with HTTP clients.
    /// - [`ScraperRequestMethod::Get`] → `http::Method::GET`
    /// - [`ScraperRequestMethod::Post`] → `http::Method::POST`
    pub fn as_http_method(self) -> http::Method {
        match self {
            Self::Get => http::Method::GET,
            Self::Post => http::Method::POST,
        }
    }
}

/// Raw configuration definition of one header added to a scraper request.
///
/// This is the YAML deserialization format for header definitions.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScraperRequestHeaderRaw {
    /// Header name.
    ///
    /// The name of the HTTP header (e.g., "Authorization", "User-Agent").
    pub name: String,

    /// Optional JSON pointer selecting the header value.
    ///
    /// When set, the header value is extracted from the context using this JSON pointer.
    /// If `None`, the header value must be provided via other means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<String>,

    /// Selection mode for the header pointer.
    ///
    /// Determines whether to use the first match or all matches from the pointer:
    /// - [`HtmlScraperSelectMode::First`]: Only the first matching value.
    /// - [`HtmlScraperSelectMode::All`]: All matching values (joined with ", ").
    #[serde(default = "default_select_mode")]
    pub select: HtmlScraperSelectMode,

    /// Actions applied to the header value.
    ///
    /// A pipeline of transformations applied to the resolved header value before
    /// it's added to the HTTP request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ScraperAction>,
}

/// Runtime definition of one header added to a scraper request.
///
/// This is the validated, runtime representation of a header after processing
/// the raw YAML configuration.
#[derive(Clone, Debug)]
pub struct ScraperRequestHeader {
    /// Header name.
    ///
    /// The name of the HTTP header.
    pub name: String,

    /// Optional JSON pointer selecting the header value.
    pub pointer: Option<String>,

    /// Selection mode for the header pointer.
    pub select: HtmlScraperSelectMode,

    /// Actions applied to the header value.
    pub actions: Vec<ScraperAction>,
}

impl ScraperRequestHeader {
    /// Validates every action against the header-level contract.
    ///
    /// # Arguments
    ///
    /// * `name` - Header name used in diagnostic messages.
    /// * `actions` - Actions to validate.
    ///
    /// # Errors
    ///
    /// Returns an error if any action fails validation for the header context.
    pub fn validate_actions(name: &str, actions: &[ScraperAction]) -> Result<()> {
        for action in actions {
            action.validate(name, "header")?;
        }
        Ok(())
    }

    /// Resolves this header's value from the context row and template parameters.
    ///
    /// Returns `None` when the resolved value is empty.
    ///
    /// # Arguments
    ///
    /// * `row` - Parent JSON value used for pointer resolution.
    /// * `params` - Runtime template parameters.
    /// * `request_url` - URL of the parent request for action pipelines.
    pub fn resolve(
        &self,
        row: &serde_json::Value,
        params: &HashMap<String, String>,
        request_url: &str,
    ) -> Option<(String, String)> {
        use crate::scrapyfy::scraper_json::entry::{json_value_to_strings, select_json_values};

        let mut values = Vec::new();

        for selected in select_json_values(row, self.pointer.as_deref(), self.select) {
            let mut selected_values = json_value_to_strings(selected);
            for action in &self.actions {
                selected_values =
                    action.apply(&None, selected_values, params, request_url, None, None);
            }
            values.extend(selected_values);
        }

        let resolved_values: Vec<String> = values
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect();

        if resolved_values.is_empty() {
            return None;
        }

        Some((self.name.clone(), resolved_values.join(", ")))
    }
}

impl TryFrom<ScraperRequestHeaderRaw> for ScraperRequestHeader {
    type Error = anyhow::Error;

    /// Converts a raw YAML header definition into a validated runtime header.
    ///
    /// # Arguments
    ///
    /// * `config` - Cache sizing and directory configuration used to construct the server-side cache.
    ///
    /// # Errors
    ///
    /// Returns an error if the header name is empty or actions fail validation.
    fn try_from(config: ScraperRequestHeaderRaw) -> Result<Self> {
        let ScraperRequestHeaderRaw {
            name,
            pointer,
            select,
            actions,
        } = config;

        if name.trim().is_empty() {
            anyhow::bail!("Invalid scraper header: name cannot be empty");
        }

        ScraperRequestHeader::validate_actions(&name, &actions)?;

        Ok(Self {
            name,
            pointer,
            select,
            actions,
        })
    }
}

impl From<&ScraperRequestHeader> for ScraperRequestHeaderRaw {
    /// Converts a runtime header back into its raw YAML-compatible representation.
    ///
    /// # Arguments
    ///
    /// * `header` - Request-header definition converted between runtime and raw configuration representations.
    fn from(header: &ScraperRequestHeader) -> Self {
        Self {
            name: header.name.clone(),
            pointer: header.pointer.clone(),
            select: header.select,
            actions: header.actions.clone(),
        }
    }
}

impl Serialize for ScraperRequestHeader {
    /// Serializes the header through its raw YAML representation.
    ///
    /// # Arguments
    ///
    /// * `serializer` - Serde serializer receiving the raw or typed representation.
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        ScraperRequestHeaderRaw::from(self).serialize(serializer)
    }
}

// ---------------------------------------------------------------------------
// Sub-query configuration
// ---------------------------------------------------------------------------

/// Common configuration fields shared by all sub-query types (HTML, JSON).
///
/// Used in [`crate::scrapyfy::scraper_json::config::EntrySubQueryRaw`] variants
/// to reduce code duplication.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SubQueryCommon {
    /// Whether failures are recoverable when this query is used as an enrichment.
    #[serde(default)]
    pub optional: bool,
    /// Transformations applied to the HTTP response body before parsing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_process: Vec<PreProcessAction>,

    /// Post-processing steps applied to each extracted row.
    ///
    /// These steps transform and process the extracted data after extraction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_process: Vec<ScraperPostProcess>,

    /// Optional pointer selecting the context rows that seed follow-up requests.
    ///
    /// When set, the sub-query will iterate over each context row matching this pointer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_pointer: Option<String>,

    /// Selection mode for the context pointer.
    ///
    /// Determines whether to use the first match or all matches:
    /// - [`HtmlScraperSelectMode::First`]: Only the first matching context.
    /// - [`HtmlScraperSelectMode::All`]: All matching contexts.
    #[serde(default = "default_select_mode")]
    pub context_select: HtmlScraperSelectMode,

    /// Filters applied to the context row before issuing the follow-up request.
    ///
    /// Format: `{"field_name": ["allowed_value_1", "allowed_value_2", ...]}`.
    /// The sub-query is only executed if the context row's field values match.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub filters: HashMap<String, Vec<String>>,

    /// Filters applied to the fetched rows (after the HTTP response).
    ///
    /// Format: `{"field_name": ["allowed_value_1", "allowed_value_2", ...]}`.
    /// Only rows with matching field values are kept.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub row_filters: HashMap<String, Vec<String>>,

    /// Path where the sub-query result is nested (default: root level).
    ///
    /// Path format: `"parent>child>grandchild"` creates nested objects.
    /// `None` means results are merged at the top level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,

    /// Pointer selecting the request URL from the context row.
    ///
    /// JSON pointer used to extract the request URL from the context row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_pointer: Option<String>,

    /// Selection mode for the request pointer.
    ///
    /// Determines whether to use the first match or all matches:
    /// - [`HtmlScraperSelectMode::First`]: Only the first matching URL.
    /// - [`HtmlScraperSelectMode::All`]: All matching URLs.
    #[serde(default = "default_select_mode")]
    pub request_select: HtmlScraperSelectMode,

    /// Actions applied to the selected request URLs.
    ///
    /// Transformations applied to the extracted URLs before making the request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_actions: Vec<ScraperAction>,

    /// Actions building the request body for an HTML follow-up request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_body_actions: Vec<ScraperAction>,

    /// HTTP method used for the follow-up request.
    ///
    /// Either GET or POST.
    #[serde(default = "default_request_method")]
    pub request_method: ScraperRequestMethod,

    /// HTTP headers attached to the follow-up request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_headers: Vec<ScraperRequestHeaderRaw>,

    /// HTTP client configuration for the follow-up request.
    ///
    /// Settings like user agent, max redirects, timeouts, etc.
    #[serde(default, skip_serializing_if = "ScraperHttpConfig::is_empty")]
    pub http: ScraperHttpConfig,
}

impl SubQueryCommon {
    /// Propagates the parent HTTP configuration into this sub-query's HTTP config.
    ///
    /// # Arguments
    ///
    /// * `parent_http` - HTTP configuration inherited from the parent query.
    pub fn apply_parent_http(&mut self, parent_http: &ScraperHttpConfig) {
        self.http = parent_http.merge(&self.http);
    }

    /// Resolves collection-level placeholders in this sub-query's HTTP config.
    ///
    /// # Arguments
    ///
    /// * `scraper_type` - Type of scraper for diagnostic messages.
    /// * `parent_name` - Parent query name used in diagnostic messages.
    /// * `params` - Collection-level template parameters.
    ///
    /// # Errors
    ///
    /// Returns an error if a required placeholder is missing from `params`.
    pub fn resolve_collection_params(
        &mut self,
        scraper_type: &str,
        parent_name: &str,
        params: &HashMap<String, String>,
    ) -> Result<()> {
        self.http
            .resolve_collection_params(scraper_type, parent_name, params)
    }
}

// ---------------------------------------------------------------------------
// Query configuration
// ---------------------------------------------------------------------------

/// Common configuration fields shared by all scraper query types (HTML, JSON).
///
/// This struct contains fields that are identical between HTML and JSON scrapers,
/// reducing code duplication and ensuring consistency.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScraperQueryCommon {
    /// Whether failures are recoverable when this query is used as an enrichment.
    #[serde(default)]
    pub optional: bool,
    /// Query identifier used as the lookup key in a collection.
    ///
    /// This is the name assigned in the YAML configuration.
    pub name: String,

    /// Base URL of the source, also available as `{base_url}` in templates.
    ///
    /// The root URL of the source being scraped.
    pub base_url: String,

    /// Resolved base URL after collection-level placeholder substitution.
    ///
    /// This is not serialized; it's computed at runtime from `base_url` and collection parameters.
    #[serde(skip)]
    pub resolved_base_url: Option<String>,

    /// Content types this query produces.
    ///
    /// Used for filtering queries based on requested media types.
    pub media_types: Option<Vec<String>>,

    /// URL template used to build the request.
    ///
    /// This template is formatted with runtime parameters to build the actual request URL.
    pub query_url: String,

    /// Actions applied to the resolved query URL before the HTTP call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_url_actions: Vec<ScraperAction>,

    /// HTTP method used to issue the request.
    ///
    /// Either GET or POST.
    #[serde(default = "default_request_method")]
    pub request_method: ScraperRequestMethod,

    /// Optional JSON pointer selecting the request body from runtime params.
    ///
    /// When set, the request body is extracted from the specified JSON pointer
    /// in the runtime parameters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_body_pointer: Option<String>,

    /// Selection mode for the request body pointer.
    ///
    /// Determines whether to use the first match or all matches:
    /// - [`HtmlScraperSelectMode::First`]: Only the first matching value.
    /// - [`HtmlScraperSelectMode::All`]: All matching values.
    #[serde(default = "default_select_mode")]
    pub request_body_select: HtmlScraperSelectMode,

    /// Actions applied to the request body before the HTTP call.
    ///
    /// Transformations applied to the request body before sending it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_body_actions: Vec<ScraperAction>,

    /// HTTP headers attached to the request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub request_headers: Vec<ScraperRequestHeaderRaw>,

    /// HTTP client configuration (mode, user agent, max redirects).
    ///
    /// Settings like client mode, user agent, max redirects, etc.
    #[serde(default, skip_serializing_if = "ScraperHttpConfig::is_empty")]
    pub http: ScraperHttpConfig,

    /// Source-to-target parameter mappings applied before template resolution.
    ///
    /// These mappings transform source parameter names to target parameter names
    /// before templates are resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query_param_mappings: Vec<QueryTemplateParamMapping>,

    /// Optional group field whose items should become query rows.
    ///
    /// When set, items from the specified field are hoisted to become individual rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_item_field: Option<String>,

    /// Transformations applied to the HTTP response body before parsing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_process: Vec<PreProcessAction>,

    /// Post-processing steps applied to each extracted row.
    ///
    /// These steps transform and process the extracted data after extraction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_process: Vec<ScraperPostProcess>,
}

impl ScraperQueryCommon {
    /// Returns the query name used as the lookup key in a collection.
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Resolves collection-level placeholders used by this query config.
    ///
    /// # Arguments
    ///
    /// * `scraper_type` - Type of scraper ("HTML query", "JSON query", etc.) for diagnostics.
    /// * `params` - Collection-level template parameters.
    ///
    /// # Errors
    ///
    /// Returns an error if a required placeholder is missing from `params`.
    pub fn resolve_collection_params(
        &mut self,
        scraper_type: &str,
        params: &HashMap<String, String>,
    ) -> Result<()> {
        self.resolved_base_url = Some(query_helpers::resolve_required_template(
            scraper_type,
            &self.name,
            "base_url",
            &self.base_url,
            params,
        )?);
        self.http
            .resolve_collection_params(scraper_type, &self.name, params)?;
        Ok(())
    }

    /// Merges the collection-level HTTP configuration into this query's own config.
    ///
    /// # Arguments
    ///
    /// * `collection_http` - HTTP configuration inherited from the parent collection.
    pub fn apply_collection_http(&mut self, collection_http: &ScraperHttpConfig) {
        self.http = collection_http.merge(&self.http);
    }
}
