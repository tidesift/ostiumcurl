//! Closed and open protocol enumerations for Ostium Builder REST, WebSocket, SDK client modes,
//! and Arbitrum smart contract interfaces.

use core::{fmt, str::FromStr};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::Utf8Bytes;
use crate::error::ParseEnumError;

/// Top-level health indicator returned by `GET /v1/status` (`"ok"` or `"degraded"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ServiceHealth {
  /// Price feeds and Builder API are healthy (`"ok"`).
  #[view(str = "ok")]
  #[cfg_attr(feature = "serde", serde(rename = "ok"))]
  Ok,
  /// Upstream price feed is stale or degraded (`"degraded"`).
  #[view(str = "degraded")]
  #[cfg_attr(feature = "serde", serde(rename = "degraded"))]
  Degraded,
}

impl ServiceHealth {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ok" => Ok(Self::Ok),
      "degraded" => Ok(Self::Degraded),
      _ => Err(ParseEnumError::new("ServiceHealth")),
    }
  }
}

closed_str_enum_impls!(ServiceHealth, ParseEnumError);

/// Discriminator tag (`"type"`) on `POST /v1/orders` EIP-712 gasless intent requests.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderIntentKind {
  /// Open a new position (`"open"`).
  #[view(str = "open")]
  #[cfg_attr(feature = "serde", serde(rename = "open"))]
  Open,
  /// Close an existing position in full or part (`"close"`).
  #[view(str = "close")]
  #[cfg_attr(feature = "serde", serde(rename = "close"))]
  Close,
  /// Withdraw collateral from an open position (`"removeCollateral"`).
  #[view(str = "removeCollateral")]
  #[cfg_attr(feature = "serde", serde(rename = "removeCollateral"))]
  RemoveCollateral,
}

impl OrderIntentKind {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "open" => Ok(Self::Open),
      "close" => Ok(Self::Close),
      "removeCollateral" => Ok(Self::RemoveCollateral),
      _ => Err(ParseEnumError::new("OrderIntentKind")),
    }
  }
}

closed_str_enum_impls!(OrderIntentKind, ParseEnumError);

/// On-chain `IOstiumTradingStorage.OpenOrderType` (`0 = MARKET`, `1 = LIMIT`, `2 = STOP`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum OpenOrderType {
  /// Market execution (`0`, `"MARKET"`).
  #[view(str = "MARKET")]
  #[cfg_attr(feature = "serde", serde(rename = "MARKET"))]
  Market = 0,
  /// Resting limit entry order (`1`, `"LIMIT"`).
  #[view(str = "LIMIT")]
  #[cfg_attr(feature = "serde", serde(rename = "LIMIT"))]
  Limit = 1,
  /// Resting stop entry order (`2`, `"STOP"`).
  #[view(str = "STOP")]
  #[cfg_attr(feature = "serde", serde(rename = "STOP"))]
  Stop = 2,
}

impl OpenOrderType {
  /// Returns the Solidity ABI `uint8` discriminant (`0`, `1`, or `2`).
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self as u8
  }

  /// Decodes a Solidity ABI `uint8` discriminant into [`OpenOrderType`].
  #[inline]
  pub const fn from_u8(value: u8) -> Result<Self, ParseEnumError> {
    match value {
      0 => Ok(Self::Market),
      1 => Ok(Self::Limit),
      2 => Ok(Self::Stop),
      _ => Err(ParseEnumError::new("OpenOrderType")),
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MARKET" => Ok(Self::Market),
      "LIMIT" => Ok(Self::Limit),
      "STOP" => Ok(Self::Stop),
      _ => Err(ParseEnumError::new("OpenOrderType")),
    }
  }
}

impl TryFrom<u8> for OpenOrderType {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(value: u8) -> Result<Self, ParseEnumError> {
    Self::from_u8(value)
  }
}

impl From<OpenOrderType> for u8 {
  #[inline]
  fn from(value: OpenOrderType) -> Self {
    value.as_u8()
  }
}

closed_str_enum_impls!(OpenOrderType, ParseEnumError);

