//! Protocol encoding, decoding, signing, endpoint validation, host-pinning, and WebSocket errors
//! for Ostium.

#[cfg(any(feature = "std", feature = "alloc"))]
use std::boxed::Box;

#[cfg(any(feature = "std", feature = "alloc"))]
use ostiumcurl_types::{BuilderApiErrorBody, Utf8Bytes, ws::WsErrorFrame};
use ostiumcurl_types::{
  ChainId, EvmAddress, InvalidBpsError, InvalidChainIdError, InvalidHexError,
  InvalidIntentBoundsError, InvalidLeverageError,
};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
use vitrina::View;

/// Identifies which Ostium endpoint URL field failed strict RFC 3986 validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// Builder REST API base URL.
  #[view(str = "builder_rest_url")]
  BuilderRest,
  /// Builder WebSocket price stream URL.
  #[view(str = "builder_ws_url")]
  BuilderWs,
  /// Legacy read-only metadata backend base URL.
  #[view(str = "legacy_metadata_url")]
  LegacyMetadata,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid Ostium endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured Ostium Builder REST non-2xx error response (`Framework` or OHLC `UpstreamProxy`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {body}")]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct ApiErrorResponse {
  /// Raw HTTP status code returned by the Builder API.
  status: u16,
  /// Parsed Ostium error envelope (`Framework` or `UpstreamProxy`).
  #[source]
  body: BuilderApiErrorBody,
  /// Optional `x-request-id` correlation header value.
  #[view(option, default(value = None), get(const = false))]
  request_id: Option<Utf8Bytes>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the primary `"error"` string from either error envelope shape.
  #[inline]
  pub fn error(&self) -> &str {
    self.body.error()
  }

  /// Returns the `"message"` detail when present, or falls back to `"error"`.
  #[inline]
  pub fn detail(&self) -> &str {
    self.body.detail()
  }

  /// Returns `true` if this response indicates HTTP `429` rate limiting.
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429
  }

  /// Returns `true` if this response indicates HTTP `401` or `403` authorization/allowlist failure.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401 || self.status == 403
  }

  /// Returns `true` if the server reported stale price feeds (`503` with `stale: true`).
  #[inline]
  pub const fn is_stale_prices(&self) -> bool {
    match &self.body {
      BuilderApiErrorBody::Framework(fw) => matches!(fw.stale(), Some(true)),
      _ => false,
    }
  }
}

/// Error returned while validating or encoding an Ostium REST or WebSocket request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// Gasless order intent violated Builder API numeric bounds.
  #[error("{0}")]
  InvalidIntentBounds(#[from] InvalidIntentBoundsError),
  /// `0x` hex field failed validation.
  #[error("{0}")]
  InvalidHex(#[from] InvalidHexError),
  /// Unsupported Arbitrum chain ID.
  #[error("{0}")]
  InvalidChainId(#[from] InvalidChainIdError),
  /// Basis-point parameter out of bounds.
  #[error("{0}")]
  InvalidBps(#[from] InvalidBpsError),
  /// Leverage parameter invalid.
  #[error("{0}")]
  InvalidLeverage(#[from] InvalidLeverageError),
  /// Host-pinned write endpoint (`POST /v1/onboard` or `POST /v1/orders`) targeted a mismatched
  /// chain host.
  #[error("host-pinned endpoint requires chain {expected}, got {actual}")]
  HostChainMismatch {
    /// Chain ID pinned to the target `Endpoints` host.
    expected: ChainId,
    /// Chain ID carried in the write request payload.
    actual: ChainId,
  },
  /// ERC-2612 USDC `permit` was supplied for a chain whose USDC contract lacks `permit`
  /// (Arbitrum Sepolia).
  #[error("ERC-2612 USDC permit is not supported on chain {0}; use on-chain approve instead")]
  PermitUnsupportedOnChain(ChainId),
  /// Request parameter violated an Ostium protocol invariant.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding an Ostium REST or WebSocket response.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured Ostium Builder API error response.
  #[error("{0}")]
  Api(#[from] Box<ApiErrorResponse>),
  /// Non-2xx HTTP status with an unstructured response body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected UTF-8 payload contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ApiErrorResponse> for DecodeError {
  #[inline]
  fn from(err: ApiErrorResponse) -> Self {
    Self::Api(Box::new(err))
  }
}

/// Error returned by the zero-crypto Ostium EIP-712 signing seam.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// Gasless order intent violated Builder API numeric bounds before signing.
  #[error("{0}")]
  InvalidIntentBounds(#[from] InvalidIntentBoundsError),
  /// `0x` hex field or signature failed validation.
  #[error("{0}")]
  InvalidHex(#[from] InvalidHexError),
  /// ERC-2612 USDC `permit` requested on Arbitrum Sepolia (unsupported by test USDC).
  #[error("ERC-2612 USDC permit is not supported on chain {0}")]
  PermitUnsupportedOnChain(ChainId),
  /// Gasless intent deadline fell outside `now < deadline <= now + 60` seconds.
  #[error("gasless intent deadline must satisfy now < deadline <= now + 60 seconds")]
  DeadlineWindowExceeded,
  /// Delegation target did not match the chain's `OstiumAtomicTrading` contract.
  #[error("delegation delegate mismatch: expected {expected}, got {actual}")]
  DelegateMismatch {
    /// Expected `OstiumAtomicTrading` delegate address.
    expected: EvmAddress,
    /// Supplied delegate address.
    actual: EvmAddress,
  },
  /// ERC-2612 permit spender did not match `OstiumTradingStorage` (NOT `OstiumTrading`).
  #[error("USDC permit spender mismatch: expected OstiumTradingStorage {expected}, got {actual}")]
  SpenderMismatch {
    /// Expected `OstiumTradingStorage` spender address.
    expected: EvmAddress,
    /// Supplied spender address.
    actual: EvmAddress,
  },
  /// Signable payload violated an Ostium invariant before signing.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid signable payload: {0}")]
  InvalidParameter(Utf8Bytes),
  /// External cryptographic signer implementation returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Error returned while driving `WsPriceSession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound control frame failed validation or encoding.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound price stream frame failed UTF-8 or JSON decoding.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server returned an `error` frame (`malformed`, `no_filter`, `rate_limited`, etc.).
  #[error("ws server error ({:?}): {}", .0.code(), .0.message())]
  ServerError(WsErrorFrame),
  /// Attempted to `unsubscribe` on an unfiltered connection; reconnect with `?pairs=...` instead.
  #[error("cannot unsubscribe on an unfiltered price stream; reconnect with ?pairs= to narrow")]
  UnsubscribeRequiresFilter,
  /// Cannot send a control frame while disconnected.
  #[error("WebSocket session is not connected")]
  NotConnected,
}
