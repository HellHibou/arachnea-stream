use super::test_support::*;
use anyhow::Result;

#[test]
#[ignore = "requires live third-party providers; run manually with --ignored"]
fn test_all_services() {
    super::test_support::test_all_services().expect("Discovered service checks failed");
}

#[test]
#[ignore = "requires live third-party providers; select sources with ARACHNEA_TEST_QUERY_SOURCE and run with --ignored"]
fn test_service() {
    super::test_support::test_service().expect("Selected source checks failed");
}

#[test]
pub fn test_query_service_stream_metadata() -> Result<()> {
    crate::test_support::configure_test_application_data_dir();
    let mut config = arachnea_scrapyfy::ServiceInventoryConfig::bundled();
    config.manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../services/services.json")
        .to_string_lossy()
        .into_owned();
    let credentials = arachnea_core::persistence::FileCredentialsStore::new(
        std::env::temp_dir().join("arachnea-inventory-test-credentials.json"),
    )
    .as_arc();
    let options =
        super::StreamScraperBuildOptions::new(credentials, super::memory_application_stores()?)
            .with_service_inventory_config(config);
    let scraper = super::StreamScraper::from_options(&options)?;
    let groups = scraper
        .scraper_agregator
        .query_services()
        .map(|group| group.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(groups, arachnea_scrapyfy::BUNDLED_SERVICE_GROUPS);
    assert_eq!(scraper.load_service_catalog(None)?.len(), 29);
    assert!(scraper
        .scraper_agregator
        .service_catalog("arachnea-translation")
        .is_some());
    for group in [
        crate::STREAM_SERVICE_GROUP_NAME,
        crate::STREAM_RESOLVER_GROUP_NAME,
    ] {
        assert!(scraper
            .scraper_agregator
            .source_names_in_group(group)
            .contains(&"youtube".to_string()));
    }
    let mut upgrade_options = options.clone();
    upgrade_options.stores = super::memory_application_stores()?;
    let policy = arachnea_scrapyfy::PersistenceSourceEnabled::with_typed_store(
        upgrade_options.stores.source_enabled.clone(),
    );
    tokio::runtime::Runtime::new()?.block_on(policy.set_enabled(
        &arachnea_scrapyfy::SourceServiceKey::new(crate::STREAM_SERVICE_GROUP_NAME, "youtube"),
        false,
    ))?;
    let upgraded = super::StreamScraper::from_options(&upgrade_options)?;
    assert!(!upgraded
        .scraper_agregator
        .source_names_in_group(crate::STREAM_SERVICE_GROUP_NAME)
        .contains(&"youtube".to_string()));
    assert!(upgraded
        .scraper_agregator
        .source_names_in_group(crate::STREAM_RESOLVER_GROUP_NAME)
        .contains(&"youtube".to_string()));
    {
        use arachnea_core::controler::RequestControlerContext;
        use arachnea_core::persistence::credentials_store::StoredCredentials;
        use arachnea_scrapyfy::{
            admin::{
                AdminApplicationRuntime, AdminServiceGroupConfig, ReloadCoordinator,
                RuntimeReloadReport, ScrapyfyAdminRuntimeAdapter, ValidatedReloadGroup,
            },
            PersistenceSourceEnabled, ScraperRuntimeOptions, ServiceInventory, SourceServiceKey,
            TypedServiceCredentialsStore,
        };
        use std::{
            collections::HashMap,
            sync::{
                atomic::{AtomicUsize, Ordering},
                Arc, Mutex,
            },
        };

        struct ObservedRuntime {
            runtime: Arc<crate::ReloadableStreamScraper>,
            builds: AtomicUsize,
            corrupt_before_build: Mutex<Option<std::path::PathBuf>>,
            validated: Mutex<Option<Arc<ServiceInventory>>>,
        }
        #[async_trait::async_trait]
        impl AdminApplicationRuntime for ObservedRuntime {
            fn shared_reload_scope(&self, group: &str) -> Option<&'static str> {
                self.runtime.shared_reload_scope(group)
            }
            async fn rebuild_validated_group(
                &self,
                group: &ValidatedReloadGroup,
            ) -> Result<Option<RuntimeReloadReport>> {
                self.runtime.rebuild_validated_group(group).await
            }
            async fn rebuild_validated_groups(
                &self,
                groups: &[ValidatedReloadGroup],
            ) -> Result<Option<RuntimeReloadReport>> {
                self.builds.fetch_add(1, Ordering::SeqCst);
                assert!(groups
                    .iter()
                    .all(|group| Arc::ptr_eq(&group.inventory, &groups[0].inventory)));
                *self.validated.lock().unwrap() = Some(groups[0].inventory.clone());
                if let Some(path) = self.corrupt_before_build.lock().unwrap().take() {
                    std::fs::write(path, "invalid YAML: [")?;
                }
                self.runtime.rebuild_validated_groups(groups).await
            }
            async fn apply_scraper_settings(
                &self,
                settings: &arachnea_scrapyfy::ScraperAdminSettings,
            ) -> Result<()> {
                self.runtime.apply_scraper_settings(settings).await
            }
        }

        let directory = TemporaryDirectory::new()?;
        let root = &directory.0;
        let yaml = r#"id: youtube
service_types: [arachnea-stream, arachnea-stream-hoster]
constants:
  - {name: proxy_countries, value: '[]'}
parameters:
  - name: marker
    value: initial
    label: Marker
    editor: {type: regex, pattern: '^[a-z]+$', message: Invalid marker}
queries:
  - name: service_stream_metadata
    scraper_type: static
    entries:
      - {name: id, type: string, value: youtube}
      - {name: title, type: string, value: Initial}
  - name: search
    scraper_type: static
    entries:
      - {name: value, type: string, value: '{marker}'}
  - name: resolve_stream
    scraper_type: static
    entries:
      - {name: value, type: string, value: '{marker}'}
      - {name: title, type: string, value: '{url}|{query_url}|{origine}'}
      - name: streams
        type: object[]
        value:
          - {type: hls}
        entries:
          - name: url
            type: string
            value: 'https://cdn.test/{marker}.m3u8'
            actions:
              - type: resolve_url
                proxy: true
                proxy_headers:
                  Referer: '{url}'
                  Arachnea-Proxy-Countries: '{proxy_countries}'
                proxy_replace_all:
                  - pattern: '(?m)(^|URI=")(https?://[^"\r\n]+)'
                    replacement: '${1}{proxy_inherited}/${2}'
                    content_types: [application/vnd.apple.mpegurl, application/x-mpegurl, audio/mpegurl, audio/x-mpegurl]
  - name: can_resolve_url
    scraper_type: static
    entries:
      - {name: resolver, type: string, value: youtube}
  - name: can_resolve_html
    scraper_type: static
    entries: []
  - name: internal_lookup
    scraper_type: static
    entries: []
"#;
        std::fs::write(root.join("shared.yaml"), yaml)?;
        let mut config = arachnea_scrapyfy::ServiceInventoryConfig::bundled();
        config.manifest_path = root.join("services.json").to_string_lossy().into_owned();
        let mut imports = Vec::new();
        for group in &config.groups {
            let path = root.join(&group.manifest_path);
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(
                &path,
                if group.name == crate::STREAM_SERVICE_GROUP_NAME {
                    r#"[{"path":"../shared.yaml"}]"#
                } else {
                    "[]"
                },
            )?;
            imports.push(serde_json::json!({"import":group.manifest_path}));
        }
        std::fs::write(root.join("services.json"), serde_json::to_vec(&imports)?)?;
        let stores = super::memory_application_stores()?;
        let credentials = Arc::new(TypedServiceCredentialsStore::new(
            stores.source_enabled.clone(),
            [7; 32],
            crate::STREAM_SERVICE_GROUP_NAME,
        ));
        let options = super::StreamScraperBuildOptions::new(credentials.clone(), stores.clone())
            .with_service_inventory_config(config);
        let runtime = Arc::new(crate::ReloadableStreamScraper::new(
            options.clone(),
            ScraperRuntimeOptions::default(),
        )?);
        let observed = Arc::new(ObservedRuntime {
            runtime: runtime.clone(),
            builds: AtomicUsize::new(0),
            corrupt_before_build: Mutex::new(None),
            validated: Mutex::new(None),
        });
        let adapter = Arc::new(ScrapyfyAdminRuntimeAdapter::new(
            Default::default(),
            root.join("config.json"),
            credentials.clone(),
            observed.clone(),
            None,
        ));
        let groups = runtime
            .current()
            .scraper_agregator
            .query_services()
            .map(|group| AdminServiceGroupConfig {
                service_store_id: group.name.clone(),
                manifest_path: group.json_path.clone(),
                inventory_config: runtime
                    .current()
                    .scraper_agregator
                    .service_inventory_config(&group.name),
            })
            .collect::<Vec<_>>();
        let hoster = groups
            .iter()
            .find(|group| group.service_store_id == crate::STREAM_RESOLVER_GROUP_NAME)
            .unwrap()
            .clone();
        let coordinator = ReloadCoordinator::new(groups, stores.source_enabled.clone(), adapter);
        let executor = tokio::runtime::Runtime::new()?;
        executor.block_on(async {
            let policy = PersistenceSourceEnabled::with_typed_store(stores.source_enabled.clone());
            let catalogue_key = SourceServiceKey::new(crate::STREAM_SERVICE_GROUP_NAME, "youtube");
            let hoster_key = SourceServiceKey::new(crate::STREAM_RESOLVER_GROUP_NAME, "youtube");
            for (group, value) in [
                (crate::STREAM_SERVICE_GROUP_NAME, "catalogue"),
                (crate::STREAM_RESOLVER_GROUP_NAME, "hoster"),
            ] {
                arachnea_scrapyfy::service_parameters_store::replace_parameter_values(
                    stores.service_parameters.as_ref(),
                    &SourceServiceKey::new(group, "youtube"),
                    HashMap::from([("marker".into(), value.into())]),
                )
                .await?;
                credentials.set_credentials_for(
                    group,
                    "youtube",
                    StoredCredentials {
                        login: value.into(),
                        password: format!("{value}-password"),
                    },
                )?;
            }
            let before = runtime.current();
            let summary = coordinator.reload_all().await;
            assert!(
                summary.groups.iter().all(|group| group.applied),
                "{}",
                summary.log_summary()
            );
            assert_eq!(observed.builds.load(Ordering::SeqCst), 1);
            assert!(!Arc::ptr_eq(&before, &runtime.current()));
            let current = runtime.current();
            assert!(Arc::ptr_eq(
                current.scraper_agregator.service_inventory().unwrap(),
                observed.validated.lock().unwrap().as_ref().unwrap()
            ));
            let metadata = current
                .get_service(RequestControlerContext::default())
                .await?
                .0;
            let public = serde_json::to_value(&metadata.data)?;
            assert_eq!(public.as_array().unwrap().len(), 1);
            assert_eq!(public[0]["id"], "youtube");
            assert_eq!(
                public[0]["supported_queries"],
                serde_json::json!(["resolve_stream", "search", "service_stream_metadata"])
            );
            let searched = current
                .search(
                    RequestControlerContext::default(),
                    "trailer".into(),
                    vec![],
                    vec![],
                    1,
                    HashMap::new(),
                    vec!["youtube".into()],
                )
                .await?
                .0;
            assert_eq!(searched.data.len(), 1);
            assert_eq!(
                serde_json::to_value(searched.data)?[0]["value"],
                "catalogue"
            );
            for (group, query, expected) in [
                (crate::STREAM_SERVICE_GROUP_NAME, "search", "catalogue"),
                (
                    crate::STREAM_RESOLVER_GROUP_NAME,
                    "resolve_stream",
                    "hoster",
                ),
            ] {
                let rows = current
                    .scraper_agregator
                    .execute_query_on_source(
                        group,
                        "youtube",
                        query,
                        &HashMap::from([
                            (
                                "url".into(),
                                "https://youtube.com/watch?v=dQw4w9WgXcQ".into(),
                            ),
                            (
                                "query_url".into(),
                                "https://youtube.com/watch?v=dQw4w9WgXcQ".into(),
                            ),
                            ("origine".into(), "https://youtube.com".into()),
                        ]),
                        None,
                    )
                    .await?;
                assert_eq!(serde_json::to_value(rows)?[0]["value"], expected);
                assert_eq!(
                    credentials
                        .get_credentials_for(group, "youtube")?
                        .unwrap()
                        .login,
                    expected
                );
            }
            let mut facade = super::StreamScraper::from_options(&options)?;
            facade.player_resolver_endpoints.http_proxy_public_path = Some("/api/proxy".into());
            let target = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
            for (resolver_id, source, marker) in [
                (
                    crate::SCRAPER_QUERY_STREAM_RESOLVER_ID,
                    Some("youtube".into()),
                    "catalogue",
                ),
                (crate::GENERIC_STREAM_RESOLVER_ID, None, "hoster"),
            ] {
                let result = facade
                    .get_stream(
                        resolver_id.into(),
                        target.into(),
                        source,
                        vec!["FR".into()],
                        None,
                    )
                    .await?;
                let value = serde_json::to_value(result.data)?;
                assert_eq!(
                    value["title"],
                    format!("{target}|{target}|https://www.youtube.com")
                );
                let url = value["streams"][0]["url"].as_str().unwrap();
                assert!(url.starts_with("/api/proxy/opts_"));
                assert!(url.ends_with(&format!("https://cdn.test/{marker}.m3u8")));
                let encoded = url
                    .strip_prefix("/api/proxy/opts_")
                    .unwrap()
                    .split('/')
                    .next()
                    .unwrap();
                let decoded = base64::Engine::decode(
                    &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                    encoded,
                )?;
                let opts: serde_json::Value = serde_json::from_slice(&decoded)?;
                let headers = opts["headers"].as_array().unwrap();
                assert!(headers
                    .iter()
                    .any(|header| header[0] == "Referer" && header[1] == target));
                let countries = if resolver_id == crate::SCRAPER_QUERY_STREAM_RESOLVER_ID {
                    "[\"FR\"]"
                } else {
                    "[]"
                };
                assert!(headers.iter().any(|header| header[0]
                    == arachnea_proxy::PROXY_HEADER_PARAMETER_COUNTRIES
                    && header[1] == countries));
                assert_eq!(url.matches("/api/proxy/").count(), 1);

                assert!(opts["headers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|header| header[0] == arachnea_proxy::REPLACE_ALL_ACTION_HEADER));
            }
            policy.set_enabled(&catalogue_key, false).await?;
            assert!(coordinator
                .reload_all()
                .await
                .groups
                .iter()
                .all(|group| group.applied));
            assert!(runtime
                .current()
                .get_service(RequestControlerContext::default())
                .await?
                .0
                .data
                .is_empty());
            assert_eq!(
                runtime
                    .current()
                    .scraper_agregator
                    .source_names_in_group(crate::STREAM_RESOLVER_GROUP_NAME),
                ["youtube"]
            );
            let search = runtime
                .current()
                .search(
                    RequestControlerContext::default(),
                    "trailer".into(),
                    vec![],
                    vec![],
                    1,
                    HashMap::new(),
                    vec!["youtube".into()],
                )
                .await?
                .0;
            assert!(search.data.is_empty());
            assert_eq!(search.errors.len(), 1);
            let only_hoster = runtime
                .current()
                .get_stream(
                    crate::GENERIC_STREAM_RESOLVER_ID.into(),
                    target.into(),
                    None,
                    vec![],
                    None,
                )
                .await?;
            assert_eq!(
                serde_json::to_value(only_hoster.data)?["streams"][0]["url"],
                "https://cdn.test/hoster.m3u8"
            );
            policy.set_enabled(&catalogue_key, true).await?;
            policy.set_enabled(&hoster_key, false).await?;
            assert!(coordinator
                .reload_all()
                .await
                .groups
                .iter()
                .all(|group| group.applied));
            assert_eq!(
                runtime
                    .current()
                    .get_service(RequestControlerContext::default())
                    .await?
                    .0
                    .data
                    .len(),
                1
            );
            assert!(runtime
                .current()
                .scraper_agregator
                .source_names_in_group(crate::STREAM_RESOLVER_GROUP_NAME)
                .is_empty());
            let only_catalogue = runtime
                .current()
                .get_stream(
                    crate::SCRAPER_QUERY_STREAM_RESOLVER_ID.into(),
                    target.into(),
                    Some("youtube".into()),
                    vec![],
                    None,
                )
                .await?;
            assert_eq!(
                serde_json::to_value(only_catalogue.data)?["streams"][0]["url"],
                "https://cdn.test/catalogue.m3u8"
            );
            credentials.clear_credentials_for(crate::STREAM_SERVICE_GROUP_NAME, "youtube")?;
            assert_eq!(
                credentials
                    .get_credentials_for(crate::STREAM_RESOLVER_GROUP_NAME, "youtube")?
                    .unwrap()
                    .login,
                "hoster"
            );
            policy.set_enabled(&hoster_key, true).await?;
            let validated = arachnea_scrapyfy::admin::prepare_group_reload(&hoster, &policy)
                .await
                .map_err(|report| anyhow::anyhow!("{:?}", report))?;
            let before = runtime.current();
            assert!(
                runtime
                    .rebuild_validated_group(&validated)
                    .await?
                    .unwrap()
                    .applied
            );
            assert!(!Arc::ptr_eq(&before, &runtime.current()));

            let before = runtime.current();
            let builds = observed.builds.load(Ordering::SeqCst);
            arachnea_scrapyfy::service_parameters_store::replace_parameter_values(
                stores.service_parameters.as_ref(),
                &hoster_key,
                HashMap::from([("marker".into(), "invalid marker".into())]),
            )
            .await?;
            let failed = coordinator.reload_all().await;
            assert!(failed.groups.iter().all(|group| !group.applied));
            assert!(failed.log_summary().contains("Invalid stored parameters"));
            assert_eq!(observed.builds.load(Ordering::SeqCst), builds + 1);
            assert!(Arc::ptr_eq(&before, &runtime.current()));
            arachnea_scrapyfy::service_parameters_store::replace_parameter_values(
                stores.service_parameters.as_ref(),
                &hoster_key,
                HashMap::from([("marker".into(), "hoster".into())]),
            )
            .await?;
            std::fs::write(root.join("shared.yaml"), "invalid YAML: [")?;
            let failed = coordinator.reload_all().await;
            assert!(failed.groups.iter().all(|group| !group.applied));
            assert_eq!(observed.builds.load(Ordering::SeqCst), builds + 1);
            assert!(Arc::ptr_eq(&before, &runtime.current()));

            std::fs::write(
                root.join("shared.yaml"),
                yaml.replace("value: Initial", "value: Updated"),
            )?;
            *observed.corrupt_before_build.lock().unwrap() = Some(root.join("shared.yaml"));
            let accepted = coordinator.reload_all().await;
            assert!(
                accepted.groups.iter().all(|group| group.applied),
                "{}",
                accepted.log_summary()
            );
            assert_eq!(observed.builds.load(Ordering::SeqCst), builds + 2);
            let public = runtime
                .current()
                .get_service(RequestControlerContext::default())
                .await?
                .0;
            assert_eq!(serde_json::to_value(public.data)?[0]["title"], "Updated");
            let current = runtime.current();
            assert!(Arc::ptr_eq(
                current.scraper_agregator.service_inventory().unwrap(),
                observed.validated.lock().unwrap().as_ref().unwrap()
            ));
            let failed = coordinator.reload_all().await;
            assert!(failed.groups.iter().all(|group| !group.applied));
            assert_eq!(observed.builds.load(Ordering::SeqCst), builds + 2);
            assert!(Arc::ptr_eq(&current, &runtime.current()));
            Ok::<_, anyhow::Error>(())
        })?;
    }
    service_stream_metadata()
}

#[test]
#[ignore = "requires live third-party providers; select sources with ARACHNEA_TEST_QUERY_SOURCE and run with --ignored"]
pub fn test_query_load_home() -> Result<()> {
    load_home()
}

#[test]
#[ignore = "requires live third-party providers; select sources with ARACHNEA_TEST_QUERY_SOURCE and run with --ignored"]
pub fn test_query_search() -> Result<()> {
    search()
}

#[test]
#[ignore = "requires live third-party providers; select sources with ARACHNEA_TEST_QUERY_SOURCE and run with --ignored"]
pub fn test_query_get_entry() -> Result<()> {
    get_entry()
}