/// On-chain `IOstiumTradingStorage.LimitOrder` automation trigger kind (`0..=6`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum LimitOrderKind {
  /// Take-profit close trigger (`0`, `"TP"`).
  #[view(str = "TP")]
  #[cfg_attr(feature = "serde", serde(rename = "TP"))]
  Tp = 0,
  /// Stop-loss close trigger (`1`, `"SL"`).
  #[view(str = "SL")]
  #[cfg_attr(feature = "serde", serde(rename = "SL"))]
  Sl = 1,
  /// Liquidation trigger (`2`, `"LIQ"`).
  #[view(str = "LIQ")]
  #[cfg_attr(feature = "serde", serde(rename = "LIQ"))]
  Liq = 2,
  /// Resting open limit/stop entry trigger (`3`, `"OPEN"`).
  #[view(str = "OPEN")]
  #[cfg_attr(feature = "serde", serde(rename = "OPEN"))]
  Open = 3,
  /// Intraday day-trade auto-close trigger (`4`, `"CLOSE_DAY_TRADE"`).
  #[view(str = "CLOSE_DAY_TRADE")]
  #[cfg_attr(feature = "serde", serde(rename = "CLOSE_DAY_TRADE"))]
  CloseDayTrade = 4,
  /// Collateral removal trigger (`5`, `"REMOVE_COLLATERAL"`).
  #[view(str = "REMOVE_COLLATERAL")]
  #[cfg_attr(feature = "serde", serde(rename = "REMOVE_COLLATERAL"))]
  RemoveCollateral = 5,
  /// Pending market close trigger (`6`, `"PENDING_CLOSE"`).
  #[view(str = "PENDING_CLOSE")]
  #[cfg_attr(feature = "serde", serde(rename = "PENDING_CLOSE"))]
  PendingClose = 6,
}

impl LimitOrderKind {
  /// Returns the Solidity ABI `uint8` discriminant (`0..=6`).
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self as u8
  }

  /// Decodes a Solidity ABI `uint8` discriminant into [`LimitOrderKind`].
  #[inline]
  pub const fn from_u8(value: u8) -> Result<Self, ParseEnumError> {
    match value {
      0 => Ok(Self::Tp),
      1 => Ok(Self::Sl),
      2 => Ok(Self::Liq),
      3 => Ok(Self::Open),
      4 => Ok(Self::CloseDayTrade),
      5 => Ok(Self::RemoveCollateral),
      6 => Ok(Self::PendingClose),
      _ => Err(ParseEnumError::new("LimitOrderKind")),
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "TP" => Ok(Self::Tp),
      "SL" => Ok(Self::Sl),
      "LIQ" => Ok(Self::Liq),
      "OPEN" => Ok(Self::Open),
      "CLOSE_DAY_TRADE" => Ok(Self::CloseDayTrade),
      "REMOVE_COLLATERAL" => Ok(Self::RemoveCollateral),
      "PENDING_CLOSE" => Ok(Self::PendingClose),
      _ => Err(ParseEnumError::new("LimitOrderKind")),
    }
  }
}

impl TryFrom<u8> for LimitOrderKind {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(value: u8) -> Result<Self, ParseEnumError> {
    Self::from_u8(value)
  }
}

impl From<LimitOrderKind> for u8 {
  #[inline]
  fn from(value: LimitOrderKind) -> Self {
    value.as_u8()
  }
}

closed_str_enum_impls!(LimitOrderKind, ParseEnumError);

/// On-chain `IOstiumTradingCallbacks.TradeType` (`0 = MARKET`, `1 = LIMIT`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum ContractTradeType {
  /// Market trade (`0`, `"MARKET"`).
  #[view(str = "MARKET")]
  #[cfg_attr(feature = "serde", serde(rename = "MARKET"))]
  Market = 0,
  /// Limit / automation trade (`1`, `"LIMIT"`).
  #[view(str = "LIMIT")]
  #[cfg_attr(feature = "serde", serde(rename = "LIMIT"))]
  Limit = 1,
}

impl ContractTradeType {
  /// Returns the Solidity ABI `uint8` discriminant (`0` or `1`).
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self as u8
  }

  /// Decodes a Solidity ABI `uint8` discriminant into [`ContractTradeType`].
  #[inline]
  pub const fn from_u8(value: u8) -> Result<Self, ParseEnumError> {
    match value {
      0 => Ok(Self::Market),
      1 => Ok(Self::Limit),
      _ => Err(ParseEnumError::new("ContractTradeType")),
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MARKET" => Ok(Self::Market),
      "LIMIT" => Ok(Self::Limit),
      _ => Err(ParseEnumError::new("ContractTradeType")),
    }
  }
}

impl TryFrom<u8> for ContractTradeType {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(value: u8) -> Result<Self, ParseEnumError> {
    Self::from_u8(value)
  }
}

impl From<ContractTradeType> for u8 {
  #[inline]
  fn from(value: ContractTradeType) -> Self {
    value.as_u8()
  }
}

