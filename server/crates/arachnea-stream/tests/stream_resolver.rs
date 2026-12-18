use super::test_support::*;
use super::{ResolvedStream, StreamResolver};
use crate::test_support::configure_test_application_data_dir;
use std::sync::atomic::Ordering;

#[test]
fn resolve_stream_ignores_missing_query_and_uses_first_valid_service() {
    let missing_resolve_stream = r#"
id: missing-resolve-stream
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{service_id}"
  - name: service_stream_metadata
    scraper_type: static
    entries:
      - name: title
        type: string
        value: "ignored"
"#;

    let first_valid = r#"
id: first-valid
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{service_id}"
  - name: resolve_stream
    scraper_type: static
    entries:
      - name: streams
        type: object[]
        value:
          - url: "https://cdn.test/first.m3u8"
            type: hls
            quality: HD
      - name: storyboard_video
        type: object
        value:
          url: "https://cdn.test/preview.mp4"
          width: 640
          height: 360
      - name: timeline_heatmap
        type: object
        value:
          metric: engagement
          segments:
            - {start: 10.5, end: 12, value: 0.7}
            - {start: 0, end: 2.5, value: 0}
            - {start: 10.5, end: 12, value: 0.7}
            - {start: -1, end: 0, value: 0.5}
            - {start: 3, end: 4, value: 1.1}
            - {start: 3, end: 4, value: "0.9"}
            - {start: 5, end: 5, value: 0.5}
            - {start: 8, end: 9}
"#;

    let second_valid = r#"
id: second-valid
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{service_id}"
  - name: resolve_stream
    scraper_type: static
    entries:
      - name: streams
        type: object[]
        value:
          - url: "https://cdn.test/second.m3u8"
            type: hls
            quality: SD
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[
        ("missing", missing_resolve_stream),
        ("first", first_valid),
        ("second", second_valid),
    ]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream("https://embed.test/video"))
        .expect("resolver should return a stream");

    match result {
        ResolvedStream::Stream(mut stream) => {
            assert_eq!(
                stream
                    .stream
                    .streams
                    .iter()
                    .map(|source| source.url.as_str())
                    .collect::<Vec<_>>(),
                vec!["https://cdn.test/first.m3u8"]
            );
            assert_eq!(stream.stream.streams[0].quality.as_deref(), Some("HD"));
            let public_value = serde_json::to_value(&stream).expect("stream should serialize");
            assert_eq!(public_value["streams"][0]["quality"], "HD");
            assert!(public_value["streams"][0].get("label").is_none());
            assert_eq!(
                public_value["storyboard_video"]["url"],
                "https://cdn.test/preview.mp4"
            );
            assert_eq!(public_value["storyboard_video"]["width"], 640);
            assert_eq!(public_value["storyboard_video"]["height"], 360);
            assert_eq!(
                public_value["timeline_heatmap"],
                serde_json::json!({
                    "metric": "engagement",
                    "segments": [
                        {"start": 0.0, "end": 2.5, "value": 0.0},
                        {"start": 10.5, "end": 12.0, "value": 0.7},
                    ],
                })
            );
            let round_trip: crate::services::player_resolver::PlayerStream =
                serde_json::from_value(public_value.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(round_trip).unwrap()["timeline_heatmap"],
                public_value["timeline_heatmap"]
            );
            for metric in ["replay", "highlight", "engagement"] {
                let mut payload = public_value.clone();
                payload["timeline_heatmap"]["metric"] = metric.into();
                let normalized: crate::services::player_resolver::PlayerStream =
                    serde_json::from_value(payload).unwrap();
                assert_eq!(
                    serde_json::to_value(normalized).unwrap()["timeline_heatmap"]["metric"],
                    metric
                );
            }
            for curve in [
                serde_json::Value::Null,
                serde_json::json!([]),
                serde_json::json!({}),
                serde_json::json!({"metric": "unknown", "segments": [{"start": 0, "end": 1, "value": 1}]}),
                serde_json::json!({"metric": "replay", "segments": []}),
                serde_json::json!({"metric": "replay", "segments": [{"start": 0, "end": 2, "value": 1}, {"start": 1, "end": 3, "value": 0}]}),
                serde_json::json!({"metric": "replay", "segments": [{"start": 0, "end": 1, "value": 0}, {"start": 0, "end": 1, "value": 1}]}),
            ] {
                let mut payload = public_value.clone();
                payload["timeline_heatmap"] = curve;
                let normalized: crate::services::player_resolver::PlayerStream =
                    serde_json::from_value(payload).unwrap();
                let serialized = serde_json::to_value(normalized).unwrap();
                assert!(serialized.get("timeline_heatmap").is_none());
                assert_eq!(serialized["streams"], public_value["streams"]);
            }

            let mut absent = public_value.clone();
            absent.as_object_mut().unwrap().remove("timeline_heatmap");
            let normalized: crate::services::player_resolver::PlayerStream =
                serde_json::from_value(absent).unwrap();
            assert!(serde_json::to_value(normalized)
                .unwrap()
                .get("timeline_heatmap")
                .is_none());

            let mut raw_curve = arachnea_scrapyfy::ScraperDataNode::default();
            raw_curve.set_value_typed(
                &["metric"],
                "highlight".into(),
                arachnea_scrapyfy::ScraperOutputType::String,
            );
            for (start, end, value) in [
                ("0", "1", "0"),
                ("NaN", "2", "0.5"),
                ("1", "inf", "0.5"),
                ("1", "2", "-inf"),
                ("1", "2", "invalid"),
            ] {
                let mut segment = arachnea_scrapyfy::ScraperDataNode::default();
                for (field, value) in [("start", start), ("end", end), ("value", value)] {
                    segment.set_value_typed(
                        &[field],
                        value.into(),
                        arachnea_scrapyfy::ScraperOutputType::Number,
                    );
                }
                raw_curve.push_node(&["segments"], segment);
            }
            let fields = std::collections::HashMap::from([("timeline_heatmap".into(), raw_curve)]);
            let curve = super::conversion::extract_timeline_heatmap(&fields).unwrap();
            assert_eq!(
                serde_json::to_value(curve).unwrap(),
                serde_json::json!({"metric": "highlight", "segments": [{"start": 0.0, "end": 1.0, "value": 0.0}]})
            );

            let proxy_endpoints = crate::services::player_resolver::PlayerResolverEndpoints {
                http_proxy_public_path: Some("/api/http-proxy".into()),
                ..Default::default()
            };
            super::proxy_resolved_stream(
                &mut stream,
                &agregator,
                super::STREAM_RESOLVER_GROUP_NAME,
                "first-valid",
                &proxy_endpoints,
                &[],
                true,
            );
            assert_eq!(
                serde_json::to_value(&stream).unwrap()["timeline_heatmap"],
                public_value["timeline_heatmap"]
            );
            let opts = decode_proxy_opts(&stream.stream.streams[0].url);
            let rule = opts["headers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|header| header[0] == arachnea_proxy::REPLACE_ALL_ACTION_HEADER)
                .expect("HLS rewriting should be attached to the proxy URL");
            let rule: serde_json::Value = serde_json::from_str(rule[1].as_str().unwrap()).unwrap();
            let pattern = regex::Regex::new(rule["pattern"].as_str().unwrap()).unwrap();
            let replacement = rule["replacement"]
                .as_str()
                .unwrap()
                .replace("{proxy_inherited}", "/api/http-proxy/opts_inherited");
            let manifest = concat!(
                "#EXTM3U\n",
                "#EXT-X-MEDIA:TYPE=AUDIO,URI=\"https://cdn.test/audio.m3u8\",DEFAULT=YES\n",
                "#EXT-X-KEY:METHOD=AES-128,URI=\"https://cdn.test/key\"\n",
                "#EXT-X-MAP:URI=\"https://cdn.test/init.mp4\"\n",
                "https://cdn.test/video.m3u8\n",
                "relative.ts\n",
            );
            assert_eq!(pattern.replace_all(manifest, replacement.as_str()), concat!(
                "#EXTM3U\n",
                "#EXT-X-MEDIA:TYPE=AUDIO,URI=\"/api/http-proxy/opts_inherited/https://cdn.test/audio.m3u8\",DEFAULT=YES\n",
                "#EXT-X-KEY:METHOD=AES-128,URI=\"/api/http-proxy/opts_inherited/https://cdn.test/key\"\n",
                "#EXT-X-MAP:URI=\"/api/http-proxy/opts_inherited/https://cdn.test/init.mp4\"\n",
                "/api/http-proxy/opts_inherited/https://cdn.test/video.m3u8\n",
                "relative.ts\n",
            ));
        }
        ResolvedStream::EmbedLink { .. } => panic!("expected first valid stream"),
    }

    let terminal = first_valid.replace("id: first-valid", "id: terminal").replace("      - name: streams", "      - {name: error_message, type: string, value: '  Video unavailable  '}\n      - name: streams");
    let (terminal_aggregator, terminal_dir) =
        setup_resolver_sources(&[("terminal", &terminal), ("fallback", second_valid)]);
    let terminal_resolver = StreamResolver::new(&terminal_aggregator, &endpoints);
    let error = block_on(terminal_resolver.get_stream("https://embed.test/video"))
        .err()
        .expect("business errors must stop candidate selection");
    assert!(error.to_string().contains("Video unavailable"));
    let invalid = first_valid.replace("https://cdn.test/first.m3u8", "javascript:invalid");
    let (invalid_aggregator, invalid_dir) =
        setup_resolver_sources(&[("invalid", &invalid), ("fallback", second_valid)]);
    let resolved = block_on(
        StreamResolver::new(&invalid_aggregator, &endpoints).get_stream("https://embed.test/video"),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(resolved).unwrap()["streams"][0]["url"],
        "https://cdn.test/second.m3u8"
    );
    let wrapped = first_valid.replace(
        "https://cdn.test/first.m3u8",
        "/api/http-proxy/https://cdn.test/first.m3u8",
    );
    let (wrapped_aggregator, wrapped_dir) = setup_resolver_sources(&[("wrapped", &wrapped)]);
    let proxy_endpoints = crate::services::player_resolver::PlayerResolverEndpoints {
        http_proxy_public_path: Some("/api/http-proxy".into()),
        ..Default::default()
    };
    let result = block_on(
        StreamResolver::new(&wrapped_aggregator, &proxy_endpoints)
            .get_stream("https://embed.test/video"),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(result).unwrap()["streams"][0]["url"],
        "/api/http-proxy/https://cdn.test/first.m3u8"
    );
    let _ = std::fs::remove_dir_all(wrapped_dir);
    let _ = std::fs::remove_dir_all(terminal_dir);
    let _ = std::fs::remove_dir_all(invalid_dir);
    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn html_fallback_fetches_once_detects_service_and_reuses_input_html() {
    let html_body = r#"<html><body>DETECTME stream=https://cdn.test/fallback.m3u8 stream=https://cdn.test/fallback.mp4</body></html>"#;
    let (url, request_count) = serve_html_once(html_body);

    let html_resolver = r#"
id: html-resolver
constants:
  - name: url
    value: ""
  - name: html
    value: ""
queries:
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'DETECTME'
            format: "{service_id}"
  - name: resolve_stream
    scraper_type: html
    base_url: ""
    query_url: ""
    input_html: "{html}"
    row_selector: "html"
    entries:
      - name: streams > url
        type: string
        actions:
          - type: get_response_body
          - type: regex_find_all
            pattern: 'stream=(https://cdn\.test/fallback\.(?:m3u8|mp4))'
            format: "{1}"
      - name: streams > stream_headers
        type: object
        select: first
        entries:
          - name: Referer
            type: string
            actions:
              - type: format_text
                argument: "https://embed.test/source"
      - name: streams > type
        type: string[]
        actions:
          - type: get_response_body
          - type: regex_find_all
            pattern: 'stream=https://cdn\.test/fallback\.(m3u8|mp4)'
            format: "{1}"
          - type: map
            argument:
              m3u8: hls
              mp4: mp4
      - name: storyboard_video
        type: object
        select: first
        entries:
          - name: url
            type: string
            actions:
              - type: format_text
                argument: "https://cdn.test/preview.mp4"
          - name: width
            type: number
            actions:
              - type: format_text
                argument: "0"
    post_process:
      - type: zip_fields
        source: "** > streams"
        values_field: url
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[("html", html_resolver)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints {
        http_proxy_public_path: Some("/api/proxy".to_string()),
        ..Default::default()
    };
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let can_resolve = block_on(resolver.can_resolve_html("html-resolver", &url, html_body))
        .expect("HTML resolver detection should execute");
    assert!(can_resolve, "HTML resolver should recognize fixture body");

    let result = block_on(resolver.get_stream(&url)).expect("HTML fallback should resolve");

    match result {
        ResolvedStream::Stream(stream) => {
            assert_eq!(stream.stream.streams[0].source_type.as_str(), "hls");
            assert_eq!(stream.stream.streams.len(), 2);
            assert_eq!(stream.stream.streams[1].source_type, "mp4");
            assert!(stream.stream.streams[1].url.contains("fallback.mp4"));
            assert!(stream.stream.streams[0].url.starts_with("/api/proxy/opts_"));
            assert!(stream.stream.streams[0]
                .url
                .contains("/https://cdn.test/fallback.m3u8"));
            let preview = stream
                .stream
                .storyboard_video
                .as_ref()
                .expect("video storyboard");
            assert!(preview.url.starts_with("/api/proxy/opts_"));
            assert!(preview.url.ends_with("/https://cdn.test/preview.mp4"));
            assert!(preview.width.is_none());
            assert!(preview.height.is_none());
            let preview_opts = decode_proxy_opts(&preview.url);
            assert_eq!(
                preview_opts["headers"],
                serde_json::json!([["Referer", "https://embed.test/source"]])
            );
            let opts = decode_proxy_opts(&stream.stream.streams[0].url);
            assert_eq!(
                opts["headers"],
                serde_json::json!([["Referer", "https://embed.test/source"]])
            );
            let public_json = serde_json::to_string(&stream).expect("stream should serialize");
            assert!(!public_json.contains(html_body));
            assert!(!public_json.contains("DETECTME"));
            assert!(!public_json.contains("stream_headers"));
            let public_value: serde_json::Value = serde_json::from_str(&public_json).unwrap();
            assert!(public_value.get("stream_url").is_none());
            assert!(public_value.get("stream").is_none());
            assert!(public_value.get("sources").is_none());
            assert_eq!(public_value["streams"].as_array().unwrap().len(), 2);
            assert!(public_value["streams"][0].get("id").is_none());
            assert!(!public_json.contains("Referer"));
        }
        ResolvedStream::EmbedLink { .. } => panic!("expected HTML fallback stream"),
    }
    assert_eq!(request_count.load(Ordering::SeqCst), 1);

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn resolve_stream_keeps_proxied_subtitle_items_and_filters_storyboards() {
    configure_test_application_data_dir();

    let html_body = concat!(
        "<html><body>",
        "stream=https://cdn.test/fallback.m3u8\n",
        "track kind=subtitles lang=eng label=English url=https://cdn.test/subtitles/en.vtt\n",
        "track kind=storyboard lang= label=sprite url=https://cdn.test/storyboards/sprite.vtt\n",
        "track kind=subtitles lang=fre label=French url=https://cdn.test/subtitles/fr.vtt\n",
        "track kind=subtitles lang=eng label=English url=https://cdn.test/subtitles/en.vtt",
        "</body></html>"
    );
    let (url, request_count) = serve_html_once(html_body);

    let resolver_yaml = r#"
id: subtitle-resolver
queries:
  - name: can_resolve_url
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{service_id}"
  - name: resolve_stream
    scraper_type: html
    base_url: "{url}"
    query_url: "{url}"
    row_selector: "html"
    entries:
      - name: streams > type
        type: string
        actions:
          - type: format_text
            argument: hls
      - name: streams > url
        type: string
        actions:
          - type: get_response_body
          - type: regex_find_all
            pattern: 'stream=(https://cdn\.test/fallback\.m3u8)'
            format: "{1}"
      - name: _subtitle_tracks_source
        type: string
        actions:
          - type: get_response_body
    post_process:
      - type: extract_regex_items
        source: _subtitle_tracks_source
        target: subtitles
        pattern: 'track kind=([^ ]+) lang=([^ ]*) label=([^ ]+) url=([^ ]+)'
        entries:
          - name: kind
            type: string
            capture_group: 1
          - name: lang
            type: string
            capture_group: 2
          - name: label
            type: string
            capture_group: 3
          - name: link
            type: string
            capture_group: 4
            actions:
              - type: resolve_url
                proxy: true
                proxy_headers:
                  Referer: "{url}"
      - type: filter_items
        source: subtitles
        field: kind
        pattern: '^subtitles$'
      - type: remove_fields
        fields:
          - _subtitle_tracks_source
      - type: zip_fields
        source: "** > streams"
        values_field: url
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[("subtitles", resolver_yaml)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints {
        http_proxy_public_path: Some("/api/http-proxy".to_string()),
        ..Default::default()
    };
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream(&url)).expect("resolver should return a stream");

    match result {
        ResolvedStream::Stream(stream) => {
            assert_eq!(stream.stream.subtitles.len(), 2);
            assert_eq!(stream.stream.subtitles[0].lang.as_deref(), Some("eng"));
            assert_eq!(stream.stream.subtitles[0].label.as_deref(), Some("English"));
            assert_eq!(stream.stream.subtitles[1].lang.as_deref(), Some("fre"));
            assert_eq!(stream.stream.subtitles[1].label.as_deref(), Some("French"));

            for (subtitle, upstream_url) in stream.stream.subtitles.iter().zip([
                "https://cdn.test/subtitles/en.vtt",
                "https://cdn.test/subtitles/fr.vtt",
            ]) {
                assert!(subtitle.link.starts_with("/api/http-proxy/opts_"));
                assert!(
                    subtitle.link.contains(upstream_url),
                    "proxied subtitle URL should contain its upstream URL: {}",
                    subtitle.link
                );
                let opts = decode_proxy_opts(&subtitle.link);
                assert_eq!(opts["headers"], serde_json::json!([["Referer", url]]));
            }

            let public_json = serde_json::to_string(&stream).expect("stream should serialize");
            let public_value: serde_json::Value = serde_json::from_str(&public_json).unwrap();
            assert_eq!(public_value["subtitles"].as_array().unwrap().len(), 2);
            assert_eq!(public_value["streams"].as_array().unwrap().len(), 1);
            assert!(public_value.get("stream").is_none());
            assert!(!public_json.contains("storyboards/sprite.vtt"));
            assert!(!public_json.contains("_subtitle_tracks_source"));
        }
        ResolvedStream::EmbedLink { .. } => panic!("expected stream with subtitles"),
    }
    assert_eq!(request_count.load(Ordering::SeqCst), 1);

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn html_fallback_returns_embed_link_when_no_yaml_recognizes_document() {
    let (url, request_count) = serve_html_once("<html><body>unknown hoster</body></html>");

    let non_matching_resolver = r#"
id: non-matching
constants:
  - name: html
    value: ""
queries:
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'NEVER_MATCH_THIS_DOCUMENT'
            format: "{service_id}"
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[("non_matching", non_matching_resolver)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream(&url)).expect("unknown HTML should fallback");

    match result {
        ResolvedStream::EmbedLink { embed_link, .. } => assert_eq!(embed_link, url),
        ResolvedStream::Stream(_) => panic!("expected embed-link fallback"),
    }
    assert_eq!(request_count.load(Ordering::SeqCst), 1);

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn html_fallback_follows_simple_js_redirect_before_detection() {
    let shim = r#"<html><head><title>Redirecting...</title></head><body><script>window.location.href = '/player';</script></body></html>"#;
    let final_body = r#"<html><body>DETECTME stream=https://cdn.test/fallback.m3u8</body></html>"#;
    let (url, request_count) = serve_js_redirect_chain(shim, final_body);

    let html_resolver = r#"
id: html-resolver
constants:
  - name: url
    value: ""
  - name: html
    value: ""
queries:
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'DETECTME'
            format: "{service_id}"
  - name: resolve_stream
    scraper_type: html
    base_url: ""
    query_url: ""
    input_html: "{html}"
    row_selector: "html"
    entries:
      - name: streams > url
        type: string
        actions:
          - type: get_response_body
          - type: regex_find_all
            pattern: 'stream=(https://cdn\.test/fallback\.m3u8)'
            format: "{1}"
      - name: streams > stream_headers
        type: object
        select: first
        entries:
          - name: Referer
            type: string
            actions:
              - type: format_text
                argument: "https://embed.test/source"
      - name: streams > type
        type: string
        actions:
          - type: format_text
            argument: "hls"
    post_process:
      - type: zip_fields
        source: "** > streams"
        values_field: url
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[("html", html_resolver)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream(&url)).expect("HTML fallback should resolve");

    match result {
        ResolvedStream::Stream(stream) => {
            assert_eq!(stream.stream.streams[0].source_type.as_str(), "hls");
            assert_eq!(
                stream
                    .stream
                    .streams
                    .iter()
                    .map(|source| source.url.as_str())
                    .collect::<Vec<_>>(),
                vec!["https://cdn.test/fallback.m3u8"]
            );
        }
        ResolvedStream::EmbedLink { .. } => panic!("expected stream after JS redirect"),
    }
    assert_eq!(
        request_count.load(Ordering::SeqCst),
        2,
        "expected the shim and the final player page to be fetched"
    );

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn html_fallback_does_not_follow_branchless_non_literal_js_assignment() {
    let body =
        r#"<html><script>window.location.href = getUrl();</script>UNKNOWN content here</html>"#;
    let (url, request_count) = serve_html_once(body);

    let non_matching_resolver = r#"
id: non-matching
constants:
  - name: html
    value: ""
queries:
  - name: can_resolve_html
    scraper_type: static
    entries:
      - name: resolver
        type: string
        value: "{html}"
        actions:
          - type: regex_find_all
            pattern: 'NEVER_MATCH_THIS_DOCUMENT'
            format: "{service_id}"
"#;

    let (agregator, temp_dir) = setup_resolver_sources(&[("non_matching", non_matching_resolver)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream(&url)).expect("unknown HTML should fallback");

    match result {
        ResolvedStream::EmbedLink { embed_link, .. } => assert_eq!(embed_link, url),
        ResolvedStream::Stream(_) => panic!("expected embed-link fallback"),
    }
    assert_eq!(
        request_count.load(Ordering::SeqCst),
        1,
        "non-literal JS assignment should not be followed"
    );

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn voe_can_resolve_html_detects_proposed_domains_in_memory() {
    let voe_yaml = include_str!("../../../services/arachnea-stream-hoster/voe.yaml");
    let (agregator, temp_dir) = setup_resolver_sources(&[("voe", voe_yaml)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    for domain in [
        "voe.sx",
        "voe.com",
        "voe.ru",
        "voesx.sx",
        "voesx.com",
        "voesx.ru",
        "jessicayeahcatch.com",
        "jeanprofessorcentral.com",
        "juliewomanwish.com",
        "garylargeavailable.com",
        "jennifereconomicgive.com",
        "pamelachangemission.com",
        "ellenpoliticalfollow.com",
        "ralphysuccessfull.org",
    ] {
        let html = format!(
            r#"<html><head><meta name="keywords" content="VOE"></head><body>https://{domain}/e/example</body></html>"#
        );
        let can_resolve =
            block_on(resolver.can_resolve_html("voe", "https://embed.test/player", &html))
                .expect("VOE can_resolve_html should execute");
        assert!(can_resolve, "VOE should detect {domain} in provided HTML");
    }

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn voe_can_resolve_html_rejects_generic_encoded_config_marker() {
    let voe_yaml = include_str!("../../../services/arachnea-stream-hoster/voe.yaml");
    let (agregator, temp_dir) = setup_resolver_sources(&[("voe", voe_yaml)]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let html = r#"<html><script type="application/json">["encodedVoePayload"]</script></html>"#;
    let can_resolve =
        block_on(resolver.can_resolve_html("voe", "https://unrelated.example/e/example", html))
            .expect("VOE can_resolve_html should execute");

    assert!(
        !can_resolve,
        "VOE should not detect a page without the VOE keywords meta tag"
    );

    let _ = std::fs::remove_dir_all(temp_dir);
}

#[test]
fn get_stream_rejects_non_http_url() {
    let (agregator, temp_dir) = setup_resolver_sources(&[]);
    let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
    let resolver = StreamResolver::new(&agregator, &endpoints);

    let result = block_on(resolver.get_stream("ftp://invalid.protocol"));
    assert!(result.is_err(), "get_stream should reject non-HTTP(S) URLs");

    let yaml = include_str!("../../../services/arachnea-stream/social-stream/youtube.yaml");
    let (youtube, youtube_dir) = setup_resolver_sources(&[("youtube", yaml)]);
    let recognizer = StreamResolver::new(&youtube, &endpoints);
    for (url, expected) in [
        ("https://www.youtube.com/watch?v=dQw4w9WgXcQ", true),
        (
            "https://m.youtube.com/watch?list=PLdemo&v=dQw4w9WgXcQ&t=5#details",
            true,
        ),
        ("https://youtu.be/dQw4w9WgXcQ?si=example", true),
        ("https://www.youtube.com/embed/dQw4w9WgXcQ", true),
        (
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?autoplay=1",
            true,
        ),
        ("https://youtube.com/shorts/dQw4w9WgXcQ", true),
        ("https://youtube.com/live/dQw4w9WgXcQ", true),
        ("https://www.youtube.com/@channel", false),
        ("https://www.youtube.com/playlist?list=PLdemo", false),
        ("https://youtube.com/watch?list=PLdemo", false),
        (
            "https://youtube.com/watch?v=dQw4w9WgXcQ&v=dQw4w9WgXcQ",
            false,
        ),
        ("https://youtube.com/watch?v=short", false),
        ("https://youtube.com/watch?v=dQw4w9WgXcQx", false),
        ("https://youtube.com/watch?v=dQw4w9WgXc%51", false),
        ("https://youtube.com.example.org/watch?v=dQw4w9WgXcQ", false),
        (
            "https://www.youtube.com@evil.example/watch?v=dQw4w9WgXcQ",
            false,
        ),
        ("https://youtu.be/dQw4w9WgXcQ/extra", false),
        ("https://youtube-nocookie.com/watch?v=dQw4w9WgXcQ", false),
        ("ftp://youtube.com/watch?v=dQw4w9WgXcQ", false),
    ] {
        assert_eq!(
            block_on(recognizer.can_resolve_url("youtube", url)).unwrap(),
            expected,
            "{url}"
        );
    }
    qualify_youtube_watch_metadata(yaml);
    if let Ok(target) = std::env::var("ARACHNEA_TEST_YOUTUBE_LIVE_URL") {
        block_on(async {
            use arachnea_core::controler::{ControlerStreamInput, ResponseBody};
            use futures::StreamExt;
            let credentials = arachnea_core::persistence::FileCredentialsStore::new(youtube_dir.join("credentials.json")).as_arc();
            let options = crate::stream_scraper::StreamScraperBuildOptions::new(credentials, crate::stream_scraper::memory_application_stores()?);
            let mut facade = crate::stream_scraper::StreamScraper::from_options(&options)?;
            facade.player_resolver_endpoints.http_proxy_public_path = Some("/api/proxy".into());
            for resolver in [crate::SCRAPER_QUERY_STREAM_RESOLVER_ID, crate::GENERIC_STREAM_RESOLVER_ID] {
                let result = tokio::time::timeout(std::time::Duration::from_secs(90), facade.get_stream(resolver.into(),target.clone(),Some("youtube".into()),vec![],None)).await??;
                let ResolvedStream::Stream(stream) = result.data else {anyhow::bail!("{resolver}: native resolution fell back to an embed");};
                let hls = stream.stream.streams.iter().find(|source|source.source_type=="hls").ok_or_else(||anyhow::anyhow!("{resolver}: missing HLS stream"))?;
                let core = std::sync::Arc::new(facade.proxy_http_core.as_ref().unwrap().clone());
                let mut next = hls.url.clone();
                let mut manifests = 0;
                let mut media_bytes = 0;
                for _ in 0..4 {
                    let relative = next.strip_prefix("http://127.0.0.1").unwrap_or(&next);
                    let tail = relative.strip_prefix("/api/proxy/").ok_or_else(||anyhow::anyhow!("{resolver}: resource bypassed the application proxy"))?;
                    let (path,query) = tail.split_once('?').unwrap_or((tail,""));
                    let output = tokio::time::timeout(std::time::Duration::from_secs(45), arachnea_proxy::core::http::handle_proxy_http(core.clone(), ControlerStreamInput {
                        path:path.into(),query:query.into(),method:"GET".into(),headers:std::collections::HashMap::new(),remote_addr:None,native_webview:None,body:vec![],entry_point:"http://127.0.0.1/api/proxy".into(),force_buffer_response:false,
                    },true)).await?.map_err(anyhow::Error::msg)?;
                    anyhow::ensure!((200..300).contains(&output.status),"{resolver}: proxy returned HTTP {}",output.status);
                    let body = match output.body {
                        ResponseBody::Buffered(bytes) => bytes,
                        ResponseBody::Streamed(mut chunks) => {
                            let mut bytes=Vec::new();
                            while let Some(chunk)=chunks.next().await {bytes.extend_from_slice(&chunk?);if bytes.len()>=65536 {break;}}
                            bytes
                        }
                    };
                    if body.starts_with(b"#EXTM3U") {
                        manifests+=1;
                        let text=std::str::from_utf8(&body)?;
                        let uri=text.lines().map(str::trim).find(|line|!line.is_empty()&&!line.starts_with('#')).ok_or_else(||anyhow::anyhow!("{resolver}: empty HLS manifest"))?;
                        next=if uri.starts_with("/api/proxy/")||uri.starts_with("http://127.0.0.1/api/proxy/") {uri.into()} else {
                            anyhow::ensure!(!uri.starts_with("http://")&&!uri.starts_with("https://"),"{resolver}: HLS child escaped proxy rewriting");
                            url::Url::parse(&format!("http://127.0.0.1{relative}"))?.join(uri)?.to_string()
                        };
                    } else {
                        let transport_stream = body.first() == Some(&0x47) && body.get(188) == Some(&0x47);
                        let mp4_fragment = body.get(4..8).is_some_and(|kind| matches!(kind, b"ftyp" | b"styp" | b"moof" | b"sidx"));
                        anyhow::ensure!(transport_stream || mp4_fragment, "{resolver}: response is not a TS/MP4 media segment");
                        media_bytes=body.len();break;
                    }
                }
                anyhow::ensure!(manifests>0&&media_bytes>0,"{resolver}: no proxied media bytes");
                let public = serde_json::to_value(&stream)?;
                let heatmap_segments = public["timeline_heatmap"]["segments"].as_array().map_or(0, Vec::len);
                eprintln!("youtube_native_proxy resolver={resolver} manifests={manifests} media_bytes={media_bytes} subtitles={} storyboard={} chapters={} heatmap_segments={heatmap_segments}",stream.stream.subtitles.len(),stream.stream.storyboard.is_some(),stream.stream.chapters.as_ref().map_or(0, Vec::len));
            }
            Ok::<_,anyhow::Error>(())
        }).expect("live YouTube resolution and proxied media transfer should succeed");
    }
    let _ = std::fs::remove_dir_all(youtube_dir);
    let _ = std::fs::remove_dir_all(temp_dir);
}
