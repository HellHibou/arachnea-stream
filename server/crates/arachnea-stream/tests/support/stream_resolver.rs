use super::STREAM_RESOLVER_GROUP_NAME;
use arachnea_scrapyfy::{ScraperAgregator, SharedProxyConfigHandle};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::test_support::configure_test_application_data_dir;

pub(super) fn block_on<F: std::future::Future>(future: F) -> F::Output {
    configure_test_application_data_dir();
    tokio::runtime::Runtime::new()
        .expect("Failed to create tokio runtime for tests")
        .block_on(future)
}

pub(super) fn unique_temp_dir() -> PathBuf {
    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after UNIX_EPOCH")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "arachnea-stream-hoster-test-{}-{}-{}",
        std::process::id(),
        nanos,
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ))
}

pub(super) fn setup_resolver_sources(sources: &[(&str, &str)]) -> (ScraperAgregator, PathBuf) {
    configure_test_application_data_dir();
    let dir = unique_temp_dir();
    std::fs::create_dir_all(&dir).expect("test service dir should be created");

    let mut service_entries = Vec::new();
    for (name, yaml) in sources {
        let file_name = format!("{name}.yaml");
        std::fs::write(dir.join(&file_name), yaml).expect("test YAML should be written");
        service_entries.push(format!(r#"{{ "path": "{}", "enabled": true }}"#, file_name));
    }

    let services_json = format!("[{}]", service_entries.join(","));
    let config_path = dir.join("services.json");
    std::fs::write(&config_path, services_json).expect("test services.json should be written");

    let mut agregator = ScraperAgregator::new_with_proxy_handle(SharedProxyConfigHandle::new());
    agregator
        .add_query_collection_from_config_json(STREAM_RESOLVER_GROUP_NAME, &config_path)
        .expect("test resolver sources should load");

    (agregator, dir)
}

/// Serves one owned response body and counts requests to the local fixture endpoint.
///
/// # Arguments
/// * `body` - HTML or JSON payload returned without invoking external providers.
pub(super) fn serve_html_once(body: impl Into<String>) -> (String, Arc<AtomicUsize>) {
    let body = body.into();
    let listener = TcpListener::bind("127.0.0.1:0").expect("test server should bind");
    let url = format!("http://{}", listener.local_addr().unwrap());
    let request_count = Arc::new(AtomicUsize::new(0));
    let request_count_for_thread = Arc::clone(&request_count);

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("test request should arrive");
        request_count_for_thread.fetch_add(1, Ordering::SeqCst);
        let mut buffer = [0_u8; 1024];
        let _ = stream.read(&mut buffer);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(response.as_bytes())
            .expect("test response should be written");
    });

    (url, request_count)
}