closed_str_enum_impls!(ContractTradeType, ParseEnumError);

/// Settlement outcome returned by `POST /v1/orders` (`"filled"` or `"reverted"`).
///
/// An HTTP `200` response from `POST /v1/orders` does not imply execution succeeded: callers must
/// inspect this status field.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum IntentStatus {
  /// Order executed on-chain (`"filled"`).
  #[view(str = "filled")]
  #[cfg_attr(feature = "serde", serde(rename = "filled"))]
  Filled,
  /// Order reached the chain and reverted without state changes (`"reverted"`).
  #[view(str = "reverted")]
  #[cfg_attr(feature = "serde", serde(rename = "reverted"))]
  Reverted,
}

impl IntentStatus {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "filled" => Ok(Self::Filled),
      "reverted" => Ok(Self::Reverted),
      _ => Err(ParseEnumError::new("IntentStatus")),
    }
  }
}

closed_str_enum_impls!(IntentStatus, ParseEnumError);

/// Atomic batch outcome returned by `POST /v1/onboard` (`"confirmed"` or `"reverted"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OnboardStatus {
  /// All submitted onboarding signatures applied on-chain (`"confirmed"`).
  #[view(str = "confirmed")]
  #[cfg_attr(feature = "serde", serde(rename = "confirmed"))]
  Confirmed,
  /// Atomic onboarding batch reverted (`"reverted"`).
  #[view(str = "reverted")]
  #[cfg_attr(feature = "serde", serde(rename = "reverted"))]
  Reverted,
}

impl OnboardStatus {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "confirmed" => Ok(Self::Confirmed),
      "reverted" => Ok(Self::Reverted),
      _ => Err(ParseEnumError::new("OnboardStatus")),
    }
  }
}

closed_str_enum_impls!(OnboardStatus, ParseEnumError);

/// Outstanding onboarding prerequisite reported in `OnboardState.missing`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OnboardRequirement {
  /// Trader has not delegated `OstiumAtomicTrading` on `OstiumTrading` (`"delegation"`).
  #[view(str = "delegation")]
  #[cfg_attr(feature = "serde", serde(rename = "delegation"))]
  Delegation,
  /// Trader has zero USDC allowance granted to `OstiumTradingStorage` (`"allowance"`).
  #[view(str = "allowance")]
  #[cfg_attr(feature = "serde", serde(rename = "allowance"))]
  Allowance,
}

impl OnboardRequirement {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "delegation" => Ok(Self::Delegation),
      "allowance" => Ok(Self::Allowance),
      _ => Err(ParseEnumError::new("OnboardRequirement")),
    }
  }
}

closed_str_enum_impls!(OnboardRequirement, ParseEnumError);

/// Official `@ostium/builder-sdk` client execution modes.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ClientMode {
  /// Trader EOA owns funds, signs, and submits transactions directly (`"self-self"`).
  #[view(str = "self-self")]
  #[cfg_attr(feature = "serde", serde(rename = "self-self"))]
  SelfSelf,
  /// Trader EOA signs and submits gaslessly via Safe + paymaster (`"self-gasless"`).
  #[view(str = "self-gasless")]
  #[cfg_attr(feature = "serde", serde(rename = "self-gasless"))]
  SelfGasless,
  /// Approved delegate EOA signs and submits on behalf of the trader (`"delegated-self"`).
  #[view(str = "delegated-self")]
  #[cfg_attr(feature = "serde", serde(rename = "delegated-self"))]
  DelegatedSelf,
  /// Approved delegate signs and submits gaslessly via Safe (`"delegated-gasless"`).
  #[view(str = "delegated-gasless")]
  #[cfg_attr(feature = "serde", serde(rename = "delegated-gasless"))]
  DelegatedGasless,
  /// Read-only market data, quotes, and portfolio inspection without signing (`"read-only"`).
  #[view(str = "read-only")]
  #[cfg_attr(feature = "serde", serde(rename = "read-only"))]
  ReadOnly,
}

impl ClientMode {
  /// Returns `true` if the mode submits transactions through an approved delegate.
  #[inline]
  pub const fn is_delegated(self) -> bool {
    matches!(self, Self::DelegatedSelf | Self::DelegatedGasless)
  }

