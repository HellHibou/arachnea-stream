//! Application-only hooks for Scrapyfy's reusable administration adapter.

use crate::ReloadableStreamScraper;
use anyhow::Result;
use arachnea_scrapyfy::{
    admin::{AdminApplicationRuntime, RuntimeReloadReport, ValidatedReloadGroup},
    ScraperAdminSettings,
};
use async_trait::async_trait;
use std::sync::Arc;

/// Compatibility resolver path; proxy configuration is owned by Scrapyfy.
pub use arachnea_scrapyfy::scrapyfy::proxy_settings::configuration as proxy_configuration;

/// Compatibility adapter name using Stream's concrete reconstruction hooks.
pub type StreamAdminRuntimeAdapter =
    arachnea_scrapyfy::admin::ScrapyfyAdminRuntimeAdapter<ReloadableStreamScraper>;

#[async_trait]
impl AdminApplicationRuntime for ReloadableStreamScraper {
    fn proxy_runtime(&self) -> Option<Arc<arachnea_proxy::server::LoopbackProxyRuntime>> {
        Some(self.current().proxy_handle().proxy_runtime())
    }

    async fn apply_proxy_settings(
        &self,
        settings: arachnea_proxy::server::ProxyListenerSettings,
        keys: Vec<arachnea_proxy::server::ProxyApiKey>,
        previous_keys: Vec<arachnea_proxy::server::ProxyApiKey>,
    ) -> Result<()> {
        ReloadableStreamScraper::apply_proxy_settings(self, settings, keys, previous_keys).await
    }

    fn shared_reload_scope(&self, service_store_id: &str) -> Option<&'static str> {
        crate::STREAM_RUNTIME_SERVICE_GROUPS
            .contains(&service_store_id)
            .then_some(crate::STREAM_SERVICE_GROUP_NAME)
    }

    async fn rebuild_validated_groups(
        &self,
        groups: &[ValidatedReloadGroup],
    ) -> Result<Option<RuntimeReloadReport>> {
        let Some(first) = groups.first() else {
            return Ok(None);
        };
        if self.shared_reload_scope(&first.service_store_id).is_none() {
            return Ok(None);
        }
        anyhow::ensure!(
            groups.iter().all(
                |group| self.shared_reload_scope(&group.service_store_id).is_some()
                    && Arc::ptr_eq(&group.inventory, &first.inventory)
            ),
            "Stream reload groups must share one validated inventory"
        );
        Ok(Some(self.rebuild_inventory(first.inventory.clone()).await?))
    }

    async fn rebuild_validated_group(
        &self,
        group: &ValidatedReloadGroup,
    ) -> Result<Option<RuntimeReloadReport>> {
        self.rebuild_validated_groups(std::slice::from_ref(group))
            .await
    }

    async fn apply_scraper_settings(&self, settings: &ScraperAdminSettings) -> Result<()> {
        ReloadableStreamScraper::apply_scraper_settings(self, settings).await
    }
}
