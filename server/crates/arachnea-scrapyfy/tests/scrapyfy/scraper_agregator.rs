pub(crate) use super::test_support::configure_test_application_data_dir;
use super::test_support::*;
#[cfg(feature = "arachnea-proxy")]
#[tokio::test]
async fn replacement_preserves_shared_proxy_history_during_active_response() -> anyhow::Result<()> {
    configure_test_application_data_dir();
    use arachnea_proxy::core::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let store = memory_proxy_store()?;
            let session_store = memory_session_store()?;
            let old = ScraperAgregator::new_with_proxy_handle_and_typed_stores(
                SharedProxyConfigHandle::new(), store.clone(), session_store.clone(),
            );
            let mut replacement = ScraperAgregator::new_with_proxy_handle_and_typed_stores(
                SharedProxyConfigHandle::with_runtime(old.proxy_handle.proxy_runtime()), store, session_store,
            );
            replacement.set_proxy_repositories(old.proxy_repository.clone(), old.proxy_preferences.clone());
            let snapshot = old.provider_snapshot(&[]);
            let runtime = old.proxy_handle.proxy_runtime();
            assert!(Arc::ptr_eq(&runtime, &snapshot.proxy_handle.proxy_runtime()));
            assert!(Arc::ptr_eq(&runtime, &replacement.proxy_handle.proxy_runtime()));
            let client = old.create_http_client(ScraperHttpConfig::default());
            assert!(Arc::ptr_eq(&runtime, &client.proxy_handle().proxy_runtime()));
            assert!(Arc::ptr_eq(&snapshot.proxy_preferences, &old.proxy_preferences));
            assert!(Arc::ptr_eq(&replacement.proxy_repository, &old.proxy_repository));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let address = listener.local_addr()?;
            let (received_tx, received_rx) = tokio::sync::oneshot::channel();
            let (release_tx, release_rx) = tokio::sync::oneshot::channel();
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await?;
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(stream.read_u8().await?);
                    anyhow::ensure!(head.len() <= 8192, "fixture header limit");
                }
                received_tx.send(()).map_err(|_| anyhow::anyhow!("receiver dropped"))?;
                release_rx.await?;
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").await?;
                stream.shutdown().await?;
                Ok::<_, anyhow::Error>(())
            });
            let proxy: ProxyRecord = serde_json::from_value(serde_json::json!({
                "host": "127.0.0.1", "port": address.port(), "country": "BE", "protocol": "Http",
                "status": "ok", "http_forwarding": "available", "https_tunnel": "available"
            }))?;
            old.proxy_repository.save_many(std::slice::from_ref(&proxy)).await?;
            let inventory = ProxyInventory::new(InventoryConfig::default(), None, None)
                .with_proxy_repository(old.proxy_repository.clone())
                .with_preference_repository(old.proxy_preferences.clone());
            inventory.add_or_update(vec![proxy.clone()]).await;
            let core = ArachneaProxyCore::new(ProxyConfig::default())?.with_proxy_inventory(inventory)
                .with_parameter_handler(DynamicCountryRoutingProxyHandler::new(CoexistencePolicy::DynamicOnly));
            let mut context = ClientContext::new();
            context.insert(PROXY_PARAMETER_COUNTRIES, ClientParameter::String("[\"BE\"]".into()));
            let destination = Destination::host_port("origin.example", 80).with_protocol(ApplicationProtocol::Http);
            let selected = core.select_for_request(ConnectRequest::new(destination.clone()).with_client_context(context)).await?;
            let token = selected.selection_token.clone().unwrap();
            let request = tokio::spawn(async move {
                let mut outgoing = selected.core.connect_http_request(ConnectRequest::new(destination)).await?;
                outgoing.stream.write_all(b"GET http://origin.example/ HTTP/1.1\r\nHost: origin.example\r\nConnection: close\r\n\r\n").await?;
                let mut response = Vec::new();
                outgoing.stream.read_to_end(&mut response).await?;
                anyhow::ensure!(response.starts_with(b"HTTP/1.1 200"), "expected success");
                token.record_http_response(200).await;
                token.record_accepted().await;
                Ok::<_, anyhow::Error>(())
            });
            received_rx.await?;
            drop(old);
            release_tx.send(()).map_err(|_| anyhow::anyhow!("server dropped"))?;
            request.await??;
            server.await??;
            let restored = ProxyInventory::new(InventoryConfig::default(), None, None)
                .with_proxy_repository(replacement.proxy_repository.clone())
                .with_preference_repository(replacement.proxy_preferences.clone());
            let destination = Destination::host_port("origin.example", 80).with_protocol(ApplicationProtocol::Http);
            assert_eq!(restored.select_for_destination("BE", false, Some(&destination)).await?.authority(), proxy.authority());
            let key = ProxyDestinationPreference::destination_key(&destination);
            assert_eq!(snapshot.proxy_preferences.get(&key).await?.unwrap().endpoints.len(), 1);
            Ok(())
        }).await?
}