  /// Returns `true` if the mode uses gasless ERC-4337 / Safe submission.
  #[inline]
  pub const fn is_gasless(self) -> bool {
    matches!(self, Self::SelfGasless | Self::DelegatedGasless)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "self-self" => Ok(Self::SelfSelf),
      "self-gasless" => Ok(Self::SelfGasless),
      "delegated-self" => Ok(Self::DelegatedSelf),
      "delegated-gasless" => Ok(Self::DelegatedGasless),
      "read-only" => Ok(Self::ReadOnly),
      _ => Err(ParseEnumError::new("ClientMode")),
    }
  }
}

closed_str_enum_impls!(ClientMode, ParseEnumError);

/// Client filter action acknowledged by a WebSocket `/v1/prices/stream` `"ack"` frame.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsAckFor {
  /// Acknowledgement for a `"subscribe"` frame.
  #[view(str = "subscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "subscribe"))]
  Subscribe,
  /// Acknowledgement for an `"unsubscribe"` frame.
  #[view(str = "unsubscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "unsubscribe"))]
  Unsubscribe,
}

impl WsAckFor {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "subscribe" => Ok(Self::Subscribe),
      "unsubscribe" => Ok(Self::Unsubscribe),
      _ => Err(ParseEnumError::new("WsAckFor")),
    }
  }
}

closed_str_enum_impls!(WsAckFor, ParseEnumError);

/// On-chain `IOstiumTradingCallbacks.CancelReason` (16 documented Solidity `uint8` variants,
/// subgraph-emitted `"TIMEOUT"` for timed-out market orders, plus open `Other(u8)` for forward
/// compatibility with future contract upgrades).
///
/// Serializes known variants as their canonical uppercase names (`"NONE"`, `"MARKET_CLOSED"`,
/// `"TIMEOUT"`, etc.) and unknown `Other(code)` values as `u8`. Deserializes from either canonical
/// uppercase names or `u8` discriminants; unknown discriminants are rejected under `strict-serde`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[non_exhaustive]
pub enum CancelReason {
  /// No cancellation (`0`, `"NONE"`).
  None,
  /// Protocol callbacks are paused (`1`, `"PAUSED"`).
  Paused,
  /// Underlying RWA or session market is closed (`2`, `"MARKET_CLOSED"`).
  MarketClosed,
  /// Execution price exceeded caller `slippageP` bound (`3`, `"SLIPPAGE"`).
  Slippage,
  /// Take-profit price already reached (`4`, `"TP_REACHED"`).
  TpReached,
  /// Stop-loss price already reached (`5`, `"SL_REACHED"`).
  SlReached,
  /// Pair or vault open-interest exposure limit exceeded (`6`, `"EXPOSURE_LIMITS"`).
  ExposureLimits,
  /// Dynamic price impact exceeded protocol ceiling (`7`, `"PRICE_IMPACT"`).
  PriceImpact,
  /// Leverage exceeded pair maximum (`8`, `"MAX_LEVERAGE"`).
  MaxLeverage,
  /// Referenced trade does not exist (`9`, `"NO_TRADE"`).
  NoTrade,
  /// Position is already under liquidation (`10`, `"UNDER_LIQUIDATION"`).
  UnderLiquidation,
  /// Trigger price condition not met (`11`, `"NOT_HIT"`).
  NotHit,
  /// Gain/loss threshold check failed (`12`, `"GAIN_LOSS"`).
  GainLoss,
  /// Opening a day trade is not permitted in the current session window (`13`,
  /// `"DAY_TRADE_NOT_ALLOWED"`).
  DayTradeNotAllowed,
  /// Closing a day trade is not permitted in the current session window (`14`,
  /// `"CLOSE_DAY_TRADE_NOT_ALLOWED"`).
  CloseDayTradeNotAllowed,
  /// Trade parameters or identifier did not match (`15`, `"WRONG_TRADE"`).
  WrongTrade,
  /// Pending market order timed out before oracle fulfillment (`"TIMEOUT"`).
  ///
  /// Emitted by the Ostium subgraph from `OstiumTrading` timeout refund events rather than a
  /// Solidity `CancelReason` `uint8` discriminant, so [`Self::as_u8`] returns `None`.
  Timeout,
  /// Unrecognized future Solidity `uint8` discriminant (rejected under `strict-serde`).
  Other(u8),
}

impl CancelReason {
  /// Converts a Solidity ABI `uint8` discriminant into [`CancelReason`].
  #[inline]
  pub const fn from_u8(code: u8) -> Self {
    match code {
      0 => Self::None,
      1 => Self::Paused,
      2 => Self::MarketClosed,
      3 => Self::Slippage,
      4 => Self::TpReached,
      5 => Self::SlReached,
      6 => Self::ExposureLimits,
      7 => Self::PriceImpact,
      8 => Self::MaxLeverage,
      9 => Self::NoTrade,
      10 => Self::UnderLiquidation,
      11 => Self::NotHit,
      12 => Self::GainLoss,
      13 => Self::DayTradeNotAllowed,
      14 => Self::CloseDayTradeNotAllowed,
      15 => Self::WrongTrade,
      other => Self::Other(other),
    }
  }

