#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pure Ostium wire data models and Arbitrum contract ABI parameter structs.
pub use ostiumcurl_types as types;

/// Zero-crypto EIP-712 signing domains (`OstiumDelegation`, ERC-2612 `Permit`, gasless intents),
/// deadline/bounds guards, and external signer boundary.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;
/// Validated Arbitrum One/Sepolia Builder REST, WebSocket price stream, and legacy metadata
/// endpoint configuration.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, decoding, host-pinning, signing, endpoint validation, and WebSocket errors.
pub mod error;
/// Transport-blind Ostium Builder REST, Subgraph fallback, and Legacy Metadata operations.
pub mod http;
/// Ostium logical service hosts, header constants, pagination bounds, and rate-limit defaults.
pub mod network;
/// Rate-limit header parsing and deterministic per-bucket sliding-window request weight budgets.
pub mod rate_limit;
/// Transport-blind Ostium WebSocket price stream (`/v1/prices/stream`) session state machine and
/// live price cache.
pub mod ws;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{
  DelegationSignMessage, Eip712Domain, Eip712PrimaryType, OstiumSignPayload, OstiumSignRequest,
  OstiumSigner, PermitSignMessage, sign_close_intent_request, sign_delegation_payload,
  sign_open_intent_request, sign_permit_payload, sign_remove_collateral_intent_request,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiErrorResponse, DecodeError, WsProtocolError};
pub use error::{EncodeError, EndpointConfigError, EndpointUrlField, SigningError};
pub use http::{AuthRequirement, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, HttpOperation, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, QueryBuilder};
pub use network::EndpointHost;
pub use rate_limit::{OstiumRateLimitHeaders, RateLimitBucket};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use rate_limit::{RateLimitBudget, RateLimitTracker, parse_request_id};
pub use tidecurl_utils::{ClockOffsetTracker, SequenceGap, SlidingWindowConfig};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ws::{PriceCache, TickApplyOutcome};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use ws::{WsOutbound, WsPriceEvent, WsPriceSession, WsPriceSessionConfig};

#[cfg(test)]
mod tests;