use super::*;

use std::collections::HashMap;

#[tokio::test]
async fn execute_query_async_keeps_successes_in_config_order() {
    let (mut aggregator, dir) = setup_aggregator_sources(&[
        (
            "first",
            &static_source("first", "{marker}")
                .replace(
                    "queries:",
                    r#"service_types: [test, secondary]
parameters:
  - name: marker
    value: first
    label: Marker
    editor: {type: regex, pattern: '.*', message: Invalid marker}
queries:"#,
                )
                .replace("value: {marker}", "value: \"{marker}\""),
        ),
        ("second", &static_source("second", "second")),
    ]);

    use crate::{ServiceGroupManifest, ServiceInventory, ServiceInventoryConfig};
    std::fs::write(
        dir.join("services.json"),
        r#"[
        {"path":"first.yaml"}, {"path":"second.yaml"}, {"path":"./first.yaml"}
    ]"#,
    )
    .unwrap();
    let mut config =
        ServiceInventoryConfig::legacy(&dir.join("services.json").to_string_lossy(), "test");
    for name in ["secondary", "unused"] {
        config.groups.push(ServiceGroupManifest {
            name: name.into(),
            manifest_path: format!("{name}.json"),
            replacement_path: None,
        });
    }
    config.validate_group_names = true;
    let parsed = std::cell::Cell::new(0);
    let inventory = Arc::new(
        ServiceInventory::discover_with(config.clone(), |_, bytes| {
            parsed.set(parsed.get() + 1);
            Ok(serde_yaml::from_slice(bytes)?)
        })
        .unwrap(),
    );
    assert_eq!(parsed.get(), 2);
    assert_eq!(inventory.registrations("test").len(), 2);
    assert!(Arc::ptr_eq(
        &inventory.registrations("test")[0].definition,
        &inventory.registrations("secondary")[0].definition
    ));
    aggregator.set_service_inventory(inventory.clone());
    aggregator
        .add_service_inventory_group(inventory.clone(), "test")
        .unwrap();
    aggregator
        .add_service_inventory_group(inventory.clone(), "secondary")
        .unwrap();
    assert_eq!(
        aggregator
            .query_services()
            .map(|group| group.name.as_str())
            .collect::<Vec<_>>(),
        ["test", "secondary"]
    );
    assert!(std::ptr::eq(
        aggregator.get_query_collection("test", "first").unwrap(),
        aggregator
            .get_query_collection("secondary", "first")
            .unwrap()
    ));

    let mut configured = ScraperAgregator::new_with_proxy_handle(SharedProxyConfigHandle::new());
    crate::service_parameters_store::replace_parameter_values(
        configured.service_parameters.as_ref(),
        &crate::SourceServiceKey::new("secondary", "first"),
        HashMap::from([("marker".into(), "changed".into())]),
    )
    .await
    .unwrap();
    configured
        .add_service_inventory_group(inventory.clone(), "test")
        .unwrap();
    configured
        .add_service_inventory_group(inventory.clone(), "secondary")
        .unwrap();
    assert!(!std::ptr::eq(
        configured.get_query_collection("test", "first").unwrap(),
        configured
            .get_query_collection("secondary", "first")
            .unwrap()
    ));
    for (group, expected) in [("test", "first"), ("secondary", "changed")] {
        let rows = configured
            .execute_query_on_source(group, "first", "probe", &HashMap::new(), None)
            .await
            .unwrap();
        assert_eq!(value_from_row(&rows[0]), Some(expected));
    }
    let policy = Arc::new(crate::PersistenceSourceEnabled::with_typed_store(
        crate::source_enabled::memory_source_store().unwrap(),
    ));
    policy
        .set_enabled(&crate::SourceServiceKey::new("secondary", "first"), false)
        .await
        .unwrap();
    let mut activation = ScraperAgregator::new_with_proxy_handle(SharedProxyConfigHandle::new());
    activation.set_source_enabled(policy);
    activation
        .add_service_inventory_group(inventory.clone(), "test")
        .unwrap();
    activation
        .add_service_inventory_group(inventory.clone(), "secondary")
        .unwrap();
    assert_eq!(
        activation.source_names_in_group("test"),
        ["first", "second"]
    );
    assert!(activation.source_names_in_group("secondary").is_empty());
    assert_eq!(
        activation
            .service_catalog("secondary")
            .unwrap()
            .entries
            .len(),
        1
    );

    #[cfg(feature = "arachnea-proxy")]
    {
        let snapshot = aggregator.provider_snapshot(&["test", "secondary"]);
        assert!(Arc::ptr_eq(
            snapshot.service_inventory().unwrap(),
            &inventory
        ));
        assert!(!std::ptr::eq(
            snapshot.get_query_collection("test", "first").unwrap(),
            aggregator.get_query_collection("test", "first").unwrap()
        ));
    }

    let result = aggregator
        .execute_query_async(
            &RequestControlerContext::default(),
            QueryParameters::default(),
            "test",
            "probe",
            &HashMap::new(),
            crate::ScraperAggregationOptions {
                source_params: None,
                scrapper_list: None,
                query_media_type_filter: None,
                fields_filters: None,
                source_field_name: None,
                operation: "probe",
            },
        )
        .await;

    assert!(result.is_ok(), "full success should not produce errors");
    assert_eq!(result.data.len(), 2);
    assert_eq!(value_from_row(&result.data[0]), Some("first"));
    assert_eq!(value_from_row(&result.data[1]), Some("second"));
    #[cfg(feature = "arachnea-proxy")]
    {
        use futures::StreamExt;
        let mut batches = aggregator.proxy_source_batches("test", "probe", HashMap::new(), false);
        let mut values = Vec::new();
        while let Some(batch) = batches.next().await {
            for row in batch.expect("discovery source should succeed") {
                assert!(row.contains_key("proxy_source"));
                values.push(value_from_row(&row).unwrap().to_string());
            }
        }
        values.sort();
        assert_eq!(values, ["first", "second"]);
    }

    std::fs::write(
        dir.join("services.json"),
        r#"[{"path":"first.yaml"}, {"path":"./first.yaml", "enabled":false}]"#,
    )
    .unwrap();
    let conflicting = Arc::new(ServiceInventory::discover(config.clone()).unwrap());
    for group in ["test", "secondary"] {
        let failures = conflicting.catalog(group).failures;
        assert_eq!(failures.len(), 1);
        assert_eq!(
            failures[0].reason,
            crate::ServiceCatalogFailureReason::Duplicate
        );
        assert!(failures[0].message.contains("first.yaml"));
        assert!(failures[0].message.contains("services.json"));
    }
    let mut rejected = ScraperAgregator::new_with_proxy_handle(SharedProxyConfigHandle::new());
    assert!(rejected
        .add_service_inventory_group(conflicting, "test")
        .is_err());
    assert!(rejected.source_names_in_group("test").is_empty());
    std::fs::write(
        dir.join("other.yaml"),
        "id: first\nservice_types: [secondary]\nqueries: []\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("first.yaml"),
        "id: first\nservice_types: [test]\nqueries: []\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("services.json"),
        r#"[{"path":"first.yaml"}, {"path":"other.yaml"}]"#,
    )
    .unwrap();
    let disjoint = ServiceInventory::discover(config.clone()).unwrap();
    assert!(disjoint.validate_group("test").is_ok());
    assert!(disjoint.validate_group("secondary").is_ok());
    std::fs::write(
        dir.join("other.yaml"),
        "id: first\nservice_types: [test]\nqueries: []\n",
    )
    .unwrap();
    let duplicate = ServiceInventory::discover(config.clone()).unwrap();
    let error = duplicate.validate_group("test").unwrap_err().to_string();
    assert!(error.contains("first.yaml") && error.contains("other.yaml"));
    std::fs::write(dir.join("first.yaml"), "id: first\nservice_types: [test, secondary]\nqueries:\n  - {name: probe, scraper_type: static}\n  - {name: probe, scraper_type: static}\n").unwrap();
    std::fs::write(dir.join("services.json"), r#"[{"path":"first.yaml"}]"#).unwrap();
    let invalid = ServiceInventory::discover(config).unwrap();
    for group in ["test", "secondary"] {
        let error = invalid.validate_group(group).unwrap_err().to_string();
        assert!(error.contains("Duplicate query probe") && error.contains("first.yaml"));
    }
    assert!(rejected
        .add_query_collection_from_files_yaml(
            "test",
            vec![dir.join("missing.yaml").to_string_lossy().into_owned()]
        )
        .is_err());
    std::fs::remove_dir_all(dir).expect("test service directory should be removed");
}

