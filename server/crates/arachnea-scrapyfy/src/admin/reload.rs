//! Generic service-group reload validation shared by administration runtimes.

use serde::Serialize;
use std::sync::Arc;

use arachnea_core::persistence::TypedEntityStore;

use crate::scrapyfy::{
    PersistenceSourceEnabled, ScraperSourceEnabled, ServiceCatalogFailureReason, ServiceInventory,
    SourceServiceRecord,
};

use super::{AdminRuntimeAdapter, AdminServerSettingsReport, AdminServiceGroupConfig};

/// Outcome of one application runtime rebuild or generic group validation.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RuntimeReloadReport {
    /// Whether the group accepted its validated state.
    pub applied: bool,
    /// Failure context when validation or runtime reconstruction failed.
    pub build_error: Option<String>,
}

/// A service group whose manifest and activation state were validated.
#[derive(Clone)]
pub struct ValidatedReloadGroup {
    /// Technical service-store identifier validated against the manifest.
    pub service_store_id: String,
    /// Manifest path that completed validation.
    pub manifest_path: String,
    /// Immutable discovery generation that must also be used for reconstruction.
    pub inventory: Arc<ServiceInventory>,
}

impl std::fmt::Debug for ValidatedReloadGroup {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ValidatedReloadGroup")
            .field("service_store_id", &self.service_store_id)
            .field("manifest_path", &self.manifest_path)
            .finish_non_exhaustive()
    }
}

/// Outcome of one group inside a coordinated reload.
#[derive(Clone, Debug, Serialize)]
pub struct ReloadGroupReport {
    /// Technical identifier of the group that was processed.
    pub service_store_id: String,
    /// Whether the group accepted its validated state.
    pub applied: bool,
    /// Failure context when validation or runtime reconstruction failed.
    pub build_error: Option<String>,
}

/// Aggregate outcome of every group processed by one reload request.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ReloadSummary {
    /// Ordered reports for every declared administrable group.
    pub groups: Vec<ReloadGroupReport>,
}

impl ReloadSummary {
    /// Returns the first group outcome used by the legacy flat administration response.
    pub fn primary(&self) -> Option<RuntimeReloadReport> {
        self.groups.first().map(|group| RuntimeReloadReport {
            applied: group.applied,
            build_error: group.build_error.clone(),
        })
    }

