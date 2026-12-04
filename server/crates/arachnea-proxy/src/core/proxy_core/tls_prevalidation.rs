//! Exact-route destination TLS checks before publishing a candidate or CONNECT tunnel.

use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::{Instant, SystemTime};

use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use super::{ArachneaProxyCore, ResolvedProxyChain};
use crate::core::{
    ApplicationProtocol, ConnectRequest, Destination, ProxyChain, ProxyError, ProxyNode, Result,
    TransportKind,
};

/// Shared bounded positive cache and cancellation-safe per-route preflight locks.
pub(super) struct DestinationTlsRuntime {
    /// Bounds simultaneous destination TLS checks, independently of client tunnels.
    slots: tokio::sync::Semaphore,
    /// Successful exact-route observations, never business acceptance.
    validated: Mutex<HashMap<String, Instant>>,
    /// Weak per-route locks removed after their callers finish or cancel.
    locks: Mutex<HashMap<String, Weak<Mutex<()>>>>,
}

impl Default for DestinationTlsRuntime {
    fn default() -> Self {
        Self {
            slots: tokio::sync::Semaphore::new(crate::PROXY_DESTINATION_TLS_CONCURRENCY),
            validated: Mutex::default(),
            locks: Mutex::default(),
        }
    }
}

impl ArachneaProxyCore {
    /// Determines whether the request identifies an HTTPS destination requiring preflight.
    ///
    /// # Arguments
    /// - `request`: Logical origin and optional request-local prevalidation override.
    ///
    /// # Errors
    /// Returns a configuration error for a non-boolean request override.
    pub(super) fn requires_destination_tls_prevalidation(
        &self,
        request: &ConnectRequest,
    ) -> Result<bool> {
        let destination = &request.destination;
        Ok(self.destination_tls_prevalidation_for_request(request)?
            && (destination.protocol == ApplicationProtocol::Https
                || (destination.protocol == ApplicationProtocol::Tcp && destination.port == 443)))
    }

    /// Resolves request, pinned-route and global prevalidation policy in precedence order.
    ///
    /// # Arguments
    /// - `request`: Request carrying an optional boolean or textual boolean override.
    ///
    /// # Errors
    /// Rejects invalid values before opening an outbound connection.
    pub(super) fn destination_tls_prevalidation_for_request(
        &self,
        request: &ConnectRequest,
    ) -> Result<bool> {
        use crate::core::{ClientParameter, PROXY_PARAMETER_PREVALIDATE_DESTINATION_TLS};
        match request
            .client_context
            .get(PROXY_PARAMETER_PREVALIDATE_DESTINATION_TLS)
        {
            None => Ok(self
                .pinned_route
                .as_ref()
                .map(|route| route.3)
                .unwrap_or(self.config.as_config().security.prevalidate_destination_tls)),
            Some(ClientParameter::Bool(value)) => Ok(*value),
            Some(ClientParameter::String(value)) => value.parse::<bool>().map_err(|_| {
                ProxyError::Config("prevalidate_destination_tls must be true or false".into())
            }),
            Some(_) => Err(ProxyError::Config(
                "prevalidate_destination_tls must be a boolean".into(),
            )),
        }
    }

    /// Checks endpoint-wide security evidence without consulting HTTP pool health.
    ///
    /// # Arguments
    /// - `node`: Concrete upstream node whose endpoint may be suspended.
    pub(super) async fn node_destination_tls_suspended(&self, node: &ProxyNode) -> bool {
        if let Some(endpoint) = &node.endpoint {
            self.tls_security.destination_tls_suspended(endpoint).await
        } else {
            false
        }
    }