#[tokio::test]
async fn execute_query_async_preserves_partial_success_and_error_code() {
    let failing_url = "not-a-valid-url";
    let (aggregator, dir) = setup_aggregator_sources(&[
        ("success", &static_source("success", "kept")),
        ("failure", &failing_html_source("failure", failing_url)),
    ]);

    let result = aggregator
        .execute_query_async(
            &RequestControlerContext::default(),
            QueryParameters::default(),
            "test",
            "probe",
            &HashMap::new(),
            crate::ScraperAggregationOptions {
                source_params: None,
                scrapper_list: None,
                query_media_type_filter: None,
                fields_filters: None,
                source_field_name: None,
                operation: "probe",
            },
        )
        .await;

    assert_eq!(
        result.data.len(),
        1,
        "successful source data should be kept"
    );
    assert_eq!(value_from_row(&result.data[0]), Some("kept"));
    assert_eq!(result.errors.len(), 1, "failed source should be reported");
    let error = &result.errors[0];
    assert_eq!(error.operation, "probe");
    assert_eq!(error.source.as_deref(), Some("failure"));
    assert!(matches!(&error.origin, ScraperErrorOrigin::Backend));
    assert!(error.code.to_string().starts_with("ARACHNEA_E"));
    assert!(!error.message.is_empty());
    #[cfg(feature = "arachnea-proxy")]
    {
        use arachnea_proxy::core::{
            ArachneaProxyCore, CoexistencePolicy, DynamicCountryRoutingProxyHandler, ProxyConfig,
        };
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(stream.read_u8().await.unwrap());
                assert!(head.len() <= 8192);
            }
            assert!(!String::from_utf8_lossy(&head)
                .to_ascii_lowercase()
                .contains("arachnea-proxy-fallback-direct"));
            let body = "<html><title>recovered</title></html>";
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let yaml = failing_html_source("fallback", &url).replace(
            "id: fallback",
            "id: fallback\nhttp:\n  proxy_countries: [BE]",
        );
        let (aggregator, fallback_dir) = setup_aggregator_sources(&[
            ("success", &static_source("success", "kept")),
            ("fallback", &yaml),
        ]);
        let core = ArachneaProxyCore::new(ProxyConfig::default())
            .unwrap()
            .with_fallback_direct(true)
            .with_parameter_handler(DynamicCountryRoutingProxyHandler::new(
                CoexistencePolicy::DynamicOnly,
            ));
        aggregator
            .get_proxy_handle()
            .set_proxy(HttpProxyConfig::Arachnea(Box::new(core)));
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            aggregator.execute_query_async(
                &RequestControlerContext::default(),
                QueryParameters::from_cache_type(CacheType::ClientCache),
                "test",
                "probe",
                &HashMap::new(),
                crate::ScraperAggregationOptions {
                    source_params: None,
                    scrapper_list: None,
                    query_media_type_filter: None,
                    fields_filters: None,
                    source_field_name: None,
                    operation: "get_entry",
                },
            ),
        )
        .await
        .unwrap();
        server.await.unwrap();
        assert_eq!(result.data.len(), 2);
        assert_eq!(value_from_row(&result.data[0]), Some("kept"));
        assert_eq!(value_from_row(&result.data[1]), Some("recovered"));
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.errors[0].source.as_deref(), Some("fallback"));
        assert_eq!(result.errors[0].operation, "get_entry");
        assert!(result.errors[0].message.contains("using direct fallback"));
        assert!(result.global_etag.is_none());
        std::fs::remove_dir_all(fallback_dir).unwrap();
    }
    // Extend partial-success coverage to a failed guide on a successful channel list.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let state = Arc::new(std::sync::Mutex::new(("First".to_string(), 200u16, 200u16)));
    let server_state = Arc::clone(&state);
    let server_origin = origin.clone();
    let server = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(socket.read_u8().await.unwrap());
                assert!(head.len() < 8192);
            }
            let head = String::from_utf8(head).unwrap();
            let guide = head.starts_with("GET /guide ");
            let (title, guide_status, root_status) = server_state.lock().unwrap().clone();
            // A stable root ETag cannot validate the independent guide response.
            assert!(!head.to_ascii_lowercase().contains("if-none-match:"));
            if guide && title == "Timeout" {
                tokio::time::sleep(std::time::Duration::from_secs(9)).await;
            }
            let status = if guide { guide_status } else { root_status };
            let body = if guide {
                serde_json::json!({"programs": [
                    {"key":"show", "title":title, "start":90, "end":110},
                    {"key":"show", "title":"duplicate", "start":90, "end":110},
                    {"title":"Ended", "start":80, "end":100},
                    {"title":"Future", "start":200, "end":210},
                    {"title":"Unknown end", "start":150},
                    {"title":"Broken interval", "start":160, "end":159},
                    {"title":"Missing start"}
                ]})
            } else {
                serde_json::json!({"channels": [
                    {"title":"Channel", "link":"a", "guide":format!("{server_origin}/guide")},
                    {"title":"No guide", "link":"b"}
                ]})
            }
            .to_string();
            let reason = if status == 200 { "OK" } else { "Forbidden" };
            socket.write_all(format!("HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nETag: \"fixed-root\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        }
    });
    let yaml = r#"
