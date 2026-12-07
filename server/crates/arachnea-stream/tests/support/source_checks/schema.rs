//! Compatibility checks for extended operations using the existing input format.

use super::SourceCheck;
use arachnea_scrapyfy::scrapyfy::scraper_manager::tests::read_strict_yaml;

fn contract(operation: &str, inputs: &str) -> anyhow::Result<SourceCheck> {
    let yaml = format!(
        r#"schema_version: 1
source: example
source_config: arachnea-stream/example.yaml
capabilities:
  expected: [service_stream_metadata, {operation}]
  not_expected: []
steps:
  - id: metadata
    operation: service_stream_metadata
    expect:
      items_path: []
      min_count: 1
      min_valid_count: 1
      required_non_empty: [[title]]
  - id: content
    operation: {operation}
{inputs}
    expect:
      items_path: []
      min_count: 1
      min_valid_count: 1
      required_non_empty: [[title]]
"#
    );
    read_strict_yaml(yaml.as_bytes())
}

#[test]
fn extended_operations_accept_existing_input_forms() -> anyhow::Result<()> {
    for operation in [
        "get_season",
        "get_live",
        "get_banners",
        "get_recommendations",
        "resolve_stream",
        "get_episode",
    ] {
        contract(operation, "    inputs:\n      query_url: reference")?.validate()?;
    }
    contract("list_lives", "")?.validate()?;
    contract(
        "list_lives",
        "    inputs:\n      start: -3600\n      end: 0",
    )?
    .validate()?;
    for input in [
        "start: 1",
        "start: 2\n      end: 1",
        "start: 0\n      end: 604801",
        "start: '0'\n      end: 1",
        "start: null\n      end: 1",
    ] {
        assert!(
            contract("list_lives", &format!("    inputs:\n      {input}"))
                .and_then(|c| c.validate())
                .is_err()
        );
    }
    for (now, expected) in [
        (86_399, (0, 86_400)),
        (86_400, (86_400, 172_800)),
        (-1, (-86_400, 0)),
    ] {
        assert_eq!(arachnea_scrapyfy::temporal::utc_day_window(now)?, expected);
    }
    assert!(arachnea_scrapyfy::temporal::validate_window(0, 604_800).is_ok());
    for (start, end) in [(0, 0), (1, 0), (0, 604_801), (i64::MIN, i64::MAX)] {
        assert!(arachnea_scrapyfy::temporal::validate_window(start, end).is_err());
    }
    let empty: crate::stream_scraper::ListLivesRequest = serde_json::from_str("{}")?;
    assert!(empty.start.is_none() && empty.end.is_none());
    for payload in [
        r#"{"start":null,"end":1}"#,
        r#"{"start":"0","end":1}"#,
        r#"{"start":false,"end":1}"#,
        r#"{"start":0.5,"end":1}"#,
    ] {
        assert!(serde_json::from_str::<crate::stream_scraper::ListLivesRequest>(payload).is_err());
    }
    contract(
        "get_entry",
        "    inputs:\n      query_url:\n        from_step: metadata\n        items_path: []\n        select: first_valid\n        value_path: [title]\n        fallbacks:\n          - from_step: metadata\n            items_path: []\n            select: first_valid\n            value_path: [id]",
    )?
    .validate()?;
    Ok(())
}

#[test]
fn extended_operations_reject_extra_parameters() -> anyhow::Result<()> {
    for operation in ["get_category", "get_section", "get_live", "resolve_stream"] {
        for extra in ["channel: example", "home_type: example"] {
            assert!(contract(
                operation,
                &format!("    inputs:\n      query_url: reference\n      {extra}")
            )?
            .validate()
            .is_err());
        }
        assert!(contract(
            operation,
            "    inputs:\n      query_url: reference\n      source_params: {channel: example}"
        )
        .is_err());
    }
    assert!(
        contract("list_lives", "    inputs:\n      query_url: reference")?
            .validate()
            .is_err()
    );
    let fallback_base = "    inputs:\n      query_url:\n        from_step: metadata\n        items_path: []\n        select: first_valid\n        value_path: [title]\n        fallbacks: ";
    for fallbacks in [
        "[{from_step: metadata, items_path: [entries], select: first_valid, value_path: [title]}]",
        "[{from_step: content, items_path: [], select: first_valid, value_path: [title]}]",
        "[{from_step: missing, items_path: [], select: first_valid, value_path: [title]}]",
    ] {
        assert!(
            contract("get_entry", &format!("{fallback_base}{fallbacks}"))?
                .validate()
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn source_params_are_operation_scoped_and_typed() -> anyhow::Result<()> {
    for operation in ["get_category", "get_section", "get_recommendations"] {
        contract(
            operation,
            "    inputs:\n      query_url: reference\n    source_params:\n      channel: example",
        )?
        .validate()?;
        contract(
            operation,
            "    inputs:\n      query_url:\n        from_step: metadata\n        items_path: []\n        select: first_valid\n        value_path: [title]\n    source_params:\n      channel:\n        from_step: metadata\n        items_path: []\n        select: first_valid\n        value_path: [id]",
        )?
        .validate()?;
    }
    for operation in ["get_live", "resolve_stream", "get_entry"] {
        assert!(contract(
            operation,
            "    inputs:\n      query_url: reference\n    source_params:\n      channel: example",
        )?
        .validate()
        .is_err());
    }
    for source_params in [
        "      channel: 0",
        "      channel: \"\"",
        "      query_url: example",
        "      page: 2",
        "      name: example",
        "      source: example",
    ] {
        assert!(contract(
            "get_category",
            &format!(
                "    inputs:\n      query_url: reference\n    source_params:\n{source_params}"
            ),
        )?
        .validate()
        .is_err());
    }
    Ok(())
}

#[test]
fn pagination_remains_literal_and_operation_scoped() -> anyhow::Result<()> {
    for operation in ["get_season", "get_recommendations"] {
        contract(
            operation,
            "    inputs:\n      query_url: reference\n      page: 2",
        )?
        .validate()?;
        for page in [
            "0",
            "\"2\"",
            "{from_step: metadata, items_path: [], select: first_valid, value_path: [title]}",
        ] {
            assert!(contract(
                operation,
                &format!("    inputs:\n      query_url: reference\n      page: {page}")
            )?
            .validate()
            .is_err());
        }
    }
    for operation in ["get_live", "get_banners", "resolve_stream", "get_episode"] {
        assert!(contract(
            operation,
            "    inputs:\n      query_url: reference\n      page: 2"
        )?
        .validate()
        .is_err());
    }
    Ok(())
}
