//! Synchronous and asynchronous HTTP clients for Ostium's Builder REST, Subgraph, and Legacy
//! Metadata APIs built on [`tidecurl_transport`] and [`ostiumcurl_proto`].

use ostiumcurl_proto::{
  DecodeError, EncodeError, EncodedRequest, EndpointConfigError, EndpointOptions, Endpoints,
};
#[cfg(feature = "serde")]
use ostiumcurl_proto::{DefaultJsonCodec, HttpOperation, JsonCodec, parse_request_id};
use ostiumcurl_types::ChainId;
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::{HeaderMap, Response};
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderValue, header::CONTENT_TYPE},
};
use vitrina::View;

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// Ostium endpoint configuration validation failed.
  #[error("invalid Ostium endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding or host-pinning validation of the Ostium HTTP request failed before any network I/O.
  #[error("failed to encode Ostium HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed, preserving the full raw HTTP response.
  #[error("failed to decode Ostium HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Enforces Ostium host-pinning (`POST /v1/onboard` and `POST /v1/orders` must target an
/// [`Endpoints`] instance configured for the same Arbitrum [`ChainId`]) before any network I/O and
/// attaches the canonical `Content-Type` header for non-empty request bodies.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: EncodedRequest,
) -> Result<RawHttpRequest, EncodeError> {
  let url = request.resolve_url(endpoints)?;
  let method = request.method();
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(method, url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.with_header(CONTENT_TYPE, HeaderValue::from_static(ct));
  }
  Ok(raw)
}

#[cfg(feature = "serde")]
fn attach_request_id(err: DecodeError, headers: &HeaderMap) -> DecodeError {
  match err {
    DecodeError::Api(api) if api.request_id().is_none() => {
      if let Some(id) = parse_request_id(
        headers
          .iter()
          .filter_map(|(k, v)| v.to_str().ok().map(|val| (k.as_str(), val))),
      ) {
        DecodeError::from((*api).with_request_id(id))
      } else {
        DecodeError::Api(api)
      }
    }
    other => other,
  }
}

#[cfg(feature = "serde")]
fn decode_operation_response<Op: HttpOperation, C: JsonCodec>(
  operation: &Op,
  response: RawHttpResponse,
  codec: &C,
) -> Result<Response<Op::Response>, FailedResponse<DecodeError>> {
  response.decode_with(|raw| {
    operation
      .decode(raw.status_code(), raw.body(), codec)
      .map_err(|err| attach_request_id(err, raw.headers()))
  })
}

/// Synchronous Ostium HTTP client backed by any [`SyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs a client targeting the canonical Ostium URLs of `chain_id` using `transport`.
  #[inline]
  pub fn official(chain_id: ChainId, transport: T) -> Self {
    Self::new(Endpoints::for_chain(chain_id), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated Ostium [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] synchronously and returns the raw HTTP
  /// response.
  pub fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using [`DefaultJsonCodec`],
  /// returning the full [`http::Response`](Response) with status, version, headers, and decoded
  /// body.
  ///
  /// Call `.into_body()` on the returned response to take ownership of the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &DefaultJsonCodec::default())
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`],
  /// returning the full [`http::Response`](Response) with status, version, headers, and decoded
  /// body.
  ///
  /// Call `.into_body()` on the returned response to take ownership of the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(encoded)?;
    decode_operation_response(operation, response, codec).map_err(HttpClientError::from)
  }
}

/// Asynchronous Ostium HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  transport: T,
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      transport,
    }
  }

  /// Constructs an async client targeting the canonical Ostium URLs of `chain_id` using
  /// `transport`.
  #[inline]
  pub fn official(chain_id: ChainId, transport: T) -> Self {
    Self::new(Endpoints::for_chain(chain_id), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Returns the validated Ostium [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] asynchronously and returns the raw HTTP
  /// response.
  pub async fn send_encoded(
    &self,
    request: EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request)?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using
  /// [`DefaultJsonCodec`], returning the full [`http::Response`](Response) with status, version,
  /// headers, and decoded body.
  ///
  /// Call `.into_body()` on the returned response to take ownership of the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_with_codec(operation, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using a custom
  /// [`JsonCodec`], returning the full [`http::Response`](Response) with status, version,
  /// headers, and decoded body.
  ///
  /// Call `.into_body()` on the returned response to take ownership of the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(encoded).await?;
    decode_operation_response(operation, response, codec).map_err(HttpClientError::from)
  }
}

/// Blocking Ostium HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting Arbitrum One mainnet (`42161`) with default
  /// transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_chain(ChainId::ArbitrumOne)
  }

  /// Creates a blocking `ureq` client targeting Arbitrum Sepolia testnet (`421614`) with default
  /// transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_chain(ChainId::ArbitrumSepolia)
  }

  /// Creates a blocking `ureq` client targeting `chain_id` with default transport settings.
  #[inline]
  pub fn for_chain(chain_id: ChainId) -> Self {
    Self::official(chain_id, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous Ostium HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting Arbitrum One mainnet (`42161`) with default
  /// transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_chain(ChainId::ArbitrumOne)
  }

  /// Creates an async `reqwest` client targeting Arbitrum Sepolia testnet (`421614`) with default
  /// transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_chain(ChainId::ArbitrumSepolia)
  }

  /// Creates an async `reqwest` client targeting `chain_id` with default transport settings.
  #[inline]
  pub fn for_chain(chain_id: ChainId) -> Self {
    Self::official(chain_id, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