id: optional
http:
  mode: direct
  error_on_statuses: [403]
queries:
  - name: probe
    scraper_type: json
    base_url: ORIGIN
    query_url: ORIGIN/channels
    row_pointer: /
    result_item_field: entries
    entries:
      - name: entries
        type: object[]
        pointer: /channels/*
        entries:
          - {name: value, type: string, pointer: /title}
          - {name: link, type: string, pointer: /link}
          - name: programs
            type: object[]
            nullable: false
            pointer: /guide
            sub_queries:
              - scraper_type: json
                optional: true
                row_pointer: /
                entries:
                  - name: programs
                    type: object[]
                    pointer: /programs/*
                    entries:
                      - {name: key, type: string, pointer: /key}
                      - {name: title, type: string, pointer: /title}
                      - {name: start, type: number, pointer: /start}
                      - {name: end, type: number, pointer: /end}
    post_process:
      - type: append_static_items
        target: entries
        unique_field: link
        items:
          - {link: c, value: Static}
      - type: normalize_intervals
        source: entries
        nested_source: programs
        title: title
        key: key
        start: start
        end: end
"#
    .replace("ORIGIN", &origin);
    let (enriched, guide_dir) = setup_aggregator_sources(&[("optional", &yaml)]);
    let params = HashMap::from([("start".into(), "100".into()), ("end".into(), "200".into())]);
    let mut tag = None;
    for (title, guide_status, root_status) in [
        ("First", 200, 200),
        ("First", 200, 200),
        ("Changed", 200, 200),
        ("Changed", 403, 200),
        ("Changed", 200, 403),
        ("Timeout", 200, 200),
    ] {
        *state.lock().unwrap() = (title.into(), guide_status, root_status);
        let mut context = RequestControlerContext::default();
        if let Some(value) = &tag {
            context = context.with_header("If-None-Match", value);
        }
        let reply = enriched
            .execute_query_async(
                &context,
                QueryParameters::from_cache_type(CacheType::FullCache),
                "test",
                "probe",
                &params,
                crate::ScraperAggregationOptions {
                    source_params: None,
                    scrapper_list: None,
                    query_media_type_filter: None,
                    fields_filters: None,
                    source_field_name: Some("source"),
                    operation: "list_lives",
                },
            )
            .await;
        if root_status == 403 {
            assert!(reply.data.is_empty());
            assert_eq!(reply.errors.len(), 1);
            assert!(reply.global_etag.is_none());
        } else if guide_status == 403 || title == "Timeout" {
            assert_eq!(
                reply.data.len(),
                3,
                "guide failure diagnostics: {:?}",
                reply.errors
            );
            assert_eq!(reply.errors.len(), 1);
            assert_eq!(reply.errors[0].source.as_deref(), Some("optional"));
            assert!(reply.errors[0].message.contains("optional enrichment"));
            if title == "Timeout" {
                assert!(reply.errors[0].message.contains("budget exceeded"));
            }
            assert!(reply.global_etag.is_none());
            for row in &reply.data {
                assert_eq!(
                    serde_json::to_value(&row["programs"]).unwrap(),
                    serde_json::json!([])
                );
            }
            let key = server_cache_key(
                "test",
                "optional",
                "probe",
                &params,
                None,
                None,
                enriched
                    .get_query_collection("test", "optional")
                    .unwrap()
                    .yaml_hash(),
            );
            assert!(enriched.server_cache.load_entry(&key).await.is_none());
        } else {
            assert!(reply.errors.is_empty(), "{:?}", reply.errors);
            if title == "First" && tag.is_some() {
                assert_eq!(reply.global_etag, tag);
                assert!(
                    reply.data.is_empty(),
                    "unchanged enriched result should use the conditional response"
                );
            } else {
                assert_eq!(reply.data.len(), 3);
                let programs = serde_json::to_value(&reply.data[0]["programs"]).unwrap();
                assert_eq!(programs.as_array().unwrap().len(), 2);
                assert_eq!(programs[0]["title"], title);
                assert_eq!(programs[0]["start"], 90);
                assert!(programs[1].get("end").is_none());
                assert_eq!(
                    serde_json::to_value(&reply.data[1]["programs"]).unwrap(),
                    serde_json::json!([])
                );
                assert_eq!(
                    serde_json::to_value(&reply.data[2]["programs"]).unwrap(),
                    serde_json::json!([])
                );
                if tag.is_some() {
                    assert_ne!(
                        reply.global_etag, tag,
                        "guide-only changes must invalidate the result"
                    );
                }
            }
            tag = reply.global_etag;
            let key = server_cache_key(
                "test",
                "optional",
                "probe",
                &params,
                None,
                None,
                enriched
                    .get_query_collection("test", "optional")
                    .unwrap()
                    .yaml_hash(),
            );
            let cached = enriched.server_cache.load_entry(&key).await.unwrap();
            assert_eq!(
                serde_json::to_value(&cached.rows[2]["programs"]).unwrap(),
                serde_json::json!([])
            );
            let mut tomorrow = params.clone();
            tomorrow.insert("start".into(), "200".into());
            tomorrow.insert("end".into(), "300".into());
            assert_ne!(
                key,
                server_cache_key(
                    "test",
                    "optional",
                    "probe",
                    &tomorrow,
                    None,
                    None,
                    enriched
                        .get_query_collection("test", "optional")
                        .unwrap()
                        .yaml_hash()
                )
            );
        }
    }
    assert!(
        !server.is_finished(),
        "HTTP fixture failed before validation completed"
    );
    server.abort();
    std::fs::remove_dir_all(guide_dir).unwrap();

    std::fs::remove_dir_all(dir).expect("test service directory should be removed");
}

#[tokio::test]
async fn execute_query_async_reports_all_failed_sources_in_config_order() {
    let failing_url = "not-a-valid-url";
    let (aggregator, dir) = setup_aggregator_sources(&[
        ("first", &failing_html_source("first", failing_url)),
        ("second", &failing_html_source("second", failing_url)),
    ]);

    let result = aggregator
        .execute_query_async(
            &RequestControlerContext::default(),
            QueryParameters::default(),
            "test",
            "probe",
            &HashMap::new(),
            crate::ScraperAggregationOptions {
                source_params: None,
                scrapper_list: None,
                query_media_type_filter: None,
                fields_filters: None,
                source_field_name: None,
                operation: "probe",
            },
        )
        .await;

    assert!(
        result.data.is_empty(),
        "all failed sources should produce no data"
    );
    assert_eq!(result.errors.len(), 2);
    assert_eq!(result.errors[0].source.as_deref(), Some("first"));
    assert_eq!(result.errors[1].source.as_deref(), Some("second"));
    assert!(result
        .errors
        .iter()
        .all(|error| error.code.to_string().starts_with("ARACHNEA_E")));
    std::fs::remove_dir_all(dir).expect("test service directory should be removed");
}

#[tokio::test]
async fn execute_query_async_reports_pre_execution_error_without_source() {
    let aggregator = ScraperAgregator::new_with_proxy_handle(SharedProxyConfigHandle::new());
    let result = aggregator
        .execute_query_async(
            &RequestControlerContext::default(),
            QueryParameters::default(),
            "missing",
            "probe",
            &HashMap::new(),
            crate::ScraperAggregationOptions {
                source_params: None,
                scrapper_list: None,
                query_media_type_filter: None,
                fields_filters: None,
                source_field_name: None,
                operation: "probe",
            },
        )
        .await;

    assert!(result.data.is_empty());
    assert_eq!(result.errors.len(), 1);
    let error = &result.errors[0];
    assert_eq!(error.operation, "probe");
    assert!(error.source.is_none());
    assert!(error.code.to_string().starts_with("ARACHNEA_E"));
}