  /// Returns the Solidity ABI `uint8` discriminant, or `None` for subgraph-only variants such as
  /// [`CancelReason::Timeout`].
  #[inline]
  pub const fn as_u8(self) -> Option<u8> {
    match self {
      Self::None => Some(0),
      Self::Paused => Some(1),
      Self::MarketClosed => Some(2),
      Self::Slippage => Some(3),
      Self::TpReached => Some(4),
      Self::SlReached => Some(5),
      Self::ExposureLimits => Some(6),
      Self::PriceImpact => Some(7),
      Self::MaxLeverage => Some(8),
      Self::NoTrade => Some(9),
      Self::UnderLiquidation => Some(10),
      Self::NotHit => Some(11),
      Self::GainLoss => Some(12),
      Self::DayTradeNotAllowed => Some(13),
      Self::CloseDayTradeNotAllowed => Some(14),
      Self::WrongTrade => Some(15),
      Self::Timeout => None,
      Self::Other(code) => Some(code),
    }
  }

  /// Returns the canonical wire enum name, or `None` for [`CancelReason::Other`].
  #[inline]
  pub const fn as_str(self) -> Option<&'static str> {
    match self {
      Self::None => Some("NONE"),
      Self::Paused => Some("PAUSED"),
      Self::MarketClosed => Some("MARKET_CLOSED"),
      Self::Slippage => Some("SLIPPAGE"),
      Self::TpReached => Some("TP_REACHED"),
      Self::SlReached => Some("SL_REACHED"),
      Self::ExposureLimits => Some("EXPOSURE_LIMITS"),
      Self::PriceImpact => Some("PRICE_IMPACT"),
      Self::MaxLeverage => Some("MAX_LEVERAGE"),
      Self::NoTrade => Some("NO_TRADE"),
      Self::UnderLiquidation => Some("UNDER_LIQUIDATION"),
      Self::NotHit => Some("NOT_HIT"),
      Self::GainLoss => Some("GAIN_LOSS"),
      Self::DayTradeNotAllowed => Some("DAY_TRADE_NOT_ALLOWED"),
      Self::CloseDayTradeNotAllowed => Some("CLOSE_DAY_TRADE_NOT_ALLOWED"),
      Self::WrongTrade => Some("WRONG_TRADE"),
      Self::Timeout => Some("TIMEOUT"),
      Self::Other(_) => None,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "NONE" => Ok(Self::None),
      "PAUSED" => Ok(Self::Paused),
      "MARKET_CLOSED" => Ok(Self::MarketClosed),
      "SLIPPAGE" => Ok(Self::Slippage),
      "TP_REACHED" => Ok(Self::TpReached),
      "SL_REACHED" => Ok(Self::SlReached),
      "EXPOSURE_LIMITS" => Ok(Self::ExposureLimits),
      "PRICE_IMPACT" => Ok(Self::PriceImpact),
      "MAX_LEVERAGE" => Ok(Self::MaxLeverage),
      "NO_TRADE" => Ok(Self::NoTrade),
      "UNDER_LIQUIDATION" => Ok(Self::UnderLiquidation),
      "NOT_HIT" => Ok(Self::NotHit),
      "GAIN_LOSS" => Ok(Self::GainLoss),
      "DAY_TRADE_NOT_ALLOWED" => Ok(Self::DayTradeNotAllowed),
      "CLOSE_DAY_TRADE_NOT_ALLOWED" => Ok(Self::CloseDayTradeNotAllowed),
      "WRONG_TRADE" => Ok(Self::WrongTrade),
      "TIMEOUT" => Ok(Self::Timeout),
      _ => Err(ParseEnumError::new("CancelReason")),
    }
  }
}

impl From<u8> for CancelReason {
  #[inline]
  fn from(code: u8) -> Self {
    Self::from_u8(code)
  }
}

impl TryFrom<CancelReason> for u8 {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(reason: CancelReason) -> Result<Self, Self::Error> {
    reason
      .as_u8()
      .ok_or_else(|| ParseEnumError::new("CancelReason"))
  }
}