/// Exercises the production YouTube YAML with optional watch metadata and local API responses.
///
/// # Arguments
/// * `yaml` - Production configuration whose three network endpoints are replaced locally.
pub(super) fn qualify_youtube_watch_metadata(yaml: &str) {
    use super::ResolvedStream;
    use serde_json::json;

    let id = "XKI469o4TVs";
    let mut markers: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/youtube-heatmap-markers.json")).unwrap();
    markers.as_array_mut().unwrap().extend([
        serde_json::Value::Null,
        json!({"startMillis": null, "durationMillis": "2430", "intensityScoreNormalized": 0.5}),
        json!({"startMillis": "1000", "durationMillis": "2430", "intensityScoreNormalized": "0.5"}),
        json!({"startMillis": "1000", "durationMillis": "-1", "intensityScoreNormalized": 0.5}),
    ]);
    let data = json!({
        "currentVideoEndpoint": {"watchEndpoint": {"videoId": id}},
        "frameworkUpdates": {"entityBatchUpdate": {"mutations": [{"payload": {
            "macroMarkersListEntity": {"markersList": {
                "markerType": "MARKER_TYPE_HEATMAP", "markers": markers
            }}
        }}]}}
    });
    let sprite = |size| json!({"spec": format!("https://i.ytimg.com/sb/{id}/storyboard3_L$L/$N.jpg|{size}#90#10#5#2#1000#M$M#fixture")});
    let native = json!({
        "playabilityStatus": {"status": "OK"},
        "videoDetails": {"videoId": id, "lengthSeconds": "242", "shortDescription": "0:00 Intro\n0:10 Content"},
        "streamingData": {"hlsManifestUrl": "https://cdn.test/master.m3u8"},
        "storyboards": {"playerStoryboardSpecRenderer": sprite(160)},
        "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": [{
            "languageCode": "en", "name": {"simpleText": "English"},
            "baseUrl": format!("https://www.youtube.com/api/timedtext?v={id}&lang=en")
        }]}}
    });
    let watch = json!({"videoDetails": {"videoId": id}, "storyboards": {"playerStoryboardSpecRenderer": sprite(320)}});
    let document = |initial: &str, player: &str| {
        format!(
        "<html><script>var ytInitialData = {initial};</script><script>var ytInitialPlayerResponse = {player};</script><script>throw new Error('Page scripts must not run');</script></html>"
    )
    };
    let wrong = data.to_string().replace(id, "dQw4w9WgXcQ");
    let mut ambiguous = data.clone();
    let mutations = ambiguous["frameworkUpdates"]["entityBatchUpdate"]["mutations"]
        .as_array_mut()
        .unwrap();
    mutations.push(mutations[0].clone());
    for (body, expected_count, expected_width) in [
        (
            Some(document(&data.to_string(), &watch.to_string())),
            5,
            320,
        ),
        (Some(document("{}", &watch.to_string())), 0, 320),
        (Some(document("{broken", &watch.to_string())), 0, 320),
        (Some(document(&wrong, &watch.to_string())), 0, 320),
        (
            Some(document(&ambiguous.to_string(), &watch.to_string())),
            0,
            320,
        ),
        (Some(document(&data.to_string(), "{broken")), 5, 160),
        (
            Some("<html>Unexpected consent document</html>".into()),
            0,
            160,
        ),
        (None, 0, 160),
    ] {
        let (visitor_url, visitor_count) =
            serve_html_once(r#"{"responseContext":{"visitorData":"fixture"}}"#);
        let (player_url, player_count) = serve_html_once(native.to_string());
        let watch_server = body.map(serve_html_once);
        let base_url = watch_server
            .as_ref()
            .map(|(url, _)| url.as_str())
            .unwrap_or("http://127.0.0.1:0");
        let mut config: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        for constant in config["constants"].as_sequence_mut().unwrap() {
            match constant["name"].as_str().unwrap() {
                "base_url" => constant["value"] = base_url.into(),
                "player_api_url" => constant["value"] = player_url.clone().into(),
                _ => {}
            }
        }
        for query in config["queries"].as_sequence_mut().unwrap() {
            if query["name"].as_str() == Some("resolve_stream") {
                query["query_url"] = visitor_url.clone().into();
            }
        }
        let yaml = serde_yaml::to_string(&config).unwrap();
        let (aggregator, directory) = setup_resolver_sources(&[("youtube", &yaml)]);
        let endpoints = crate::services::player_resolver::PlayerResolverEndpoints::default();
        let resolved = block_on(
            super::StreamResolver::new(&aggregator, &endpoints)
                .get_stream(&format!("https://www.youtube.com/watch?v={id}")),
        )
        .unwrap();
        let ResolvedStream::Stream(stream) = resolved else {
            panic!("expected a native stream")
        };
        let value = serde_json::to_value(stream).unwrap();
        assert_eq!(value["streams"][0]["type"], "hls");
        assert_eq!(value["subtitles"].as_array().unwrap().len(), 1);
        assert_eq!(value["chapters"].as_array().unwrap().len(), 2);
        assert_eq!(value["storyboard"]["width"], expected_width);
        if expected_count == 0 {
            assert!(value.get("timeline_heatmap").is_none());
        } else {
            assert_eq!(value["timeline_heatmap"]["metric"], "replay");
            let segments = value["timeline_heatmap"]["segments"].as_array().unwrap();
            assert_eq!(segments.len(), expected_count);
            assert_eq!(
                segments[0],
                json!({"start": 0.0, "end": 2.43, "value": 0.0})
            );
            assert_eq!(segments.last().unwrap()["end"], 243.0);
        }
        assert_eq!(visitor_count.load(Ordering::SeqCst), 1);
        assert_eq!(player_count.load(Ordering::SeqCst), 1);
        if let Some((_, count)) = watch_server {
            assert_eq!(count.load(Ordering::SeqCst), 1);
        }
        let _ = std::fs::remove_dir_all(directory);
    }
}

/// Serves a redirecting shim (JS `window.location.href`) then the final player page,
/// routing on the requested path (`/player` identifies the final document).
pub(super) fn serve_js_redirect_chain(
    shim: &'static str,
    final_body: &'static str,
) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("test server should bind");
    let url = format!("http://{}", listener.local_addr().unwrap());
    let request_count = Arc::new(AtomicUsize::new(0));
    let request_count_for_thread = Arc::clone(&request_count);

    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().expect("test request should arrive");
            request_count_for_thread.fetch_add(1, Ordering::SeqCst);
            let mut buffer = [0_u8; 1024];
            let _ = stream.read(&mut buffer);
            let request = String::from_utf8_lossy(&buffer).to_string();
            let body = if request.contains("/player") {
                final_body
            } else {
                shim
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream
                .write_all(response.as_bytes())
                .expect("test response should be written");
        }
    });

    (url, request_count)
}

pub(super) fn decode_proxy_opts(proxied_url: &str) -> serde_json::Value {
    let encoded = proxied_url
        .split("/opts_")
        .nth(1)
        .and_then(|value| value.split('/').next())
        .expect("proxied URL should contain opts segment");
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded)
        .expect("opts segment should be base64url");
    serde_json::from_slice(&bytes).expect("opts segment should be JSON")
}