    /// Returns a compact, log-friendly rendering of every group outcome.
    pub fn log_summary(&self) -> String {
        if self.groups.is_empty() {
            return "no administrable service groups".to_string();
        }
        self.groups
            .iter()
            .map(|group| {
                let mut summary = format!("{}: applied={}", group.service_store_id, group.applied);
                if let Some(build_error) = &group.build_error {
                    summary.push_str(&format!("; build_error={build_error}"));
                }
                summary
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

/// Combined result of a tray reload and optional REST settings application.
#[derive(Clone, Debug)]
pub struct TrayReloadSummary {
    /// Results of the coordinated service-group reload.
    pub reload: ReloadSummary,
    /// REST settings application result when a running REST server is available.
    pub server_settings: Option<AdminServerSettingsReport>,
}

impl TrayReloadSummary {
    /// Returns a compact log rendering of reload and server settings outcomes.
    pub fn log_summary(&self) -> String {
        let mut summary = self.reload.log_summary();
        if let Some(settings) = &self.server_settings {
            summary.push_str(&format!(
                " | server_settings: applied={}; port={}; network={}; root={:?}",
                settings.applied,
                settings.server_port,
                settings.network_mode,
                settings.entrypoint_root
            ));
            if let Some(apply_error) = &settings.apply_error {
                summary.push_str(&format!("; apply_error={apply_error}"));
            }
        }
        summary
    }
}

/// Coordinates generic validation and application-specific runtime rebuilds.
pub struct ReloadCoordinator {
    reload: tokio::sync::Mutex<()>,
    groups: Vec<AdminServiceGroupConfig>,
    source_enabled: Arc<dyn TypedEntityStore<SourceServiceRecord>>,
    adapter: Arc<dyn AdminRuntimeAdapter>,
}

impl ReloadCoordinator {
    /// Creates a reload coordinator for declared groups and one application runtime adapter.
    ///
    /// # Arguments
    ///
    /// * `groups` - Configured service-store groups used by administration and reload orchestration.
    /// * `source_enabled` - Typed activation/credentials store shared with the administration service.
    /// * `adapter` - Application-owned hooks for persistence, credentials, settings and runtime rebuilding.
    pub fn new(
        groups: Vec<AdminServiceGroupConfig>,
        source_enabled: Arc<dyn TypedEntityStore<SourceServiceRecord>>,
        adapter: Arc<dyn AdminRuntimeAdapter>,
    ) -> Self {
        Self {
            reload: tokio::sync::Mutex::new(()),
            groups,
            source_enabled,
            adapter,
        }
    }

    /// Validates one discovery generation before rebuilding each application runtime once.
    ///
    /// Shared runtime scopes publish only when all their groups pass validation and reconstruction.
    /// Reports retain declaration order, and concurrent reload requests are serialized.
    pub async fn reload_all(&self) -> ReloadSummary {
        let _reload = self.reload.lock().await;
        let policy = PersistenceSourceEnabled::with_typed_store(Arc::clone(&self.source_enabled));
        let mut catalogs = super::catalog::CatalogGeneration::default();
        let mut validated = Vec::with_capacity(self.groups.len());
        let mut batches: Vec<(Option<&'static str>, Vec<usize>)> = Vec::new();
        for (index, group) in self.groups.iter().enumerate() {
            validated.push(prepare_group_reload_with_catalogs(group, &policy, &mut catalogs).await);
            let scope = self.adapter.shared_reload_scope(&group.service_store_id);
            if let Some(batch) = batches
                .iter_mut()
                .find(|(existing, _)| scope.is_some() && *existing == scope)
            {
                batch.1.push(index);
            } else {
                batches.push((scope, vec![index]));
            }
        }
        let mut reports = vec![RuntimeReloadReport::default(); self.groups.len()];
        for (_, indexes) in batches {
            let failures = indexes
                .iter()
                .filter_map(|index| {
                    validated[*index].as_ref().err().map(|report| {
                        format!(
                            "{}: {}",
                            self.groups[*index].service_store_id,
                            report.build_error.as_deref().unwrap_or("validation failed")
                        )
                    })
                })
                .collect::<Vec<_>>();
            if !failures.is_empty() {
                for index in indexes {
                    reports[index] =
                        validated[index].as_ref().err().cloned().unwrap_or_else(|| {
                            RuntimeReloadReport {
                                applied: false,
                                build_error: Some(format!(
                                    "Shared runtime reload rejected: {}",
                                    failures.join("; ")
                                )),
                            }
                        });
                }
                continue;
            }
            let groups = indexes
                .iter()
                .filter_map(|index| validated[*index].as_ref().ok().cloned())
                .collect::<Vec<_>>();
            let report = match self.adapter.rebuild_validated_groups(&groups).await {
                Ok(Some(report)) => report,
                Ok(None) => RuntimeReloadReport {
                    applied: true,
                    build_error: None,
                },
                Err(error) => RuntimeReloadReport {
                    applied: false,
                    build_error: Some(format!("{error:#}")),
                },
            };
            for index in indexes {
                reports[index] = report.clone();
            }
        }
        ReloadSummary {
            groups: self
                .groups
                .iter()
                .zip(reports)
                .map(|(group, report)| ReloadGroupReport {
                    service_store_id: group.service_store_id.clone(),
                    applied: report.applied,
                    build_error: report.build_error,
                })
                .collect(),
        }
    }

    /// Reloads groups and then applies pending REST settings when available.
    ///
    /// The two steps are intentionally independent: a group failure does not
    /// prevent a server settings application, and a bind failure does not undo
    /// a successfully published group runtime.
    ///
    /// # Errors
    ///
    /// Returns an error when the worker runtime cannot be created or panics.
    pub fn reload_all_and_apply_server_settings_blocking(
        self: &Arc<Self>,
    ) -> anyhow::Result<TrayReloadSummary> {
        let coordinator = Arc::clone(self);
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().map_err(anyhow::Error::from)?;
            let reload = runtime.block_on(coordinator.reload_all());
            let server_settings = coordinator
                .adapter
                .target_server_settings()
                .map(|_| coordinator.adapter.apply_server_settings());
            Ok(TrayReloadSummary {
                reload,
                server_settings,
            })
        })
        .join()
        .map_err(|_| anyhow::anyhow!("tray reload coordinator thread panicked"))?
    }
}

/// Validates one administrable group and synchronizes its activation defaults.
///
/// Runtimes with an application-specific rebuild receive the returned context
/// only after this validation succeeds. Groups without an application-specific
/// runtime use the successful context as their accepted reload outcome.
///
/// # Arguments
///
/// * `group` - Group manifest and persistence namespace to validate.
/// * `policy` - Persistent source activation policy shared by all groups.
///
/// # Returns
///
/// A validated group, or a reload report containing the validation failure.
pub async fn prepare_group_reload(
    group: &AdminServiceGroupConfig,
    policy: &PersistenceSourceEnabled,
) -> Result<ValidatedReloadGroup, RuntimeReloadReport> {
    prepare_group_reload_with_catalogs(
        group,
        policy,
        &mut super::catalog::CatalogGeneration::default(),
    )
    .await
}

/// Validates a group against the discovery generation shared by the current reload request.
async fn prepare_group_reload_with_catalogs(
    group: &AdminServiceGroupConfig,
    policy: &PersistenceSourceEnabled,
    catalogs: &mut super::catalog::CatalogGeneration,
) -> Result<ValidatedReloadGroup, RuntimeReloadReport> {
    let inventory = catalogs
        .inventory(group)
        .map_err(|error| RuntimeReloadReport {
            applied: false,
            build_error: Some(format!("{error:#}")),
        })?;
    let catalog = inventory.catalog(&group.service_store_id);
    let defaults = catalog
        .entries
        .iter()
        .map(|entry| entry.source.clone())
        .collect::<Vec<_>>();
    let mut failures = Vec::new();

    if let Err(error) = policy.register_defaults(&defaults).await {
        failures.push(format!(
            "Failed to synchronize service activation defaults: {error:#}"
        ));
    }
    for entry in &catalog.entries {
        if let Err(error) = policy.is_enabled(&entry.source).await {
            failures.push(format!(
                "{}: failed to read activation state: {error:#}",
                entry.source.path.display()
            ));
        }
    }
    for failure in &catalog.failures {
        if matches!(
            failure.reason,
            ServiceCatalogFailureReason::Invalid | ServiceCatalogFailureReason::Duplicate
        ) {
            failures.push(format!("{}: {}", failure.path.display(), failure.message));
        }
    }

    if !failures.is_empty() {
        return Err(RuntimeReloadReport {
            applied: false,
            build_error: Some(failures.join("; ")),
        });
    }

    Ok(ValidatedReloadGroup {
        service_store_id: group.service_store_id.clone(),
        manifest_path: group.manifest_path.clone(),
        inventory,
    })
}
