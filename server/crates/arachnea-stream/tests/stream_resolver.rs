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

    let _ = std::fs::remove_dir_all(temp_dir);
}
