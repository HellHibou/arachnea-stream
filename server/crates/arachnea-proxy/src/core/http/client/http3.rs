//! Explicit HTTP/3 requests over UDP sockets opened by the existing routing core.

use super::{ProxiedHttpRequest, SimpleHttpClient};
use crate::core::http::response_classifier::ProxyResponseStream;
use crate::core::{ArachneaProxyCore, ClientParameter, ConnectRequest, ProxyError, Result};
use bytes::{Buf, Bytes};
use std::{collections::HashMap, sync::Arc};

/// Keeps QUIC and its HTTP/3 driver alive until the response is consumed or dropped.
struct ResponseConnection {
    /// Dropping the last sender closes HTTP/3, even while a response is still open.
    _sender: h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>,
    /// UDP endpoint owning the routed socket.
    _endpoint: quinn::Endpoint,
    /// Connection closed when the caller releases the response.
    connection: quinn::Connection,
    /// Protocol driver aborted when no response consumer remains.
    driver: tokio::task::JoinHandle<()>,
}

impl Drop for ResponseConnection {
    fn drop(&mut self) {
        self.connection.close(quinn::VarInt::from_u32(0), b"");
        self.driver.abort();
    }
}

impl SimpleHttpClient {
    /// Resolves the explicit upstream version without silently downgrading invalid values.
    ///
    /// # Arguments
    /// * `request` - Request carrying the local HTTP version parameter.
    ///
    /// # Errors
    /// Rejects versions other than `1.1` and `3`, including non-string values.
    pub(super) fn uses_http3(request: &ProxiedHttpRequest) -> Result<bool> {
        match request
            .client_context
            .get(crate::PROXY_PARAMETER_HTTP_VERSION)
        {
            None => Ok(false),
            Some(ClientParameter::String(version)) if version == "1.1" => Ok(false),
            Some(ClientParameter::String(version)) if version == "3" => Ok(true),
            _ => Err(ProxyError::Config("http_version must be 1.1 or 3".into())),
        }
    }
}

/// Sends one HTTP/3 request without bypassing the selected route or TLS validation.
///
/// # Arguments
/// * `core` - Core with the exact request route already selected and pinned.
/// * `connect_request` - Logical HTTPS destination, routing context and optional trusted IP.
/// * `request` - HTTP metadata and body; redirects remain owned by the shared client.
///
/// # Returns
/// Status, response headers and a stream retaining its connection until completion.
///
/// # Errors
/// Returns routing, certificate, QUIC or HTTP/3 failures. Non-direct UDP routes and
/// TLS bypass are unsupported; neither causes a fallback to another transport.
pub(super) async fn send(
    core: &ArachneaProxyCore,
    connect_request: ConnectRequest,
    request: &ProxiedHttpRequest,
) -> Result<(u16, HashMap<String, String>, ProxyResponseStream)> {
    if !request.verify_tls {
        return Err(ProxyError::Unsupported(
            "HTTP/3 requires TLS certificate validation",
        ));
    }
    let url = url::Url::parse(&request.url)
        .map_err(|_| ProxyError::Protocol("invalid HTTP/3 URL".into()))?;
    if url.scheme() != "https" {
        return Err(ProxyError::Unsupported("HTTP/3 requires an HTTPS URL"));
    }
    let hostname = url
        .host_str()
        .ok_or_else(|| ProxyError::Protocol("HTTP/3 URL has no hostname".into()))?;
    let (socket, remote) = core.bind_direct_udp_request(connect_request).await?;
    tracing::debug!(%remote, "opening routed QUIC connection");
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut crypto = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| ProxyError::Tls(error.to_string()))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    crypto.alpn_protocols = vec![b"h3".to_vec()];
    let crypto = quinn::crypto::rustls::QuicClientConfig::try_from(crypto)
        .map_err(|error| ProxyError::Tls(error.to_string()))?;
    let mut endpoint = quinn::Endpoint::new(
        quinn::EndpointConfig::default(),
        None,
        socket.into_std()?,
        Arc::new(quinn::TokioRuntime),
    )?;
    endpoint.set_default_client_config(quinn::ClientConfig::new(Arc::new(crypto)));
    let connection = endpoint
        .connect(remote, hostname)
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 connect: {error}")))?
        .await
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 handshake: {error}")))?;
    let (mut driver, mut client) = h3::client::builder()
        .max_field_section_size(crate::PROXY_MEDIA_MAX_RESPONSE_HEADER_BYTES as u64)
        .build(h3_quinn::Connection::new(connection.clone()))
        .await
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 setup: {error}")))?;
    let guard = ResponseConnection {
        _sender: client.clone(),
        _endpoint: endpoint,
        connection,
        driver: tokio::spawn(async move {
            driver.wait_idle().await;
        }),
    };
    let mut builder = http::Request::builder()
        .method(request.method.as_str())
        .version(http::Version::HTTP_3)
        .uri(request.url.as_str());
    for (name, value) in &request.headers {
        if !matches!(
            name.to_ascii_lowercase().as_str(),
            "host"
                | "connection"
                | "proxy-connection"
                | "keep-alive"
                | "transfer-encoding"
                | "upgrade"
                | "proxy-authorization"
                | "content-length"
                | "cookie"
        ) {
            builder = builder.header(name, value);
        }
    }
    if !request.cookies.is_empty() {
        let cookies = request
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        builder = builder.header("cookie", cookies);
    }
    let send_body = !request.body.is_empty()
        && !request.method.eq_ignore_ascii_case("GET")
        && !request.method.eq_ignore_ascii_case("HEAD");
    if send_body {
        builder = builder.header("content-length", request.body.len());
    }
    let outgoing = builder
        .body(())
        .map_err(|error| ProxyError::Protocol(format!("invalid HTTP/3 request: {error}")))?;
    let mut stream = client
        .send_request(outgoing)
        .await
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 send: {error}")))?;
    if send_body {
        stream
            .send_data(Bytes::copy_from_slice(&request.body))
            .await
            .map_err(|error| ProxyError::Protocol(format!("HTTP/3 request body: {error}")))?;
    }
    stream
        .finish()
        .await
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 finish: {error}")))?;
    let response = stream
        .recv_response()
        .await
        .map_err(|error| ProxyError::Protocol(format!("HTTP/3 response: {error}")))?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    let body = futures::stream::try_unfold((stream, guard), |(mut stream, guard)| async move {
        match stream.recv_data().await.map_err(std::io::Error::other)? {
            Some(mut data) => {
                let bytes = data.copy_to_bytes(data.remaining());
                Ok(Some((bytes, (stream, guard))))
            }
            None => {
                stream
                    .recv_trailers()
                    .await
                    .map_err(std::io::Error::other)?;
                Ok(None)
            }
        }
    });
    Ok((status, headers, Box::pin(body)))
}
