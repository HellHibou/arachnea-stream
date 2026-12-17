use anyhow::Context;
/// Verifies that the YAML configuration can be deserialized
/// into a query collection and serialized back as YAML.
#[test]
fn service_configs_load_and_round_trip() -> super::Result<()> {
    for (declaration, expected) in [
        ("", None),
        (
            "service_types: [custom-catalogue, custom-hoster]\n",
            Some(vec![
                "custom-catalogue".to_string(),
                "custom-hoster".to_string(),
            ]),
        ),
    ] {
        let collection: super::ScraperQueryCollection =
            serde_yaml::from_str(&format!("id: custom\n{declaration}queries: []\n"))?;
        assert_eq!(collection.service_types(), expected.as_deref());
        let restored: super::ScraperQueryCollection =
            serde_yaml::from_str(&serde_yaml::to_string(&collection)?)?;
        assert_eq!(restored.service_types(), expected.as_deref());
    }
    for invalid in ["[]", "['']", "['  ']", "[custom, custom]", "null", "custom"] {
        assert!(
            serde_yaml::from_str::<super::ScraperQueryCollectionRaw>(&format!(
                "id: invalid\nservice_types: {invalid}\nqueries: []\n"
            ))
            .is_err(),
            "invalid service_types: {invalid}"
        );
    }

    let duplicate_queries = "id: duplicate\nservice_types: [catalogue, hoster]\nqueries:\n  - {name: probe, scraper_type: static}\n  - {name: probe, scraper_type: static}\n";
    assert!(serde_yaml::from_str::<super::ScraperQueryCollection>(duplicate_queries).is_err());

    let mut config = crate::ServiceInventoryConfig::bundled();
    config.manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../services/services.json")
        .to_string_lossy()
        .into_owned();
    let parsed = std::cell::Cell::new(0);
    let inventory = crate::ServiceInventory::discover_with(config, |_, bytes| {
        parsed.set(parsed.get() + 1);
        Ok(serde_yaml::from_slice(bytes)?)
    })?;
    for (group, count) in [
        ("arachnea-stream", 29),
        ("arachnea-stream-hoster", 17),
        ("arachnea-proxies", 5),
        ("arachnea-ip-countries", 1),
        ("arachnea-translation", 2),
    ] {
        let catalog = inventory.catalog(group);
        assert!(
            catalog.failures.is_empty(),
            "{group}: {:?}",
            catalog.failures
        );
        assert_eq!(catalog.entries.len(), count);
        assert!(catalog
            .entries
            .iter()
            .all(|entry| entry.manifest_path.is_file()));
    }
    assert_eq!(
        parsed.get(),
        53,
        "one YAML parse per canonical file and generation"
    );

    let mut directories =
        vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../services")];
    let mut count = 0;
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().and_then(|value| value.to_str()) == Some("yaml") {
                let collection =
                    super::ScraperQueryCollection::from_file_with(&path, serde_yaml::from_reader)
                        .with_context(|| format!("while parsing {}", path.display()))?;
                let group = path
                    .strip_prefix(
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../services"),
                    )?
                    .components()
                    .next()
                    .unwrap()
                    .as_os_str()
                    .to_str()
                    .unwrap();
                let expected_groups = if collection.name() == "youtube" {
                    vec![
                        "arachnea-stream".to_string(),
                        "arachnea-stream-hoster".to_string(),
                    ]
                } else {
                    vec![group.to_string()]
                };
                assert_eq!(collection.service_types(), Some(expected_groups.as_slice()));
                let yaml = serde_yaml::to_string(&collection)?;
                let restored: super::ScraperQueryCollection = serde_yaml::from_str(&yaml)?;
                assert_eq!(restored.name(), collection.name());
                assert_eq!(restored.service_types(), collection.service_types());
                if collection.name() == "tf1-fr" {
                    for (country, catalog) in [
                        ("fr", "fr-fr"),
                        ("be", "fr-be"),
                        ("lu", "fr-lu"),
                        ("ch", "fr-ch"),
                    ] {
                        let mut raw: super::ScraperQueryCollectionRaw =
                            serde_yaml::from_reader(std::fs::File::open(&path)?)?;
                        crate::scrapyfy::service_parameters::apply_overrides(
                            &mut raw.parameters,
                            &std::collections::HashMap::from([("country".into(), country.into())]),
                        )?;
                        let configured: super::ScraperQueryCollection = raw.try_into()?;
                        let values = configured.effective_parameters();
                        assert_eq!(
                            values
                                .iter()
                                .find(|value| value.name == "catalog_code")
                                .unwrap()
                                .value,
                            catalog
                        );
                        assert_eq!(
                            values
                                .iter()
                                .find(|value| value.name == "base_url")
                                .unwrap()
                                .value,
                            format!("https://www.tf1.fr/{catalog}")
                        );
                    }
                }
                count += 1;
            }
        }
    }
    assert_eq!(
        count, 53,
        "all production service configurations must be checked"
    );

    Ok(())
}

