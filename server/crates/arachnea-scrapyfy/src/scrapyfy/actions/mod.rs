use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping as YamlMapping, Value as YamlValue};
use std::collections::HashMap;
use std::sync::Mutex;

mod aes_cbc_decrypt;
mod base64_decode;
mod build_json;
mod build_nextjs_data_url;
mod build_url;
mod bytes_shift;
mod caesar_shift;
mod exec_js;
mod extract_field;
mod extract_variables;
mod format_text;
mod get_attribut;
mod get_date;
mod get_html;
mod get_request_url;
mod get_response_body;
mod get_text;
mod get_url_host;
mod hex_decode;
mod html_to_text;
mod json_extract_text;
mod map;
mod math_formula;
mod max;
mod normalize_duration;
mod ratio;
mod regex_find_all;
mod regex_replace_all;
mod replace_text;
mod replace_variables;
mod resolve_url;
mod reverse;
mod split;
mod suffix;
mod unpack_packer;

pub use crate::HTTP_PROXY_PUBLIC_PATH_PARAM;

// `GetDateSource` and `GetDateSources` are owned by the `get_date` module
// because every consumer of these types belongs to the `get_date` action.
// Re-export them so the surrounding `ScraperAction` enum can keep naming
// `GetDateSources` directly.
pub use get_date::{GetDateSource, GetDateSources};

/// One value source used by the `build_json` request action.
pub use build_json::{BuildJsonArraySource, BuildJsonField, JsonArrayProjection};

/// Borrowed response inputs available to one extraction action.
pub struct ActionResponse<'a> {
    /// Current response URL used as the base for URL and header templates.
    pub request_url: &'a str,
    /// Current response text exposed to extraction actions, when available.
    pub response_body: Option<&'a str>,
    /// Parsed response supplied to JSON-aware actions, when available.
    pub response_json: Option<&'a serde_json::Value>,
}

/// One `ReplaceAll` post-response action attached to a URL generated through the public proxy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyReplaceAllConfig {
    /// Regular expression applied to the proxied textual response.
    pub pattern: String,
    /// Replacement template supporting regex captures and proxy variables such as `{proxy}`.
    pub replacement: String,
    /// Optional response content types on which the replacement may run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_types: Option<Vec<String>>,
}

/// Redirect-following policy embedded in a generated public proxy URL.
///
/// `true` selects the shared default redirect limit, while a positive integer
/// defines an explicit maximum number of redirects to follow.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProxyFollowRedirects {
    /// Follow redirects with the shared default limit.
    Default(bool),
    /// Follow redirects with an explicit positive limit.
    Limit(usize),
}

impl ProxyFollowRedirects {
    /// Encodes enabled redirect following as `true` or a positive limit; disabled settings return `None`.
    #[cfg(feature = "arachnea-proxy")]
    pub(crate) fn as_json_value(&self) -> Option<serde_json::Value> {
        match self {
            Self::Default(true) => Some(serde_json::Value::Bool(true)),
            Self::Default(false) => None,
            Self::Limit(limit) if *limit > 0 => Some(serde_json::Value::Number((*limit).into())),
            Self::Limit(_) => None,
        }
    }

    /// Rejects a zero redirect limit while allowing either boolean setting.
    fn is_valid(&self) -> bool {
        !matches!(self, Self::Limit(0))
    }
}

