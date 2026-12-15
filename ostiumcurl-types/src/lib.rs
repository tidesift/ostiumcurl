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

#[macro_use]
mod macros;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Pure-data Arbitrum Solidity ABI parameter structs (`OstiumTrading`, `OstiumTradingStorage`,
/// `Delegatable`, and ERC-2612 `Permit`).
pub mod contracts;

/// Exact base-10 decimals, fixed-scale contract parameter types, and string-encoded integer wire
/// newtypes.
pub mod decimal;

/// Closed and open protocol enumerations for Ostium Builder REST, WebSocket, client modes, and
/// Arbitrum contracts.
pub mod enums;

/// Parse, validation, and Builder REST API error models.
pub mod error;

/// Strongly-typed Ostium identifiers, Arbitrum chain definitions, pure `no_std` EVM hex
/// primitives, and unit-explicit timestamps.
pub mod ids;

/// Builder REST API (`/v1/*`), subgraph fallback, and legacy metadata wire models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod rest;

/// WebSocket price stream wire models (`WS /v1/prices/stream`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use contracts::{
  BuilderFee, DelegationAuth, Erc2612Permit, OpenLimitOrder, PendingAutomationOrder,
  PendingMarketOrderV2, PendingRemoveCollateral, Trade, TradeInfo,
};
pub use decimal::{
  Bps4, Decimal, Leverage2, Price18, SignedStringI64, StringI128, StringU64, Uint256, UsdcAmount6,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  AssetGroup, OhlcResolution, OrderAction, OstiumErrorCode, RestingLimitType, SubgraphErrorCode,
  SubgraphOrderType, WsErrorCode,
};
pub use enums::{
  CancelReason, ClientMode, ContractTradeType, IntentStatus, LimitOrderKind, OnboardRequirement,
  OnboardStatus, OpenOrderType, OrderIntentKind, ServiceHealth, WsAckFor,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{BuilderApiErrorBody, BuilderFrameworkError, BuilderUpstreamError, JsonValue};
pub use error::{
  InvalidBpsError, InvalidChainIdError, InvalidHexError, InvalidHexLength,
  InvalidIntentBoundsError, InvalidLeverageError, ParseDecimalError, ParseEnumError,
  ParseUintError,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{AssetSymbol, HexBytes, MarketKey, PairSymbol, TradeId};
pub use ids::{
  ChainId, EvmAddress, EvmSignature65, FeedId, PairId, ScheduleId, TimestampMs, TimestampSec,
  TradeSlotIndex, TxHash, UserOpHash,
};
pub use packvec::{ThinVec, Utf8Bytes};

/// Converts an owned `String` into [`Utf8Bytes`], adopting its allocation when pointer-width
/// atomics are available and copying otherwise.
#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[cfg(test)]
mod tests;