impl fmt::Display for CancelReason {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match *self {
      Self::Other(code) => write!(f, "OTHER({code})"),
      other => match other.as_str() {
        Some(s) => f.write_str(s),
        None => unreachable!(),
      },
    }
  }
}

impl FromStr for CancelReason {
  type Err = ParseEnumError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseEnumError> {
    Self::from_str_inner(s)
  }
}

impl TryFrom<&str> for CancelReason {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseEnumError> {
    Self::from_str_inner(s)
  }
}

impl TryFrom<crate::Utf8Bytes> for CancelReason {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(s: crate::Utf8Bytes) -> Result<Self, ParseEnumError> {
    Self::from_str_inner(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for CancelReason {
  type Error = ParseEnumError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseEnumError> {
    Self::from_str_inner(s.as_str())
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for CancelReason {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match *self {
        Self::Other(code) => serializer.serialize_u8(code),
        other => match other.as_str() {
          Some(name) => serializer.serialize_str(name),
          None => unreachable!(),
        },
      }
    }
  }

  impl<'de> Deserialize<'de> for CancelReason {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct CancelReasonVisitor;

      impl Visitor<'_> for CancelReasonVisitor {
        type Value = CancelReason;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a CancelReason Solidity variant name or u8 discriminant")
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          CancelReason::from_str_inner(value)
            .map_err(|_| E::custom(format_args!("unknown CancelReason `{value}`")))
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          let code = u8::try_from(value)
            .map_err(|_| E::custom(format_args!("CancelReason code out of u8 range: {value}")))?;
          let parsed = CancelReason::from_u8(code);
          #[cfg(feature = "strict-serde")]
          if parsed.is_other() {
            return Err(E::custom(format_args!(
              "unknown CancelReason discriminant `{code}`"
            )));
          }
          Ok(parsed)
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          let code = u8::try_from(value)
            .map_err(|_| E::custom(format_args!("CancelReason code out of u8 range: {value}")))?;
          let parsed = CancelReason::from_u8(code);
          #[cfg(feature = "strict-serde")]
          if parsed.is_other() {
            return Err(E::custom(format_args!(
              "unknown CancelReason discriminant `{code}`"
            )));
          }
          Ok(parsed)
        }
      }

      deserializer.deserialize_any(CancelReasonVisitor)
    }
  }
};

/// Ostium asset class group (`ListedPair.group.name` in `GET /v1/pairs`).
///
/// Covers all six live mainnet asset classes (`stocks`, `crypto`, `forex`, `etf`, `indices`,
/// `commodities`) plus `Other(Utf8Bytes)` for forward compatibility (rejected under
/// `strict-serde`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AssetGroup {
  /// Single-name equities (`"stocks"`).
  Stocks,
  /// Digital assets (`"crypto"`).
  Crypto,
  /// Foreign exchange pairs (`"forex"`).
  Forex,
  /// Exchange-traded funds (`"etf"`).
  Etf,
  /// Equity and macro indices (`"indices"`).
  Indices,
  /// Metals, energy, and other commodities (`"commodities"`).
  Commodities,
  /// Unrecognized future asset class (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AssetGroup {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Stocks => "stocks",
      Self::Crypto => "crypto",
      Self::Forex => "forex",
      Self::Etf => "etf",
      Self::Indices => "indices",
      Self::Commodities => "commodities",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "stocks" => Some(Self::Stocks),
      "crypto" => Some(Self::Crypto),
      "forex" => Some(Self::Forex),
      "etf" => Some(Self::Etf),
      "indices" => Some(Self::Indices),
      "commodities" => Some(Self::Commodities),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AssetGroup, "an Ostium asset group string");

/// Resting entry order type (`RestingOrder.limitType` in `GET /v1/limits`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum RestingLimitType {
  /// Resting limit order (`"LIMIT"`).
  Limit,
  /// Resting stop entry order (`"STOP"`).
  Stop,
  /// Unrecognized future limit type (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RestingLimitType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Limit => "LIMIT",
      Self::Stop => "STOP",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "LIMIT" => Some(Self::Limit),
      "STOP" => Some(Self::Stop),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(RestingLimitType, "a resting limit type string");

