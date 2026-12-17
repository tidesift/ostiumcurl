//! Transport-blind Ostium WebSocket price stream (`/v1/prices/stream`) session state machine and
//! deterministic live price cache.

/// Deterministic live price cache and per-pair sequence tracker.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod cache;
/// Sans-I/O WebSocket price stream session state machine (`/v1/prices/stream`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod session;

pub use tidecurl_utils::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker};

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use cache::{PriceCache, TickApplyOutcome};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use session::{WsOutbound, WsPriceEvent, WsPriceSession, WsPriceSessionConfig};