/// Ordered extraction steps applied during a scraper extraction pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScraperAction {
    /// Reads the concatenated text content from the selected element and appends it
    /// to the current value list.
    GetText,
    /// Converts HTML content of the selected element to plain text using `quick_html2md`.
    HtmlToText,
    /// Reads the selected element HTML and appends it to the current value list.
    GetHtml,

    /// Reads one HTML attribute from the selected element and appends its value to
    /// the current value list.
    ///
    /// # Fields
    ///
    /// * `argument` - Attribute name to extract, such as `href`, `src`, or `content`.
    GetAttribut {
        /// Attribute name to read from the selected element.
        argument: String,
    },

    /// Splits every current value using the provided separator and replaces the
    /// current value list with the produced fragments.
    ///
    /// # Fields
    ///
    /// * `argument` - Separator string used with `str::split`.
    Split {
        /// Separator used to split previously extracted values.
        argument: String,
    },

    /// Rewrites each current value using a lookup table and keeps the original value
    /// when no mapping entry exists, unless a default scalar is provided.
    /// Mapping keys and values accept YAML scalars, including `null`, `true`, `false`,
    /// numbers, and strings. Mapped `null` values are dropped from the output list.
    ///
    /// # Fields
    ///
    /// * `argument` - Mapping table from raw extracted values to normalized values.
    ///   A `null` key matches an explicit `null` input, and a `null` mapped value
    ///   removes the current entry from the output list.
    /// * `default` - Optional fallback scalar used when no mapping entry exists.
    ///   When it is a string, the `{}` placeholder is replaced with the original value.
    Map {
        /// Lookup table used to normalize extracted values.
        argument: YamlMapping,
        /// Optional fallback scalar applied when the input value is not mapped.
        #[serde(default)]
        default: Option<YamlValue>,
    },

    /// Applies a regular expression to every current value and replaces the current
    /// value list with all captured matches.
    ///
    /// # Fields
    ///
    /// * `pattern` - Regular expression applied to each current value.
    /// * `format` - Output template used for every regex match.
    ///
    ///   - `{1}` is replaced by capture group 1, `{2}` by group 2, etc.
    ///   - named placeholders such as `{query_url}` or `{request_url}` are resolved from runtime params.
    RegexFindAll {
        /// Regular expression applied to each current value.
        pattern: String,
        /// Output template used for one regex match.
        format: String,
    },

    /// Extracts request-scoped dynamic variables from current values without
    /// changing the value list.
    ///
    /// # Fields
    ///
    /// * `pattern` - Regular expression applied to each current value.
    /// * `name` - Variable name template using regex captures, such as `@{1}`.
    /// * `value` - Variable value template using regex captures, such as `{2}`.
    /// * `on_duplicate` - Duplicate handling policy: `error` (default) or `replace`.
    ExtractVariables {
        /// Regular expression applied to each current value.
        #[serde(alias = "regex")]
        pattern: String,
        /// Dynamic variable name template. The rendered name must start with `@`.
        name: String,
        /// Dynamic variable value template.
        value: String,
        /// Duplicate handling policy.
        #[serde(default)]
        on_duplicate: Option<String>,
    },

    /// Replaces dynamic placeholders in current values using request-scoped variables.
    ///
    /// # Fields
    ///
    /// * `variable_prefix` - Dynamic variable namespace to resolve. Currently only `@` is supported.
    ReplaceVariables {},

    /// Applies a signed Caesar shift to ASCII letters in every current value.
    CaesarShift {
        /// Signed number of positions to shift, normalized modulo 26.
        shift: i8,
    },

    /// Replaces every regex match in each current value.
    RegexReplaceAll {
        /// Regular expression applied globally to each value.
        pattern: String,
        /// Replacement text; capture expansion follows the `regex` crate syntax.
        replacement: String,
    },

    /// Appends the current request URL to the value list.
    GetRequestUrl,

    /// Appends the raw HTTP response body to the value list when available.
    GetResponseBody,

    /// Appends a constant suffix to every current value.
    ///
    /// # Fields
    ///
    /// * `argument` - Suffix appended after each current value.
    Suffix {
        /// Suffix appended to every current value.
        argument: String,
    },

    /// Keeps only the highest positive integer from the current value list.
    Max,

    /// Resolves every current value as a URL relative to the fetched page URL and
    /// replaces relative paths with absolute URLs when possible.
    ResolveUrl {
        /// Whether resolved HTTP(S) URLs should be wrapped through the public proxy route.
        #[serde(default)]
        proxy: bool,
        /// Headers embedded in generated proxy URLs and sent to the upstream request.
        #[serde(default)]
        proxy_headers: HashMap<String, String>,
        /// Ordered text replacement rules attached to the generated proxy URL.
        #[serde(default)]
        proxy_replace_all: Vec<ProxyReplaceAllConfig>,
        /// Optional upstream redirect-following policy embedded in the public proxy URL.
        #[serde(default)]
        proxy_follow_redirects: Option<ProxyFollowRedirects>,
        /// Optional destination TLS prevalidation override embedded as a proxy routing header.
        #[serde(default)]
        proxy_prevalidate_destination_tls: Option<bool>,
    },

    /// Resolves every current value relative to an ancestor of the fetched page URL.
    ResolveUrlFromParent {
        /// Number of trailing path segments removed from the request URL before resolving.
        levels: usize,
        /// Whether resolved HTTP(S) URLs should be wrapped through the public proxy route.
        #[serde(default)]
        proxy: bool,
        /// Headers embedded in generated proxy URLs and sent to the upstream request.
        #[serde(default)]
        proxy_headers: HashMap<String, String>,
        /// Ordered text replacement rules attached to the generated proxy URL.
        #[serde(default)]
        proxy_replace_all: Vec<ProxyReplaceAllConfig>,
        /// Optional upstream redirect-following policy embedded in the public proxy URL.
        #[serde(default)]
        proxy_follow_redirects: Option<ProxyFollowRedirects>,
        /// Optional destination TLS prevalidation override embedded as a proxy routing header.
        #[serde(default)]
        proxy_prevalidate_destination_tls: Option<bool>,
    },

    /// Replaces every current value with its parsed URL host when possible.
    GetUrlHost,

    /// Converts each current value into a public Next.js `/_next/data/...json` URL
    /// using the build id extracted from the current HTML response body.
    ///
    /// # Fields
    ///
    /// * `data_root` - Optional URL path prefix inserted before `/_next/data`.
    /// * `route_prefix` - Optional path prefix inserted between the build id and the page path.
    /// * `page_path_prefix_to_strip` - Optional prefix removed from the current page path
    ///   before the JSON path is assembled.
    BuildNextjsDataUrl {
        /// URL path prefix inserted before `/_next/data`, such as `/rtlplay`.
        #[serde(default)]
        data_root: Option<String>,
        /// Path prefix inserted between the build id and the page path, such as `detail`.
        #[serde(default)]
        route_prefix: Option<String>,
        /// Prefix removed from the public page path before the JSON path is assembled.
        #[serde(default)]
        page_path_prefix_to_strip: Option<String>,
    },

    /// Multiplies a numeric `value` by a `argument`
    ///
    /// # Fields
    /// * `argument`: the multiplier as a string.
    Ratio {
        /// The multiplier to apply to the numeric value.
        argument: f64,
    },

    /// Applies a math formula to every current value. The `{value}` placeholder
    /// in the formula is replaced by each value before evaluation.
    ///
    MathFormula {},

    /// Replaces all occurrences of `search` with `replace` in every current value.
    ///
    /// # Fields
    ///
    /// * `search` - Substring to replace.
    /// * `replace` - Replacement string.
    ReplaceText {
        /// Substring to search for in each value.
        search: String,
        /// Replacement string.
        replace: String,
    },

    /// Adds a signed value to every UTF-8 byte in each current value.
    BytesShift {
        /// Signed byte delta, with wrapping arithmetic.
        value: i8,
    },

    /// Reverses Unicode scalar values in every current value.
    Reverse,

    /// Parses every current value as JSON and extracts one scalar by JSON Pointer.
    JsonExtractText {
        /// JSON Pointer identifying the scalar to return.
        path: String,
    },

    /// Formats each current value using a string template.
    ///
    /// The template replaces:
    /// - `{}` with the current value when one exists,
    /// - `{request_url}` with the fetched request URL,
    /// - named placeholders such as `{base_url}` or `{locale}` using runtime params.
    FormatText {
        /// The format template string.
        argument: String,
    },

    /// Builds a URL from multiple JSON fields extracted from the response.
    ///
    /// This is useful for constructing 6play URLs like `{base_url}/{program_code}-p_{program_id}/{clip_code}-c_{clip_id}`.
    BuildUrl {
        /// Base URL template.
        base: String,
        /// Field mappings: target placeholder -> JSON pointer path.
        fields: HashMap<String, String>,
    },

    /// Builds and serializes a JSON object from runtime parameters.
    ///
    /// Each field names an output property and selects either a raw runtime
    /// parameter inserted as a JSON string (`string_parameter`) or a runtime
    /// parameter decoded as validated JSON (`json_parameter`). The action is
    /// usable without a network call, which lets callers measure the exact
    /// serialized request body before sending it.
    ///
    /// # Fields
    ///
    /// * `fields` - Output property names mapped to their value source.
    BuildJson {
        /// Output property names mapped to their value source.
        fields: HashMap<String, BuildJsonField>,
    },

    /// Builds and serializes a JSON array from a JSON array runtime parameter.
    ///
    /// Every item of the source array becomes an object whose fields are
    /// selected by JSON pointers. This is useful for provider request bodies
    /// that require an array of objects, such as batched text translation.
    ///
    /// # Fields
    ///
    /// * `source` - Runtime parameter holding the source JSON array.
    /// * `fields` - Output property names mapped to JSON pointers inside each item.
    BuildJsonArray {
        /// Runtime parameter holding the source JSON array.
        source: BuildJsonArraySource,
        /// Output property names mapped to JSON pointers inside each item.
        fields: HashMap<String, String>,
    },

    /// Extracts a field from the JSON response and replaces the value list.
    ///
    /// This allows building URLs that combine multiple fields from the response.
    ExtractField {
        /// JSON pointer path to extract from the response.
        path: String,
    },

    /// Normalizes supported date formats into `YYYY-MM-DD`.
    ///
    /// # Fields
    ///
    /// * `format` - One or more input formats tried in order.
    /// * `months` - Optional month lookup required by `dd_month_yyyy`.
    GetDate {
        /// Optional GMT/UTC or IANA timezone for date-time conversion.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timezone: Option<String>,
        /// One or more input formats tried in order.
        format: GetDateSources,
        /// Month lookup used by `dd_month_yyyy`.
        #[serde(default, skip_serializing_if = "HashMap::is_empty")]
        months: HashMap<String, u32>,
    },

    /// Parses unit-based durations and standalone clock durations into seconds.
    NormalizeDuration,

    /// Base64-decodes each current value.
    ///
    /// Uses the standard base64 alphabet. Non-decodable values are kept as-is.
    #[serde(rename = "base64_decode")]
    Base64Decode,

    /// Decodes hexadecimal UTF-8 values and discards malformed inputs.
    HexDecode,

    /// Unpacks literal Dean Edwards Packer blocks without executing JavaScript.
    UnpackPacker,
    /// Executes global JavaScript in an isolated synchronous QuickJS JIT runtime,
    /// returning enumerable numeric globals and captured document writes.
    ExecJs {
        /// Positive wall-clock budget for the complete action in milliseconds,
        /// excluding bounded queue residence; returned JS promises are awaited.
        #[serde(default = "default_exec_js_timeout")]
        timeout_ms: u64,
        /// When true, inline `<script>` blocks are extracted from the HTML
        /// response body and executed before the main JS code.
        #[serde(default)]
        inject_html_scripts: bool,
        /// Hardcoded JS snippets injected and executed before the main code.
        #[serde(default)]
        scripts: Vec<String>,
    },
    /// Decrypts hexadecimal AES-128-CBC values using UTF-8 key and IV strings.
    AesCbcDecrypt {
        /// 16-byte UTF-8 AES-128 key.
        key: String,
        /// 16-byte UTF-8 CBC initialization vector.
        iv: String,
    },
}