    /// Resolves and validates complete routes, rotating rejected pool candidates before use.
    ///
    /// # Arguments
    /// - `chain`: Configured route, possibly containing pool markers.
    /// - `request`: Actual destination and request-local routing context.
    ///
    /// # Errors
    /// Returns routing, certificate or transport errors if no admissible alternative remains.
    pub(super) async fn resolve_proxy_pools_in_chain(
        &self,
        chain: &ProxyChain,
        request: &ConnectRequest,
    ) -> Result<ResolvedProxyChain> {
        if !self.requires_destination_tls_prevalidation(request)? {
            return self
                .resolve_proxy_pools_in_chain_unvalidated(chain, request)
                .await;
        }
        if chain
            .nodes
            .iter()
            .all(|node| node.kind == TransportKind::Direct)
        {
            return self
                .resolve_proxy_pools_in_chain_unvalidated(chain, request)
                .await;
        }
        let operation = async {
            let retry_budget = self.proxy_pool_retry_budget(chain);
            let mut failed_attempts = 0usize;
            loop {
                for node in &chain.nodes {
                    if node.kind != TransportKind::ProxyPool
                        && self.node_destination_tls_suspended(node).await
                    {
                        return Err(ProxyError::TlsCertificate(
                            "fixed proxy has an active destination certificate suspension".into(),
                        ));
                    }
                }
                let resolved = self
                    .resolve_proxy_pools_in_chain_unvalidated(chain, request)
                    .await?;
                match self.prevalidate_destination_tls(&resolved, request).await {
                    Ok(()) => return Ok(resolved),
                    Err(error) => {
                        if resolved.pool_selections.is_empty()
                            || retry_budget.is_some_and(|limit| failed_attempts >= limit)
                        {
                            return Err(error);
                        }
                        // Certificate suspensions are separate from HTTP/global pool health.
                        if !matches!(error, ProxyError::TlsCertificate(_)) {
                            self.mark_proxy_pool_selections_ko(
                                &resolved.pool_selections,
                                &request.destination,
                                &error,
                            )
                            .await;
                        }
                        if let Some(search) = crate::core::ProxySearchContext::current() {
                            search.end_attempt();
                        }
                        failed_attempts += 1;
                        tracing::debug!(destination = %request.destination, %error,
                            "destination TLS preflight rejected proxy route; rotating candidate");
                    }
                }
            }
        };
        if let Some(search) = crate::core::ProxySearchContext::current() {
            search.technical(operation).await?
        } else {
            tokio::time::timeout(crate::PROXY_CONNECT_ESTABLISHMENT_TIMEOUT, operation)
                .await
                .map_err(|_| ProxyError::Timeout("destination TLS route selection"))?
        }
    }