#[tokio::test]
async fn static_entry_actions_are_applied() -> super::Result<()> {
    let yaml = r#"
id: static-action-test
title: Static Action Test
metadata:
  languages: [fr]
constants:
  - name: logo_url
    value: "{base_url}/logo.png"
parameters:
  - name: base_url
    label: Base URL
    value: https://example.test
    editor:
      type: regex
      pattern: '^https?://[^\s/?#]+$'
      message: Invalid URL
queries:
  - name: service_stream_metadata
    scraper_type: static
    entries:
      - {name: programs, type: "object[]", nullable: false}
      - {name: nullable_programs, type: "object[]"}
      - name: utc_start
        type: number
        value: "2026-03-25T20:15:00+01:00"
        actions:
          - {type: get_date, format: unix_timestamp, timezone: GMT}
      - name: utc_text
        type: string
        value: "2026-03-25T20:15:00+01:00"
        actions:
          - {type: get_date, format: yyyy_mm_dd_hh_mm_ss, timezone: GMT}
      - name: ambiguous_start
        type: number
        value: "2026-10-25 02:30:00"
        actions:
          - {type: get_date, format: unix_timestamp, timezone: Europe/Paris}
      - name: metadata
        type: object
        value: "{service_metadata}"
      - name: logo
        type: string
        value: "{logo_url}"
        actions:
          - type: resolve_url
            proxy: true
"#;
    let mut raw: super::ScraperQueryCollectionRaw = serde_yaml::from_str(yaml)?;
    assert!(raw.service_types.is_none());
    let defaults = crate::scrapyfy::service_parameters::resolve_values(
        &raw.constants
            .iter()
            .chain(&raw.parameters)
            .cloned()
            .collect::<Vec<_>>(),
    )?;
    assert_eq!(defaults["logo_url"], "https://example.test/logo.png");
    assert!(crate::scrapyfy::service_parameters::validate_parameter(
        &raw.parameters[0],
        "not-an-url"
    )
    .is_err());
    let store = crate::scrapyfy::service_parameters_store::memory_parameters_store();
    let key = crate::SourceServiceKey::new("stream", &raw.id);
    use crate::scrapyfy::service_parameters_store::{
        load_parameter_values, replace_parameter_values,
    };
    replace_parameter_values(
        store.as_ref(),
        &key,
        std::collections::HashMap::from([
            ("base_url".into(), "https://changed.test".into()),
            ("obsolete".into(), "removed on next save".into()),
        ]),
    )
    .await?;
    assert!(load_parameter_values(
        store.as_ref(),
        &crate::SourceServiceKey::new("other", &raw.id)
    )
    .await?
    .is_empty());
    replace_parameter_values(
        store.as_ref(),
        &key,
        std::collections::HashMap::from([("base_url".into(), "https://changed.test".into())]),
    )
    .await?;
    let saved = load_parameter_values(store.as_ref(), &key).await?;
    assert_eq!(saved.len(), 1);
    crate::scrapyfy::service_parameters::apply_overrides(&mut raw.parameters, &saved)?;
    replace_parameter_values(store.as_ref(), &key, std::collections::HashMap::new()).await?;
    assert!(load_parameter_values(store.as_ref(), &key)
        .await?
        .is_empty());
    #[cfg(feature = "sqlite-persistence")]
    {
        use crate::scrapyfy::service_parameters_store::sqlite_parameters_store;
        use arachnea_core::persistence::{SqliteDatabase, SqliteStoreConfig};
        let dir = std::env::temp_dir().join(format!(
            "arachnea-parameter-store-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos(),
        ));
        let database = SqliteDatabase::open(SqliteStoreConfig::new("parameter-store")?, &dir)?;
        let sqlite = sqlite_parameters_store(&database)?;
        let other_key = crate::SourceServiceKey::new("other", &raw.id);
        let sibling_key = crate::SourceServiceKey::new("stream", format!("{}-sibling", raw.id));
        replace_parameter_values(
            sqlite.as_ref(),
            &key,
            std::collections::HashMap::from([
                ("base_url".into(), "https://stored.test".into()),
                ("country".into(), "ch".into()),
            ]),
        )
        .await?;
        replace_parameter_values(
            sqlite.as_ref(),
            &other_key,
            std::collections::HashMap::from([("base_url".into(), "https://other.test".into())]),
        )
        .await?;
        replace_parameter_values(
            sqlite.as_ref(),
            &sibling_key,
            std::collections::HashMap::from([("country".into(), "fr".into())]),
        )
        .await?;
        assert_eq!(load_parameter_values(sqlite.as_ref(), &key).await?.len(), 2);
        let reopened = sqlite_parameters_store(&database)?;
        assert_eq!(
            load_parameter_values(reopened.as_ref(), &key).await?["base_url"],
            "https://stored.test"
        );
        replace_parameter_values(
            sqlite.as_ref(),
            &key,
            std::collections::HashMap::from([("country".into(), "be".into())]),
        )
        .await?;
        assert_eq!(
            load_parameter_values(reopened.as_ref(), &key).await?.len(),
            1
        );
        assert_eq!(
            load_parameter_values(reopened.as_ref(), &key).await?["country"],
            "be"
        );
        replace_parameter_values(sqlite.as_ref(), &key, std::collections::HashMap::new()).await?;
        assert!(load_parameter_values(reopened.as_ref(), &key)
            .await?
            .is_empty());
        assert_eq!(
            load_parameter_values(reopened.as_ref(), &sibling_key).await?["country"],
            "fr"
        );
        drop((sqlite, reopened, database));
        let database = SqliteDatabase::open(SqliteStoreConfig::new("parameter-store")?, &dir)?;
        let restarted = sqlite_parameters_store(&database)?;
        assert!(load_parameter_values(restarted.as_ref(), &key)
            .await?
            .is_empty());
        assert_eq!(
            load_parameter_values(restarted.as_ref(), &other_key).await?["base_url"],
            "https://other.test"
        );
        drop((restarted, database));
        std::fs::remove_dir_all(dir)?;
    }
    let collection: super::ScraperQueryCollection = raw.try_into()?;
    let params = std::collections::HashMap::from([(
        crate::scrapyfy::HTTP_PROXY_PUBLIC_PATH_PARAM.to_string(),
        "/api/proxy".to_string(),
    )]);

    let rows = collection
        .execute_query("service_stream_metadata", &params, None, None)
        .await?;
    assert_eq!(
        rows[0]["metadata"]
            .to_json_value()
            .map_err(anyhow::Error::msg)?,
        serde_json::json!({"languages": ["fr"]})
    );
    let logo = rows
        .first()
        .and_then(|row| row.get("logo"))
        .and_then(|node| node.values.first())
        .cloned();

    assert_eq!(
        logo.as_deref(),
        Some("/api/proxy/https://changed.test/logo.png")
    );

    assert_eq!(
        serde_json::to_value(&rows[0]["programs"])?,
        serde_json::json!([])
    );
    assert!(serde_json::to_value(&rows[0]["nullable_programs"])?.is_null());
    let expected = chrono::DateTime::parse_from_rfc3339("2026-03-25T19:15:00Z")?.timestamp();
    assert_eq!(
        serde_json::to_value(&rows[0]["utc_start"])?,
        serde_json::json!(expected)
    );
    assert_eq!(
        serde_json::to_value(&rows[0]["utc_text"])?,
        serde_json::json!("2026-03-25 19:15:00")
    );
    assert!(serde_json::to_value(&rows[0]["ambiguous_start"])?.is_null());

    let extracted = crate::scrapyfy::apply_pre_processes(
        r#"<script>window.__data = {"escaped":"a}b","items":[{"id":"a"}]}; ignored()</script>"#
            .into(),
        &[serde_yaml::from_str(
            "type: extract_json\nstart: 'window.__data ='\npointer: /items",
        )?],
        "discovery",
        "",
        &std::collections::HashMap::new(),
    )?;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&extracted)?,
        serde_json::json!([{"id":"a"}])
    );
    let nested = crate::scrapyfy::apply_pre_processes(
        r#"state={"json":"{\"items\":[]}"};"#.into(),
        &[serde_yaml::from_str(
            "type: extract_json\nstart: 'state='\npointer: /json\ndecode_string: true",
        )?],
        "nested",
        "",
        &std::collections::HashMap::new(),
    )?;
    assert_eq!(nested, r#"{"items":[]}"#);

    let scalar = |value: &str| {
        crate::ScraperDataNode::from_values_typed(
            vec![value.into()],
            crate::ScraperOutputType::String,
        )
    };
    let mut root = crate::ScraperDataNode::default();
    let mut left = crate::ScraperDataNode::default();
    left.output_type = Some(crate::ScraperOutputType::ObjectArray);
    for id in ["a", "b"] {
        left.items.push(crate::ScraperDataNode {
            children: std::collections::HashMap::from([
                ("id".into(), scalar(id)),
                ("programs".into(), rows[0]["programs"].clone()),
            ]),
            ..Default::default()
        });
    }
    let mut right = crate::ScraperDataNode::default();
    right.output_type = Some(crate::ScraperOutputType::ObjectArray);
    right.items.push(crate::ScraperDataNode {
        children: std::collections::HashMap::from([
            ("channel".into(), scalar("a")),
            ("title".into(), scalar("Matched")),
        ]),
        ..Default::default()
    });
    root.children.insert("channels".into(), left);
    root.children.insert("guide".into(), right);
    let join: crate::ScraperPostProcess = serde_yaml::from_str("type: join_items\nsource: channels\nkey: id\nenrichment: guide\nforeign_key: channel\ntarget: programs")?;
    let variables =
        std::sync::Mutex::new(crate::scrapyfy::query_helpers::DynamicTemplateVariables::new());
    let client = crate::HttpClient::new("");
    join.apply(
        &mut root,
        &crate::ScraperPostProcessContext {
            params: &params,
            request_url: "",
            response_body: None,
            dynamic_variables: &variables,
            http_client: &client,
        },
    )
    .await?;
    let joined = serde_json::to_value(root)?;
    assert_eq!(joined["channels"][0]["programs"][0]["title"], "Matched");
    assert_eq!(joined["channels"][1]["programs"], serde_json::json!([]));

    Ok(())
}