impl ScraperAction {
    /// Applies one extraction step to the selected node and current values.
    ///
    /// # Arguments
    ///
    /// * `selected` - HTML node targeted by this entry, when a selector matched.
    /// * `texts` - Values produced by the previous actions in the pipeline.
    /// * `params` - Runtime template values available to formatting actions.
    /// * `request_url` - Final URL used to fetch the current page.
    /// * `response_body` - Raw response body of the current request when available.
    /// * `response_json` - Parsed JSON response when available (for JSON scrapers).
    ///
    /// # Returns
    ///
    /// The transformed values, or the original input if the fallible action path returns an error.
    /// Dynamic-variable actions do nothing without an execution-scoped variable store.
    pub fn apply(
        &self,
        selected: &Option<scraper::ElementRef<'_>>,
        texts: Vec<String>,
        params: &HashMap<String, String>,
        request_url: &str,
        response_body: Option<&str>,
        response_json: Option<&serde_json::Value>,
    ) -> Vec<String> {
        self.apply_with_dynamic_variables(
            selected,
            texts.clone(),
            params,
            crate::ActionResponse {
                request_url,
                response_body,
                response_json,
            },
            None,
        )
        .unwrap_or(texts)
    }

    /// Applies one extraction step with access to request-scoped dynamic variables.
    ///
    /// This variant is used by extraction pipelines that can propagate runtime
    /// errors. It is required for actions such as `extract_variables`, where
    /// duplicate dynamic variables must fail the current request instead of being
    /// silently ignored.
    ///
    /// # Arguments
    ///
    /// * `selected` - Optional selected HTML element available to the action.
    /// * `texts` - Values produced by earlier actions in the pipeline.
    /// * `params` - Runtime parameters available to query templates and action pipelines.
    /// * `response` - Borrowed URL, response text and parsed JSON available to this action.
    /// * `dynamic_variables` - Shared dynamic variables in the reserved `@` namespace, scoped to this execution.
    ///
    /// # Errors
    ///
    /// Returns extraction-variable validation, duplicate-policy, regex or lock errors.
    /// Previously inserted dynamic variables are not rolled back after a later failure.
    pub fn apply_with_dynamic_variables(
        &self,
        selected: &Option<scraper::ElementRef<'_>>,
        texts: Vec<String>,
        params: &HashMap<String, String>,
        response: ActionResponse<'_>,
        dynamic_variables: Option<&Mutex<crate::scrapyfy::query_helpers::DynamicTemplateVariables>>,
    ) -> Result<Vec<String>> {
        let ActionResponse {
            request_url,
            response_body,
            response_json,
        } = response;
        let values = match self {
            ScraperAction::GetText => get_text::apply(selected, texts),
            ScraperAction::GetHtml => get_html::apply(selected, texts),
            ScraperAction::HtmlToText => html_to_text::apply(selected, texts),
            ScraperAction::GetAttribut { argument } => {
                get_attribut::apply(selected, texts, argument)
            }
            ScraperAction::Split { argument } => split::apply(texts, argument),
            ScraperAction::Map { argument, default } => map::apply(texts, argument, default),
            ScraperAction::RegexFindAll { pattern, format } => {
                regex_find_all::apply(texts, pattern, format, params, request_url)
            }
            ScraperAction::ExtractVariables {
                pattern,
                name,
                value,
                on_duplicate,
            } => {
                let Some(dynamic_variables) = dynamic_variables else {
                    return Ok(texts);
                };
                extract_variables::apply(
                    texts,
                    pattern,
                    name,
                    value,
                    extract_variables::ExtractVariablesDuplicatePolicy::parse(
                        on_duplicate.as_deref(),
                    )?,
                    params,
                    dynamic_variables,
                )?
            }
            ScraperAction::ReplaceVariables {} => {
                let Some(dynamic_variables) = dynamic_variables else {
                    return Ok(texts);
                };
                replace_variables::apply(texts, dynamic_variables)
            }
            ScraperAction::CaesarShift { shift } => caesar_shift::apply(texts, *shift),
            ScraperAction::RegexReplaceAll {
                pattern,
                replacement,
            } => regex_replace_all::apply(texts, pattern, replacement),
            ScraperAction::GetRequestUrl => get_request_url::apply(texts, request_url),
            ScraperAction::GetResponseBody => get_response_body::apply(texts, response_body),
            ScraperAction::Suffix { argument } => suffix::apply(texts, argument),
            ScraperAction::Max => max::apply(texts),
            ScraperAction::ResolveUrl {
                proxy,
                proxy_headers,
                proxy_replace_all,
                proxy_follow_redirects,
                proxy_prevalidate_destination_tls,
            } => resolve_url::apply(
                texts,
                request_url,
                params,
                *proxy,
                proxy_headers,
                proxy_replace_all,
                proxy_follow_redirects.as_ref(),
                *proxy_prevalidate_destination_tls,
            ),
            ScraperAction::ResolveUrlFromParent {
                levels,
                proxy,
                proxy_headers,
                proxy_replace_all,
                proxy_follow_redirects,
                proxy_prevalidate_destination_tls,
            } => resolve_url::apply_from_parent(
                texts,
                request_url,
                params,
                *levels,
                resolve_url::ParentUrlProxyPolicy {
                    proxy: *proxy,
                    proxy_headers,
                    proxy_replace_all,
                    proxy_follow_redirects: proxy_follow_redirects.as_ref(),
                    proxy_prevalidate_destination_tls: *proxy_prevalidate_destination_tls,
                },
            ),
            ScraperAction::GetUrlHost => get_url_host::apply(texts),
            ScraperAction::BuildNextjsDataUrl {
                data_root,
                route_prefix,
                page_path_prefix_to_strip,
            } => build_nextjs_data_url::apply(
                texts,
                request_url,
                response_body,
                data_root.as_deref(),
                route_prefix.as_deref(),
                page_path_prefix_to_strip.as_deref(),
            ),
            ScraperAction::Ratio { argument } => ratio::apply(texts, argument),
            ScraperAction::MathFormula {} => math_formula::apply(texts),
            ScraperAction::ReplaceText { search, replace } => {
                replace_text::apply(texts, search, replace)
            }
            ScraperAction::BytesShift { value } => bytes_shift::apply(texts, *value),
            ScraperAction::Reverse => reverse::apply(texts),
            ScraperAction::JsonExtractText { path } => json_extract_text::apply(texts, path),
            ScraperAction::ExtractField { path } => extract_field::apply(path, response_json),
            ScraperAction::BuildUrl { base, fields } => {
                build_url::apply(response_json, base, fields, params)
            }
            ScraperAction::BuildJson { fields } => build_json::apply(texts, fields, params)?,
            ScraperAction::BuildJsonArray { source, fields } => {
                build_json::apply_array(texts, source, fields, params)?
            }
            ScraperAction::FormatText { argument } => {
                format_text::apply(texts, argument, params, request_url)
            }
            ScraperAction::GetDate {
                format,
                months,
                timezone,
            } => get_date::apply(texts, format, months, timezone.as_deref()),
            ScraperAction::NormalizeDuration => normalize_duration::apply(texts),
            ScraperAction::Base64Decode => base64_decode::apply(texts),
            ScraperAction::HexDecode => hex_decode::apply(texts),
            ScraperAction::UnpackPacker => unpack_packer::apply(texts),
            ScraperAction::ExecJs {
                timeout_ms,
                inject_html_scripts,
                scripts,
            } => exec_js::apply(
                texts,
                *timeout_ms,
                response_body,
                *inject_html_scripts,
                scripts,
            )?,
            ScraperAction::AesCbcDecrypt { key, iv } => aes_cbc_decrypt::apply(texts, key, iv),
        };
        Ok(values)
    }