    /// Verifies the actual origin through the exact selected chain without sending HTTP data.
    ///
    /// Positive entries never bypass newer endpoint-wide suspensions. A separate raw
    /// tunnel is subsequently opened for the client, which performs its own TLS checks.
    ///
    /// # Arguments
    /// - `resolved`: Concrete route whose candidates have not yet been published.
    /// - `request`: Actual HTTPS destination; opaque TCP and direct routes are unchanged.
    ///
    /// # Errors
    /// Returns a typed certificate rejection, transport failure or bounded handshake timeout.
    pub(super) async fn prevalidate_destination_tls(
        &self,
        resolved: &ResolvedProxyChain,
        request: &ConnectRequest,
    ) -> Result<()> {
        if !self.requires_destination_tls_prevalidation(request)? {
            return Ok(());
        }
        let nodes: Vec<_> = resolved
            .chain
            .nodes
            .iter()
            .filter(|node| node.kind != TransportKind::Direct)
            .collect();
        let Some(egress) = nodes.last() else {
            return Ok(());
        };
        for node in &nodes {
            if self.node_destination_tls_suspended(node).await {
                return Err(ProxyError::TlsCertificate(
                    "proxy has an active destination certificate suspension".into(),
                ));
            }
        }
        let fingerprint = serde_json::to_vec(&resolved.chain).map_err(|error| {
            ProxyError::Config(format!("cannot identify TLS preflight route: {error}"))
        })?;
        let key = format!(
            "{:x}|{}",
            Sha256::digest(&fingerprint),
            crate::core::ProxyDestinationPreference::destination_key(&request.destination)
        );
        let lock = {
            let mut locks = self.tls_prevalidation.locks.lock().await;
            locks.retain(|_, lock| lock.strong_count() > 0);
            if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
                lock
            } else {
                let lock = Arc::new(Mutex::new(()));
                locks.insert(key.clone(), Arc::downgrade(&lock));
                lock
            }
        };
        let _guard = lock.lock().await;
        // A concurrent preflight may have suspended an endpoint while this caller waited.
        for node in &nodes {
            if self.node_destination_tls_suspended(node).await {
                return Err(ProxyError::TlsCertificate(
                    "proxy has an active destination certificate suspension".into(),
                ));
            }
        }
        {
            let mut validated = self.tls_prevalidation.validated.lock().await;
            validated.retain(|_, at| at.elapsed() < crate::PROXY_DESTINATION_TLS_CACHE_TTL);
            if validated.contains_key(&key) {
                return Ok(());
            }
        }
        let _slot = self.tls_prevalidation.slots.acquire().await.map_err(|_| {
            ProxyError::RouteUnavailable("destination TLS preflight slots closed".into())
        })?;
        let started = SystemTime::now();
        let stream = self.connect_chain(&resolved.chain, request).await?;
        let result = validate_certificate(
            stream,
            &request.destination,
            self.config.as_config().timeouts.handshake_duration(),
        )
        .await;
        if let Some(endpoint) = &egress.endpoint {
            if result.is_ok() || matches!(result, Err(ProxyError::TlsCertificate(_))) {
                if let Err(error) = &result {
                    tracing::warn!(proxy = %endpoint, destination = %request.destination, %error,
                        "destination certificate rejected; suspending proxy for verified HTTPS");
                }
                self.tls_security
                    .record_destination_tls_security(endpoint, started, result.is_err())
                    .await?;
            }
        }
        if let Err(error) = result {
            // A cached result for another origin must not rehabilitate this endpoint later.
            self.tls_prevalidation.validated.lock().await.clear();
            return Err(error);
        }
        for node in &nodes {
            if self.node_destination_tls_suspended(node).await {
                return Err(ProxyError::TlsCertificate(
                    "proxy certificate was concurrently rejected".into(),
                ));
            }
        }
        let mut validated = self.tls_prevalidation.validated.lock().await;
        if validated.len() >= crate::PROXY_DESTINATION_TLS_CACHE_CAPACITY {
            if let Some(oldest) = validated
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(key, _)| key.clone())
            {
                validated.remove(&oldest);
            }
        }
        validated.insert(key, Instant::now());
        Ok(())
    }
}

/// Performs certificate validation with public WebPKI roots and preserves typed rejection evidence.
///
/// # Arguments
/// - `stream`: Tunnel opened through the concrete route being evaluated.
/// - `destination`: Origin hostname/IP used for SNI and certificate identity checks.
/// - `timeout`: Maximum duration of the destination TLS handshake.
async fn validate_certificate(
    stream: crate::core::ProxyStream,
    destination: &Destination,
    timeout: std::time::Duration,
) -> Result<()> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| ProxyError::Tls(error.to_string()))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(destination.host_for_protocol().to_string())
        .map_err(|_| {
            ProxyError::InvalidDestination("invalid destination TLS server name".into())
        })?;
    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
    tokio::time::timeout(timeout, connector.connect(name, stream))
        .await
        .map_err(|_| ProxyError::Timeout("destination TLS preflight handshake"))?
        .map(|_| ())
        .map_err(|error| {
            let certificate_rejected = error
                .get_ref()
                .and_then(|cause| cause.downcast_ref::<rustls::Error>())
                .is_some_and(|cause| {
                    matches!(
                        cause,
                        rustls::Error::InvalidCertificate(_)
                            | rustls::Error::NoCertificatesPresented
                    )
                });
            if certificate_rejected {
                ProxyError::TlsCertificate(error.to_string())
            } else {
                ProxyError::Tls(error.to_string())
                    .at_phase(crate::core::ProxyObservationPhase::DestinationTls)
            }
        })
}
