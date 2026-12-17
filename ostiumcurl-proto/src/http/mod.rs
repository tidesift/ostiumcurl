//! Transport-blind Ostium Builder REST, Subgraph fallback, and Legacy Metadata operations.

/// Public market data, liquidity, market hours, status, and legacy metadata operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod market;
/// Core `HttpOperation` trait, host-pinned `EncodedRequest`, and dual-shape error decoders.
pub mod operation;
/// Host-pinned gasless onboarding (`POST /v1/onboard`) and order intents (`POST /v1/orders`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod orders;
/// Subgraph-backed wallet portfolio reads (`GET /v1/trades`, `/v1/limits`, `/v1/orders`) and
/// direct GraphQL fallback (`POST /v1/subgraph/gn`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod portfolio;

pub use operation::AuthRequirement;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use operation::EncodedRequest;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use operation::{HttpOperation, decode_ostium_error, decode_ostium_json};
pub use tidecurl_utils::HttpMethod;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::{DefaultJsonCodec, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use tidecurl_utils::{EncodedBody, QueryBuilder};
