//! Shared execution of a selected catalogue or hoster YAML resolver.

use super::*;

/// Selected source and runtime options, independent of catalogue/hoster candidate selection.
pub(super) struct SelectedResolverRequest<'a> {
    /// Group owning this registration and its parameters.
    pub(super) group: &'a str,
    /// Already selected source declaring `resolve_stream`.
    pub(super) source: &'a str,
    /// Absolute source or embed URL, available under both runtime URL aliases.
    pub(super) target: &'a str,
    /// Optional document already fetched for hoster recognition.
    pub(super) html: Option<&'a str>,
    /// Optional normalized caller hints; absence preserves YAML parameter defaults.
    pub(super) proxy_countries: Option<&'a [String]>,
    /// Explicit caller request for inherited HLS URL rewriting.
    pub(super) rewrite_manifest_urls: bool,
}

/// Executes one selected resolver, distinguishing terminal YAML errors from technical failures.
///
/// # Arguments
/// * `aggregator` - Loaded registrations and runtime handles.
/// * `endpoints` - Public proxy endpoint used by YAML and the final stream.
/// * `request` - Selected registration, target, optional HTML and proxy options.
///
/// # Errors
/// Returns query execution, malformed stream or unsupported media URL errors. A nonempty
/// YAML `error_message` is returned separately so candidate selection cannot swallow it.
pub(super) async fn execute_selected_resolver(
    aggregator: &ScraperAgregator,
    endpoints: &PlayerResolverEndpoints,
    request: SelectedResolverRequest<'_>,
) -> Result<ResolveAttemptResult> {
    if !aggregator.source_has_query(request.group, request.source, RESOLVE_STREAM_QUERY_NAME) {
        return Ok(ResolveAttemptResult::NoStream);
    }
    let params = resolver_params(
        endpoints,
        request.target,
        request.html,
        request.proxy_countries,
    );
    let entries = aggregator
        .execute_query_on_source(
            request.group,
            request.source,
            RESOLVE_STREAM_QUERY_NAME,
            &params,
            None,
        )
        .await?;
    let Some(entry) = entries.into_iter().next() else {
        return Ok(ResolveAttemptResult::NoStream);
    };
    if let Some(message) = extract_error_message(&entry) {
        return Ok(ResolveAttemptResult::TerminalError(message));
    }
    let mut stream =
        convert_resolver_entry_to_stream(&entry, request.target).with_context(|| {
            format!(
                "Resolver {}/{} returned an invalid stream",
                request.group, request.source
            )
        })?;
    for source in &stream.stream.streams {
        anyhow::ensure!(
            is_http_or_proxy_url(&source.url, endpoints),
            "Resolver {}/{} returned a non-HTTP(S) stream URL",
            request.group,
            request.source
        );
    }
    proxy_resolved_stream(
        &mut stream,
        aggregator,
        request.group,
        request.source,
        endpoints,
        request.proxy_countries.unwrap_or_default(),
        request.rewrite_manifest_urls,
    );
    Ok(ResolveAttemptResult::Stream(Box::new(stream)))
}

/// Builds the shared URL aliases and contextual inputs without replacing a query's declarative URL.
///
/// # Arguments
/// * `endpoints` - Public proxy path injected into YAML actions when configured.
/// * `target` - Original source or embed URL exposed as `url` and `query_url`.
/// * `html` - Optional prefetched document.
/// * `proxy_countries` - Optional normalized hints; absence leaves YAML parameter defaults intact.
pub(super) fn resolver_params(
    endpoints: &PlayerResolverEndpoints,
    target: &str,
    html: Option<&str>,
    proxy_countries: Option<&[String]>,
) -> HashMap<String, String> {
    let mut params = HashMap::from([
        ("url".to_string(), target.to_string()),
        ("query_url".to_string(), target.to_string()),
    ]);
    if let Some(countries) = proxy_countries {
        params.insert(
            "proxy_countries".into(),
            serde_json::to_string(countries).expect("country list serializes"),
        );
    }
    if let Ok(url) = Url::parse(target) {
        params.insert("origine".to_string(), url.origin().ascii_serialization());
    }
    if let Some(html) = html {
        params.insert("html".to_string(), html.to_string());
    }
    if let Some(path) = endpoints
        .http_proxy_public_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
    {
        params.insert(HTTP_PROXY_PUBLIC_PATH_PARAM.to_string(), path.to_string());
    }
    params
}

/// Accepts upstream HTTP(S) sources and URLs already wrapped by this application's proxy.
fn is_http_or_proxy_url(value: &str, endpoints: &PlayerResolverEndpoints) -> bool {
    if Url::parse(value)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
    {
        return true;
    }
    let Some(path) = endpoints
        .http_proxy_public_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
    else {
        return false;
    };
    let Some(tail) = value.strip_prefix(&format!("{}/", path.trim_end_matches('/'))) else {
        return false;
    };
    let upstream = if tail.starts_with("opts_") {
        tail.split_once('/')
            .map(|(_, upstream)| upstream)
            .unwrap_or_default()
    } else {
        tail
    };
    Url::parse(upstream)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}