/// Subgraph order / trade type (`OpenPosition.tradeType` and `OrderFill.orderType`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum SubgraphOrderType {
  /// Market execution (`"Market"`).
  Market,
  /// Limit or triggered automation order (`"Limit"`).
  Limit,
  /// Stop entry order (`"Stop"`).
  Stop,
  /// Collateral withdrawal order (`"REMOVE_COLLATERAL"`).
  RemoveCollateral,
  /// Collateral top-up order (`"TOP_UP_COLLATERAL"`).
  TopUpCollateral,
  /// Unrecognized future order type (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl SubgraphOrderType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Market => "Market",
      Self::Limit => "Limit",
      Self::Stop => "Stop",
      Self::RemoveCollateral => "REMOVE_COLLATERAL",
      Self::TopUpCollateral => "TOP_UP_COLLATERAL",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "Market" => Some(Self::Market),
      "Limit" => Some(Self::Limit),
      "Stop" => Some(Self::Stop),
      "REMOVE_COLLATERAL" => Some(Self::RemoveCollateral),
      "TOP_UP_COLLATERAL" => Some(Self::TopUpCollateral),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(SubgraphOrderType, "a subgraph order type string");

/// Subgraph execution action (`OrderFill.orderAction` and `GET /v1/orders?orderAction=...`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderAction {
  /// Position opened (`"Open"`).
  Open,
  /// Position closed by trader (`"Close"`).
  Close,
  /// Closed by take-profit trigger (`"TakeProfit"`).
  TakeProfit,
  /// Closed by stop-loss trigger (`"StopLoss"`).
  StopLoss,
  /// Closed by liquidation (`"Liquidation"`).
  Liquidation,
  /// Collateral withdrawn (`"RemoveCollateral"`).
  RemoveCollateral,
  /// Collateral added to an open position (`"TopUpCollateral"`).
  TopUpCollateral,
  /// Intraday day-trade auto-close (`"CloseDayTrade"`).
  CloseDayTrade,
  /// Unrecognized future order action (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderAction {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Open => "Open",
      Self::Close => "Close",
      Self::TakeProfit => "TakeProfit",
      Self::StopLoss => "StopLoss",
      Self::Liquidation => "Liquidation",
      Self::RemoveCollateral => "RemoveCollateral",
      Self::TopUpCollateral => "TopUpCollateral",
      Self::CloseDayTrade => "CloseDayTrade",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "Open" => Some(Self::Open),
      "Close" => Some(Self::Close),
      "TakeProfit" => Some(Self::TakeProfit),
      "StopLoss" => Some(Self::StopLoss),
      "Liquidation" => Some(Self::Liquidation),
      "RemoveCollateral" => Some(Self::RemoveCollateral),
      "TopUpCollateral" => Some(Self::TopUpCollateral),
      "CloseDayTrade" => Some(Self::CloseDayTrade),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderAction, "an order action string");

/// Candlestick resolution for `POST /v1/ohlc` (`"1"`, `"5"`, `"15"`, `"30"`, `"60"`, `"240"`,
/// `"1D"`, `"1W"`, or another supported minute resolution).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OhlcResolution {
  /// 1-minute candles (`"1"`).
  Min1,
  /// 5-minute candles (`"5"`).
  Min5,
  /// 15-minute candles (`"15"`).
  Min15,
  /// 30-minute candles (`"30"`).
  Min30,
  /// 1-hour / 60-minute candles (`"60"`).
  Min60,
  /// 4-hour / 240-minute candles (`"240"`).
  Min240,
  /// 1-day candles (`"1D"`).
  Day1,
  /// 1-week candles (`"1W"`).
  Week1,
  /// Custom resolution string (rejected on deserialize under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OhlcResolution {
  /// Returns the wire-format resolution string.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Min1 => "1",
      Self::Min5 => "5",
      Self::Min15 => "15",
      Self::Min30 => "30",
      Self::Min60 => "60",
      Self::Min240 => "240",
      Self::Day1 => "1D",
      Self::Week1 => "1W",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "1" => Some(Self::Min1),
      "5" => Some(Self::Min5),
      "15" => Some(Self::Min15),
      "30" => Some(Self::Min30),
      "60" => Some(Self::Min60),
      "240" => Some(Self::Min240),
      "1D" => Some(Self::Day1),
      "1W" => Some(Self::Week1),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OhlcResolution, "an OHLC resolution string");

