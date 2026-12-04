//! Persisted endpoint-wide destination certificate suspensions.

use std::time::SystemTime;

use super::ProxyInventory;
use crate::core::{Destination, ProxyRecord, Result};

impl ProxyInventory {
    /// Sets certificate-suspension eligibility on this inventory handle only.
    ///
    /// # Arguments
    /// - `enabled`: Whether HTTPS selection excludes endpoints with rejected certificates.
    pub(crate) fn with_destination_tls_prevalidation(mut self, enabled: bool) -> Self {
        self.prevalidate_destination_tls = enabled;
        self
    }

    /// Restores an endpoint's security evidence and checks its current suspension.
    ///
    /// # Arguments
    /// - `authority`: Concrete upstream endpoint, never a URL containing credentials.
    pub(crate) async fn destination_tls_suspended(&self, authority: &str) -> bool {
        if let Some(record) = self.inner.read().await.records.get(authority) {
            return record.destination_tls_suspended(SystemTime::now());
        }
        #[cfg(feature = "persistence")]
        if let Some(repository) = &self.persistence {
            if let Ok(endpoint) =
                Destination::from_authority(authority, crate::core::ApplicationProtocol::Tcp)
            {
                let key = crate::core::ProxyKey {
                    host: endpoint.host_for_protocol().to_string(),
                    port: endpoint.port,
                };
                match repository.get(&key).await {
                    Ok(Some(record)) => {
                        let suspended = record.destination_tls_suspended(SystemTime::now());
                        self.add_or_update(vec![record]).await;
                        return suspended;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "failed to restore proxy TLS security evidence")
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// Persists an explicitly observed destination certificate result independently of health.
    ///
    /// # Arguments
    /// - `authority`: Endpoint used by the validated route.
    /// - `started`: Start of this preflight; older concurrent successes cannot clear a rejection.
    /// - `rejected`: Whether certificate validation failed, rather than a transport timeout.
    ///
    /// # Errors
    /// Returns an error when the endpoint authority is invalid.
    pub(crate) async fn record_destination_tls_security(
        &self,
        authority: &str,
        started: SystemTime,
        rejected: bool,
    ) -> Result<()> {
        let endpoint =
            Destination::from_authority(authority, crate::core::ApplicationProtocol::Tcp)?;
        let updated = {
            let mut inner = self.inner.write().await;
            let record = inner
                .records
                .entry(authority.to_string())
                .or_insert_with(|| ProxyRecord {
                    host: endpoint.host_for_protocol().to_string(),
                    port: endpoint.port,
                    health_evidence: Default::default(),
                    observations: Vec::new(),
                    probe_attempts: Default::default(),
                    tcp_reachable: None,
                    protocol: None,
                    country: None,
                    supports_https: None,
                    declarations: Vec::new(),
                    status: Default::default(),
                    http_forwarding: Default::default(),
                    https_tunnel: Default::default(),
                    destination_tls: Default::default(),
                    proxy_tls_certificate: Default::default(),
                    latency_ms: None,
                    failure_count: 0,
                    authentication_required: None,
                    availability: Default::default(),
                    destination_failures: Vec::new(),
                    last_checked: None,
                    last_validated_at: None,
                    cooldown_until: None,
                });
            if rejected {
                record.health_evidence.destination_tls_rejected_at = record
                    .health_evidence
                    .destination_tls_rejected_at
                    .max(Some(SystemTime::now()));
            } else {
                record.health_evidence.destination_tls_revalidated_at = record
                    .health_evidence
                    .destination_tls_revalidated_at
                    .max(Some(started));
            }
            record.clone()
        };
        #[cfg(feature = "persistence")]
        self.persist_records(std::slice::from_ref(&updated)).await;
        #[cfg(not(feature = "persistence"))]
        drop(updated);
        Ok(())
    }
}
