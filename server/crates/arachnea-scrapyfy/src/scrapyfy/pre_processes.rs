//! Transformations applied to an HTTP response body before parsing and validation.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A transformation applied to a response body before it is parsed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PreProcessAction {
    /// Decodes one JSON literal following a marker without executing surrounding script.
    ExtractJson {
        /// Literal marker before the first JSON value; empty selects the response start.
        #[serde(default)]
        start: String,
        /// Optional JSON Pointer selecting a value from the decoded literal.
        #[serde(default)]
        pointer: String,
        /// Whether the selected value is itself a serialized JSON string.
        #[serde(default)]
        decode_string: bool,
    },
    /// Removes every literal block delimited by `start` and `end`, including both delimiters.
    RemoveTextBlocks {
        /// Literal marker that starts a removed block after `{base_url}` resolution.
        start: String,
        /// Literal marker that ends a removed block after `{base_url}` resolution.
        end: String,
    },
}

impl PreProcessAction {
    /// Validates the action configuration for a query.
    ///
    /// # Arguments
    ///
    /// * `query_name` - Query identifier used for lookup and contextual error messages.
    ///
    /// # Errors
    ///
    /// Returns an error when a delimiter is empty.
    pub fn validate(&self, query_name: &str) -> Result<()> {
        match self {
            Self::ExtractJson { pointer, .. } => {
                anyhow::ensure!(
                    pointer.is_empty() || pointer.starts_with('/'),
                    "extract_json requires an empty pointer or JSON Pointer"
                );
            }
            Self::RemoveTextBlocks { start, end } => {
                if start.is_empty() || end.is_empty() {
                    anyhow::bail!(
                        "Invalid pre_process for query `{query_name}`: remove_text_blocks delimiters cannot be empty"
                    );
                }
            }
        }
        Ok(())
    }

    /// Resolves block delimiters and transforms the response before parsing.
    ///
    /// # Arguments
    ///
    /// * `body` - Response text transformed before parsing, or the payload supplied to the HTTP request.
    /// * `query_name` - Query identifier used for lookup and contextual error messages.
    /// * `base_url` - Source base URL exposed to templates and relative URL resolution.
    /// * `params` - Runtime parameters available to query templates and action pipelines.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty resolved delimiter or an unmatched start marker.
    fn apply(
        &self,
        body: String,
        query_name: &str,
        base_url: &str,
        params: &HashMap<String, String>,
    ) -> Result<String> {
        match self {
            Self::ExtractJson {
                start,
                pointer,
                decode_string,
            } => {
                use anyhow::Context;
                anyhow::ensure!(
                    body.len() <= crate::QUERY_JSON_EXTRACTION_MAX_BYTES,
                    "extract_json response exceeds byte budget for `{query_name}`"
                );
                let offset = if start.is_empty() {
                    0
                } else {
                    body.find(start).with_context(|| {
                        format!("extract_json marker missing for `{query_name}`")
                    })? + start.len()
                };
                let value = serde_json::Deserializer::from_str(body[offset..].trim_start())
                    .into_iter::<serde_json::Value>()
                    .next()
                    .context("extract_json missing literal")?
                    .with_context(|| format!("invalid extract_json literal for `{query_name}`"))?;
                let selected = value
                    .pointer(pointer)
                    .context("extract_json pointer not found")?;
                let selected = if *decode_string {
                    serde_json::from_str(
                        selected
                            .as_str()
                            .context("extract_json decode_string requires a JSON string")?,
                    )?
                } else {
                    selected.clone()
                };
                Ok(serde_json::to_string(&selected)?)
            }
            Self::RemoveTextBlocks { start, end } => {
                let start = resolve_base_url(start, base_url, params);
                let end = resolve_base_url(end, base_url, params);
                if start.is_empty() || end.is_empty() {
                    anyhow::bail!(
                        "Pre-process remove_text_blocks for query `{query_name}` resolved an empty delimiter"
                    );
                }
                remove_text_blocks(body, &start, &end, query_name)
            }
        }
    }
}

/// Applies pre-processing actions in declaration order.
///
/// The `start` and `end` delimiters may use `{base_url}`, resolved from the
/// runtime parameter when present and otherwise from the query base URL.
///
/// # Arguments
///
/// * `body` - HTTP response body to transform.
/// * `actions` - Ordered transformations declared by the query.
/// * `query_name` - Query name used in diagnostics.
/// * `base_url` - Source base URL injected as `{base_url}` when absent from `params`.
/// * `params` - Runtime parameters used to resolve `{base_url}`.
///
/// # Errors
///
/// Returns an error when a resolved delimiter is empty or a configured block
/// starts without a matching end delimiter.
pub fn apply_pre_processes(
    body: String,
    actions: &[PreProcessAction],
    query_name: &str,
    base_url: &str,
    params: &HashMap<String, String>,
) -> Result<String> {
    actions.iter().try_fold(body, |body, action| {
        action.apply(body, query_name, base_url, params)
    })
}

/// Resolves the supported `{base_url}` placeholder without interpreting other
/// literal brace-delimited text in block markers as templates.
///
/// # Arguments
///
/// * `value` - Input value interpreted by this operation.
/// * `base_url` - Source base URL exposed to templates and relative URL resolution.
/// * `params` - Runtime parameters available to query templates and action pipelines.
fn resolve_base_url(value: &str, base_url: &str, params: &HashMap<String, String>) -> String {
    let base_url = params
        .get("base_url")
        .map(String::as_str)
        .unwrap_or(base_url);
    value.replace("{base_url}", base_url)
}

/// Removes literal delimited blocks, returning an error when a start marker has no matching end.
///
/// # Arguments
///
/// * `body` - Response text transformed before parsing, or the payload supplied to the HTTP request.
/// * `start` - Literal start marker of a block removed from the response.
/// * `end` - Literal end marker searched after each start marker.
/// * `query_name` - Query identifier used for lookup and contextual error messages.
///
/// # Errors
///
/// Returns an error when a start marker has no subsequent end marker.
fn remove_text_blocks(body: String, start: &str, end: &str, query_name: &str) -> Result<String> {
    let mut result = String::with_capacity(body.len());
    let mut remaining = body.as_str();

    while let Some(start_index) = remaining.find(start) {
        result.push_str(&remaining[..start_index]);
        let after_start = &remaining[start_index + start.len()..];
        let Some(end_index) = after_start.find(end) else {
            anyhow::bail!(
                "Pre-process remove_text_blocks for query `{query_name}` found its start delimiter without a matching end delimiter"
            );
        };
        remaining = &after_start[end_index + end.len()..];
    }

    result.push_str(remaining);
    Ok(result)
}
