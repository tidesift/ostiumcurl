//! Transport-blind Ostium HTTP operation trait, host-pinned encoded request envelope, and
//! dual-shape (`Framework` + OHLC `UpstreamProxy`) error decoders built on `tidecurl_utils`.

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use ostiumcurl_types::BuilderApiErrorBody;
#[cfg(any(feature = "std", feature = "alloc"))]
use ostiumcurl_types::{ChainId, Utf8Bytes};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  endpoints::Endpoints, error::EncodeError, network::EndpointHost, rate_limit::RateLimitBucket,
};

/// Authentication class required by an Ostium REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public unauthenticated market data, portfolio read, subgraph, or legacy metadata endpoint.
  #[view(str = "public")]
  Public,
  /// Requires an EIP-712 signature embedded inside the JSON request body (`POST /v1/onboard`,
  /// `POST /v1/orders`) and allowlisted partner status on the matching host.
  #[view(str = "eip712-signed")]
  Eip712Signed,
}

/// Transport-blind serialized Ostium HTTP request ready for transport dispatch.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "transport-blind HTTP request carries routing, host-pinning, auth, and budget metadata"
      )
    )
  ),
  get(const, attrs(inline))
)]
pub struct EncodedRequest {
  /// Target logical Ostium host (`BuilderRest` or `LegacyMetadata`).
  host: EndpointHost,
  /// Required chain pinning for write endpoints (`POST /v1/onboard` and `POST /v1/orders` reject
  /// mismatched chain hosts with HTTP `400`).
  pinned_chain: Option<ChainId>,
  /// HTTP method (`GET` or `POST`).
  method: HttpMethod,
  /// Relative path and optional query string joined onto `Endpoints::base_url_for(host)`.
  #[view(get(const = false))]
  path_and_query: Utf8Bytes,
  /// Serialized HTTP request body (`EncodedBody::Empty` or `EncodedBody::Json`).
  body: EncodedBody,
  /// Authentication requirements for this operation.
  auth: AuthRequirement,
  /// Rate-limit accounting bucket (`GeneralRest` or `Onboard`).
  bucket: RateLimitBucket,
  /// Request weight charged against `bucket`.
  weight: u32,
  /// Whether retrying on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if this request carries an EIP-712 signed payload.
  #[inline]
  pub const fn requires_eip712_signature(&self) -> bool {
    matches!(self.auth, AuthRequirement::Eip712Signed)
  }

  /// Validates that any host-pinned write request (`POST /v1/onboard` / `POST /v1/orders`)
  /// targets an [`Endpoints`] instance configured for the same Arbitrum [`ChainId`].
  #[inline]
  pub const fn validate_host_pinning(&self, endpoints: &Endpoints) -> Result<(), EncodeError> {
    if let Some(required) = self.pinned_chain
      && required.as_u64() != endpoints.chain_id().as_u64()
    {
      return Err(EncodeError::HostChainMismatch {
        expected: endpoints.chain_id(),
        actual: required,
      });
    }
    Ok(())
  }

  /// Validates host pinning and resolves the complete target URL string against `endpoints`.
  pub fn resolve_url(&self, endpoints: &Endpoints) -> Result<Utf8Bytes, EncodeError> {
    self.validate_host_pinning(endpoints)?;
    Ok(endpoints.resolve_url(self.host, self.path_and_query.as_str()))
  }
}

/// Transport-blind Ostium REST operation encoding requests and decoding responses through a
/// pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on HTTP 2xx success.
  type Response;

  /// Validates invariants and encodes this operation into an [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes a non-2xx Ostium Builder API response into [`DecodeError::Api`] (handling both
/// `Framework` and OHLC `UpstreamProxy` JSON envelopes) or [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_ostium_error<C: JsonCodec>(
  status: u16,
  body: &[u8],
  request_id: Option<Utf8Bytes>,
  codec: &C,
) -> DecodeError {
  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(parsed) = codec.decode_slice::<BuilderApiErrorBody>(trimmed)
  {
    let mut err = ApiErrorResponse::new(status, parsed);
    if let Some(id) = request_id {
      err = err.with_request_id(id);
    }
    return DecodeError::from(err);
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes a standard Ostium REST JSON response, mapping non-2xx responses via
/// [`decode_ostium_error`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_ostium_json<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_ostium_error(status, body, None, codec));
  }
  codec.decode_slice(body).map_err(DecodeError::from)
}