    /// Validates one configured action before scraper execution by delegating
    /// to the matching per-action module.
    ///
    /// # Arguments
    ///
    /// * `name` - Field or sub-query name that owns the action.
    /// * `owner` - Human-readable owner kind used in validation errors.
    ///
    /// # Errors
    ///
    /// Returns an error when the action configuration is invalid (for example
    /// when a regex cannot be compiled, when the `map` table contains a
    /// non-scalar entry, or when `get_date` is missing a required format).
    pub(crate) fn validate(&self, name: &str, owner: &str) -> Result<()> {
        match self {
            ScraperAction::RegexFindAll { pattern, .. } => {
                regex_find_all::validate(name, owner, pattern)
            }
            ScraperAction::ExtractVariables {
                pattern,
                name: variable_name,
                on_duplicate,
                ..
            } => {
                extract_variables::ExtractVariablesDuplicatePolicy::parse(on_duplicate.as_deref())?;
                extract_variables::validate(name, owner, pattern, variable_name)
            }
            ScraperAction::ReplaceVariables {} => replace_variables::validate(name, owner),
            ScraperAction::RegexReplaceAll { pattern, .. } => regex_replace_all::validate(pattern)
                .map_err(|error| {
                    anyhow::anyhow!(
                        "{} {} has invalid regex_replace_all pattern: {}",
                        owner,
                        name,
                        error
                    )
                }),
            ScraperAction::BuildJson { fields } => build_json::validate(name, owner, fields),
            ScraperAction::BuildJsonArray { source, fields } => {
                build_json::validate_array(name, owner, source, fields)
            }
            ScraperAction::Map { argument, default } => {
                map::validate(name, owner, argument, default)
            }
            ScraperAction::GetDate {
                format,
                months,
                timezone,
            } => get_date::validate(name, owner, format, months, timezone.as_deref()),
            ScraperAction::AesCbcDecrypt { key, iv } => {
                aes_cbc_decrypt::validate(key, iv).map_err(|error| {
                    anyhow::anyhow!(
                        "{} {} has invalid aes_cbc_decrypt configuration: {}",
                        owner,
                        name,
                        error
                    )
                })
            }
            ScraperAction::ResolveUrl {
                proxy,
                proxy_headers,
                proxy_replace_all,
                proxy_follow_redirects,
                proxy_prevalidate_destination_tls,
            }
            | ScraperAction::ResolveUrlFromParent {
                proxy,
                proxy_headers,
                proxy_replace_all,
                proxy_follow_redirects,
                proxy_prevalidate_destination_tls,
                ..
            } if (!proxy_replace_all.is_empty()
                || !proxy_headers.is_empty()
                || proxy_follow_redirects.is_some()
                || proxy_prevalidate_destination_tls.is_some())
                && !*proxy =>
            {
                Err(anyhow::anyhow!(
                    "{} {} configures proxy options without `proxy: true`",
                    owner,
                    name
                ))
            }
            ScraperAction::ResolveUrl {
                proxy_replace_all,
                proxy_follow_redirects,
                ..
            }
            | ScraperAction::ResolveUrlFromParent {
                proxy_replace_all,
                proxy_follow_redirects,
                ..
            } => {
                if proxy_follow_redirects
                    .as_ref()
                    .is_some_and(|value| !value.is_valid())
                {
                    return Err(anyhow::anyhow!(
                        "{} {} configures proxy_follow_redirects: 0 is not allowed",
                        owner,
                        name
                    ));
                }
                for (index, replacement) in proxy_replace_all.iter().enumerate() {
                    regex::Regex::new(&replacement.pattern).map_err(|error| {
                        anyhow::anyhow!(
                            "{} {} has invalid proxy_replace_all[{}] regex: {}",
                            owner,
                            name,
                            index,
                            error
                        )
                    })?;
                    if replacement.replacement.is_empty() {
                        return Err(anyhow::anyhow!(
                            "{} {} has empty proxy_replace_all[{}] replacement",
                            owner,
                            name,
                            index
                        ));
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Returns the default JavaScript execution timeout in milliseconds.
fn default_exec_js_timeout() -> u64 {
    crate::JS_DEFAULT_TIMEOUT_MS
}
