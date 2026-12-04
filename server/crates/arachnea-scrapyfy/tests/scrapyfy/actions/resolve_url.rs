use super::*;

#[test]
fn apply_wraps_resolved_urls_when_proxy_is_enabled() {
    let params = HashMap::from([(
        HTTP_PROXY_PUBLIC_PATH_PARAM.to_string(),
        "/arachnea/api/proxy".to_string(),
    )]);

    let values = apply(
        vec!["/images/poster.jpg".to_string()],
        "https://french-anime.com/animes/",
        &params,
        true,
        &HashMap::new(),
        &[],
        None,
        None,
    );

    assert_eq!(
        values,
        vec!["/arachnea/api/proxy/https://french-anime.com/images/poster.jpg"]
    );
    let fixture: crate::ScraperAction = serde_yaml::from_str(include_str!(
        "../../fixtures/actions/resolve-url-proxy-tls.yaml"
    ))
    .unwrap();
    fixture.validate("url", "test").unwrap();
    for kind in ["resolve_url", "resolve_url_from_parent"] {
        let parent = if kind == "resolve_url_from_parent" {
            "levels: 1\n"
        } else {
            ""
        };
        let invalid = format!("type: {kind}\n{parent}proxy_prevalidate_destination_tls: false");
        let action: crate::ScraperAction = serde_yaml::from_str(&invalid).unwrap();
        assert!(action.validate("url", "test").is_err());
        assert!(serde_yaml::from_str::<crate::ScraperAction>(&format!(
            "type: {kind}\n{parent}proxy: true\nproxy_prevalidate_destination_tls: invalid"
        ))
        .is_err());
        #[cfg(feature = "arachnea-proxy")]
        for value in [false, true] {
            use base64::Engine;
            let yaml = format!("type: {kind}\n{parent}proxy: true\nproxy_prevalidate_destination_tls: {value}\nproxy_headers:\n  arachnea-proxy-prevalidate-destination-tls: 'true'");
            let action: crate::ScraperAction = serde_yaml::from_str(&yaml).unwrap();
            action.validate("url", "test").unwrap();
            let urls = action.apply(
                &None,
                vec!["/images/poster.jpg".into()],
                &params,
                "https://example.test/series/page",
                None,
                None,
            );
            let path = urls[0].strip_prefix("/arachnea/api/proxy/").unwrap();
            let encoded = path
                .strip_prefix("opts_")
                .unwrap()
                .split('/')
                .next()
                .unwrap();
            let opts: serde_json::Value = serde_json::from_slice(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD
                    .decode(encoded)
                    .unwrap(),
            )
            .unwrap();
            let name = arachnea_proxy::core::PROXY_HEADER_PARAMETER_PREVALIDATE_DESTINATION_TLS;
            assert_eq!(
                opts["headers"],
                serde_json::json!([[name, value.to_string()]])
            );
            let core = arachnea_proxy::core::ArachneaProxyCore::new(Default::default()).unwrap();
            let input = arachnea_core::controler::ControlerStreamInput {
                path: path.into(),
                query: String::new(),
                method: "GET".into(),
                headers: HashMap::new(),
                remote_addr: None,
                native_webview: None,
                body: Vec::new(),
                entry_point: "http://127.0.0.1/arachnea/api/proxy".into(),
                force_buffer_response: false,
            };
            let prepared =
                arachnea_proxy::http::proxy_service::prepare_proxy_http_source(&core, &input)
                    .unwrap();
            assert_eq!(
                prepared
                    .request
                    .client_context
                    .get_string("prevalidate_destination_tls"),
                Some(value.to_string().as_str())
            );
            assert!(!prepared
                .request
                .headers
                .keys()
                .any(|header| header.eq_ignore_ascii_case(name)));
            assert!(prepared.request.verify_tls);
            let redirect = prepared.redirect(&core, 302, "/other").unwrap();
            assert_eq!(
                redirect
                    .request
                    .client_context
                    .get_string("prevalidate_destination_tls"),
                Some(value.to_string().as_str())
            );
        }
    }
}

#[test]
fn apply_keeps_direct_urls_when_proxy_is_disabled() {
    let params = HashMap::from([(
        HTTP_PROXY_PUBLIC_PATH_PARAM.to_string(),
        "/arachnea/api/proxy".to_string(),
    )]);

    let values = apply(
        vec!["/images/poster.jpg".to_string()],
        "https://french-anime.com/animes/",
        &params,
        false,
        &HashMap::new(),
        &[],
        None,
        None,
    );

    assert_eq!(values, vec!["https://french-anime.com/images/poster.jpg"]);
}