/// Machine-readable error code on WebSocket `/v1/prices/stream` `"error"` frames.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsErrorCode {
  /// Frame was not valid JSON or missing required keys (`"malformed"`).
  Malformed,
  /// Unrecognized client message `"type"` (`"unknown_type"`).
  UnknownType,
  /// One or more supplied pair symbols were invalid (`"invalid_pairs"`).
  InvalidPairs,
  /// `unsubscribe` was sent on an unfiltered connection (`"no_filter"`).
  NoFilter,
  /// Per-socket client message limit (120 msgs/min) exceeded (`"rate_limited"`).
  RateLimited,
  /// Unrecognized future WebSocket error code (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsErrorCode {
  /// Returns the wire-format error code string.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Malformed => "malformed",
      Self::UnknownType => "unknown_type",
      Self::InvalidPairs => "invalid_pairs",
      Self::NoFilter => "no_filter",
      Self::RateLimited => "rate_limited",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "malformed" => Some(Self::Malformed),
      "unknown_type" => Some(Self::UnknownType),
      "invalid_pairs" => Some(Self::InvalidPairs),
      "no_filter" => Some(Self::NoFilter),
      "rate_limited" => Some(Self::RateLimited),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WsErrorCode, "a WebSocket error code string");

/// Official `@ostium/builder-sdk` `OstiumErrorCode` taxonomy.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OstiumErrorCode {
  /// Incompatible or missing configuration for the chosen client mode (`"INVALID_CONFIG"`).
  InvalidConfig,
  /// Input parameters failed client-side validation (`"VALIDATION_FAILED"`).
  ValidationFailed,
  /// Trader has insufficient USDC allowance (`"ALLOWANCE_INSUFFICIENT"`).
  AllowanceInsufficient,
  /// Transaction or ERC-4337 user operation submission failed (`"SUBMISSION_FAILED"`).
  SubmissionFailed,
  /// Missing delegation or action disallowed in the current mode (`"DELEGATION_FAILED"`).
  DelegationFailed,
  /// On-chain contract read or write reverted (`"CONTRACT_ERROR"`).
  ContractError,
  /// RPC or HTTP transport request failed (`"NETWORK_ERROR"`).
  NetworkError,
  /// Submission reached the network with an unknown final receipt (`"SUBMISSION_PENDING"`).
  SubmissionPending,
  /// Unrecognized future SDK error code (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OstiumErrorCode {
  /// Returns the wire-format error code string.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::InvalidConfig => "INVALID_CONFIG",
      Self::ValidationFailed => "VALIDATION_FAILED",
      Self::AllowanceInsufficient => "ALLOWANCE_INSUFFICIENT",
      Self::SubmissionFailed => "SUBMISSION_FAILED",
      Self::DelegationFailed => "DELEGATION_FAILED",
      Self::ContractError => "CONTRACT_ERROR",
      Self::NetworkError => "NETWORK_ERROR",
      Self::SubmissionPending => "SUBMISSION_PENDING",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "INVALID_CONFIG" => Some(Self::InvalidConfig),
      "VALIDATION_FAILED" => Some(Self::ValidationFailed),
      "ALLOWANCE_INSUFFICIENT" => Some(Self::AllowanceInsufficient),
      "SUBMISSION_FAILED" => Some(Self::SubmissionFailed),
      "DELEGATION_FAILED" => Some(Self::DelegationFailed),
      "CONTRACT_ERROR" => Some(Self::ContractError),
      "NETWORK_ERROR" => Some(Self::NetworkError),
      "SUBMISSION_PENDING" => Some(Self::SubmissionPending),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OstiumErrorCode, "an Ostium SDK error code string");

/// Official `@ostium/builder-sdk` `OstiumSubgraphErrorCode` taxonomy.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum SubgraphErrorCode {
  /// Read client configured with invalid endpoint or mode (`"INVALID_CONFIG"`).
  InvalidConfig,
  /// Invalid query arguments (`"INVALID_PARAMS"`).
  InvalidParams,
  /// Subgraph or Builder API HTTP fetch failed (`"FETCH_FAILED"`).
  FetchFailed,
  /// Requested entity or pair was not found (`"NOT_FOUND"`).
  NotFound,
  /// Response payload could not be parsed (`"PARSE_ERROR"`).
  ParseError,
  /// Unrecognized future subgraph error code (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl SubgraphErrorCode {
  /// Returns the wire-format error code string.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::InvalidConfig => "INVALID_CONFIG",
      Self::InvalidParams => "INVALID_PARAMS",
      Self::FetchFailed => "FETCH_FAILED",
      Self::NotFound => "NOT_FOUND",
      Self::ParseError => "PARSE_ERROR",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "INVALID_CONFIG" => Some(Self::InvalidConfig),
      "INVALID_PARAMS" => Some(Self::InvalidParams),
      "FETCH_FAILED" => Some(Self::FetchFailed),
      "NOT_FOUND" => Some(Self::NotFound),
      "PARSE_ERROR" => Some(Self::ParseError),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(SubgraphErrorCode, "an Ostium subgraph error code string");
