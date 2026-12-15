//! Strongly-typed Ostium identifiers, Arbitrum chain definitions, pure `no_std` EVM hexadecimal
//! primitives, and unit-explicit timestamps.

use core::{fmt, str::FromStr};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::decimal::Uint256;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::ParseUintError;
use crate::error::{InvalidChainIdError, InvalidHexError, InvalidHexLength};

/// Legacy read-only Ostium metadata backend host (`/PricePublish/latest-prices`).
pub const LEGACY_METADATA_HOST: &str = "https://metadata-backend.ostium.io";

#[inline]
const fn decode_hex_nibble(b: u8) -> Option<u8> {
  match b {
    b'0'..=b'9' => Some(b - b'0'),
    b'a'..=b'f' => Some(b - b'a' + 10),
    b'A'..=b'F' => Some(b - b'A' + 10),
    _ => None,
  }
}

pub(crate) const fn parse_fixed_hex<const N: usize>(s: &str) -> Result<[u8; N], InvalidHexError> {
  let raw = s.as_bytes();
  if raw.len() < 2 || raw[0] != b'0' || (raw[1] != b'x' && raw[1] != b'X') {
    return Err(InvalidHexError::MissingPrefix);
  }
  let hex_len = raw.len() - 2;
  let expected = N * 2;
  if hex_len != expected {
    return Err(InvalidHexError::InvalidLength(InvalidHexLength::new(
      expected, hex_len,
    )));
  }
  let mut out = [0_u8; N];
  let mut i = 0;
  while i < N {
    let hi = match decode_hex_nibble(raw[2 + 2 * i]) {
      Some(v) => v,
      None => return Err(InvalidHexError::InvalidChar),
    };
    let lo = match decode_hex_nibble(raw[2 + 2 * i + 1]) {
      Some(v) => v,
      None => return Err(InvalidHexError::InvalidChar),
    };
    out[i] = (hi << 4) | lo;
    i += 1;
  }
  Ok(out)
}

fixed_hex_bytes_newtype!(
  /// `0x`-prefixed 20-byte EVM address (trader wallet, delegate, builder, or Ostium contract).
  EvmAddress,
  20,
  "a 0x-prefixed 20-byte EVM address (40 hex characters)"
);

fixed_hex_bytes_newtype!(
  /// `0x`-prefixed 32-byte Stork or Chainlink Data Streams oracle feed identifier.
  FeedId,
  32,
  "a 0x-prefixed 32-byte oracle feed identifier (64 hex characters)"
);

fixed_hex_bytes_newtype!(
  /// `0x`-prefixed 32-byte Arbitrum transaction hash.
  TxHash,
  32,
  "a 0x-prefixed 32-byte transaction hash (64 hex characters)"
);

fixed_hex_bytes_newtype!(
  /// `0x`-prefixed 32-byte ERC-4337 user operation hash returned by `POST /v1/onboard` and
  /// `POST /v1/orders`.
  UserOpHash,
  32,
  "a 0x-prefixed 32-byte ERC-4337 user operation hash (64 hex characters)"
);

fixed_hex_bytes_newtype!(
  /// `0x`-prefixed 65-byte EOA secp256k1 ECDSA signature (`r || s || v`).
  ///
  /// Required by `OstiumDelegation` (`POST /v1/onboard` `delegation.signature`) and
  /// `Delegatable.setDelegateWithSignature`, which recover the signer with `ecrecover`.
  EvmSignature65,
  65,
  "a 0x-prefixed 65-byte ECDSA signature (130 hex characters)"
);

impl EvmSignature65 {
  /// Constructs a 65-byte `(r || s || v)` signature from its ECDSA components.
  #[inline]
  pub const fn from_rsv(r: [u8; 32], s: [u8; 32], v: u8) -> Self {
    let mut out = [0_u8; 65];
    let mut i = 0;
    while i < 32 {
      out[i] = r[i];
      out[32 + i] = s[i];
      i += 1;
    }
    out[64] = v;
    Self(out)
  }

  /// Extracts the 32-byte `r` component (bytes `0..32`).
  #[inline]
  pub const fn r(&self) -> [u8; 32] {
    let mut out = [0_u8; 32];
    let mut i = 0;
    while i < 32 {
      out[i] = self.0[i];
      i += 1;
    }
    out
  }

  /// Extracts the 32-byte `s` component (bytes `32..64`).
  #[inline]
  pub const fn s(&self) -> [u8; 32] {
    let mut out = [0_u8; 32];
    let mut i = 0;
    while i < 32 {
      out[i] = self.0[32 + i];
      i += 1;
    }
    out
  }

  /// Extracts the recovery byte `v` (byte `64`).
  #[inline]
  pub const fn v(&self) -> u8 {
    self.0[64]
  }
}

const fn const_address(s: &str) -> EvmAddress {
  match EvmAddress::from_hex(s) {
    Ok(addr) => addr,
    Err(_) => panic!("invalid built-in Ostium contract address"),
  }
}

/// Supported Ostium Arbitrum chain identifiers (`42161` mainnet or `421614` Sepolia testnet).
///
/// Write endpoints (`POST /v1/onboard`, `POST /v1/orders`) are strictly host-pinned to their
/// matching environment (`builder.prod.bedrock.ostium.io` for Arbitrum One,
/// `builder.stage.bedrock.ostium.io` for Arbitrum Sepolia).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
#[repr(u64)]
pub enum ChainId {
  /// Arbitrum One mainnet (`42161`).
  ArbitrumOne = 42_161,
  /// Arbitrum Sepolia testnet (`421614`).
  ArbitrumSepolia = 421_614,
}

impl ChainId {
  /// Raw numeric chain ID for Arbitrum One (`42161`).
  pub const ARBITRUM_ONE_ID: u64 = 42_161;

  /// Raw numeric chain ID for Arbitrum Sepolia (`421614`).
  pub const ARBITRUM_SEPOLIA_ID: u64 = 421_614;

  /// Returns the numeric EVM chain ID (`42161` or `421614`).
  #[inline]
  pub const fn as_u64(self) -> u64 {
    self as u64
  }

  /// Converts a raw numeric chain ID into [`ChainId`].
  #[inline]
  pub const fn from_u64(chain_id: u64) -> Result<Self, InvalidChainIdError> {
    match chain_id {
      Self::ARBITRUM_ONE_ID => Ok(Self::ArbitrumOne),
      Self::ARBITRUM_SEPOLIA_ID => Ok(Self::ArbitrumSepolia),
      other => Err(InvalidChainIdError::new(other)),
    }
  }

  /// Returns `true` for Arbitrum One mainnet (`42161`).
  #[inline]
  pub const fn is_mainnet(self) -> bool {
    matches!(self, Self::ArbitrumOne)
  }

  /// Returns `true` for Arbitrum Sepolia testnet (`421614`).
  #[inline]
  pub const fn is_testnet(self) -> bool {
    matches!(self, Self::ArbitrumSepolia)
  }

  /// Returns the canonical Builder REST API base URL for this chain.
  #[inline]
  pub const fn builder_host(self) -> &'static str {
    match self {
      Self::ArbitrumOne => "https://builder.prod.bedrock.ostium.io",
      Self::ArbitrumSepolia => "https://builder.stage.bedrock.ostium.io",
    }
  }

  /// Returns the canonical Builder WebSocket price stream URL for this chain.
  #[inline]
  pub const fn ws_price_stream_url(self) -> &'static str {
    match self {
      Self::ArbitrumOne => "wss://builder.prod.bedrock.ostium.io/v1/prices/stream",
      Self::ArbitrumSepolia => "wss://builder.stage.bedrock.ostium.io/v1/prices/stream",
    }
  }

  /// Returns the verified `OstiumTrading` (`Delegatable` verifyingContract) address.
  #[inline]
  pub const fn trading_contract(self) -> EvmAddress {
    match self {
      Self::ArbitrumOne => const_address("0x6D0bA1f9996DBD8885827e1b2e8f6593e7702411"),
      Self::ArbitrumSepolia => const_address("0x2A9B9c988393f46a2537B0ff11E98c2C15a95afe"),
    }
  }

  /// Returns the verified `OstiumTradingStorage` (USDC `approve`/`permit` spender) address.
  #[inline]
  pub const fn trading_storage_contract(self) -> EvmAddress {
    match self {
      Self::ArbitrumOne => const_address("0xcCd5891083A8acD2074690F65d3024E7D13d66E7"),
      Self::ArbitrumSepolia => const_address("0x0b9F5243B29938668c9Cfbd7557A389EC7Ef88b8"),
    }
  }

  /// Returns the verified `OstiumAtomicTrading` (gasless intent delegate and EIP-712
  /// `verifyingContract`) address.
  #[inline]
  pub const fn atomic_trading_contract(self) -> EvmAddress {
    match self {
      Self::ArbitrumOne => const_address("0x5eB3960C3fd3274cD81fE5972e0de01084bDa325"),
      Self::ArbitrumSepolia => const_address("0x32C06a3eC2A40DABf6A8f645f29321cB7236DAA3"),
    }
  }

  /// Returns the verified USDC collateral token address on this chain.
  #[inline]
  pub const fn usdc_contract(self) -> EvmAddress {
    match self {
      Self::ArbitrumOne => const_address("0xaf88d065e77c8cC2239327C5EDb3A432268e5831"),
      Self::ArbitrumSepolia => const_address("0xe73B11Fb1e3eeEe8AF2a23079A4410Fe1B370548"),
    }
  }

  /// Returns `true` if the chain's USDC token supports ERC-2612 gasless `permit`.
  ///
  /// Arbitrum One USDC supports ERC-2612; Arbitrum Sepolia test USDC lacks `permit`/`nonces` and
  /// requires an on-chain `approve(OstiumTradingStorage, amount)`.
  #[inline]
  pub const fn supports_usdc_permit(self) -> bool {
    matches!(self, Self::ArbitrumOne)
  }
}

impl TryFrom<u64> for ChainId {
  type Error = InvalidChainIdError;

  #[inline]
  fn try_from(value: u64) -> Result<Self, InvalidChainIdError> {
    Self::from_u64(value)
  }
}

impl From<ChainId> for u64 {
  #[inline]
  fn from(chain_id: ChainId) -> Self {
    chain_id.as_u64()
  }
}

impl fmt::Display for ChainId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.as_u64(), f)
  }
}

impl FromStr for ChainId {
  type Err = InvalidChainIdError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, InvalidChainIdError> {
    match s {
      "42161" => Ok(Self::ArbitrumOne),
      "421614" => Ok(Self::ArbitrumSepolia),
      _ => Err(InvalidChainIdError::new(s.parse::<u64>().unwrap_or(0))),
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for ChainId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u64(self.as_u64())
    }
  }

  impl<'de> Deserialize<'de> for ChainId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ChainIdVisitor;

      impl Visitor<'_> for ChainIdVisitor {
        type Value = ChainId;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an Ostium chainId (42161 or 421614, as integer or string)")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          ChainId::from_u64(value).map_err(E::custom)
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map_err(|_| E::custom(format_args!("invalid negative chainId `{value}`")))
            .and_then(|v| ChainId::from_u64(v).map_err(E::custom))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value.parse::<ChainId>().map_err(E::custom)
        }
      }

      deserializer.deserialize_any(ChainIdVisitor)
    }
  }
};

/// On-chain Ostium trading pair index (`uint16`, for example `0` for `BTC-USD`).
///
/// Serializes canonically as a JSON integer (`0`, matching `OpenIntent.pairIndex`) and
/// deserializes from either an integer or decimal string (`"0"` on `ListedPair.id` / `PairRef.id`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct PairId(u16);

impl PairId {
  /// Creates a [`PairId`] from its raw `uint16` index.
  #[inline]
  pub const fn new(id: u16) -> Self {
    Self(id)
  }

  /// Returns the underlying `uint16` pair index.
  #[inline]
  pub const fn get(self) -> u16 {
    self.0
  }
}

impl From<u16> for PairId {
  #[inline]
  fn from(id: u16) -> Self {
    Self(id)
  }
}

impl From<PairId> for u16 {
  #[inline]
  fn from(id: PairId) -> Self {
    id.0
  }
}

impl fmt::Display for PairId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for PairId {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u16>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for PairId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u16(self.0)
    }
  }

  impl<'de> Deserialize<'de> for PairId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PairIdVisitor;

      impl Visitor<'_> for PairIdVisitor {
        type Value = PairId;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u16 pair index as integer or decimal string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          u16::try_from(value)
            .map(PairId)
            .map_err(|_| E::custom(format_args!("PairId out of range: {value}")))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u16::try_from(value)
            .map(PairId)
            .map_err(|_| E::custom(format_args!("PairId out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u16>()
            .map(PairId)
            .map_err(|_| E::custom(format_args!("invalid PairId string `{value}`")))
        }
      }

      deserializer.deserialize_any(PairIdVisitor)
    }
  }
};

/// Numeric trading-hours schedule identifier (`1..=15` observed on live mainnet).
///
/// Serializes canonically as a JSON integer (`Schedule.id` and `MarketHoursResponse.markets`
/// values) and deserializes from either an integer or decimal string.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct ScheduleId(u32);

impl ScheduleId {
  /// Creates a [`ScheduleId`] from its raw numeric identifier.
  #[inline]
  pub const fn new(id: u32) -> Self {
    Self(id)
  }

  /// Returns the underlying numeric schedule identifier.
  #[inline]
  pub const fn get(self) -> u32 {
    self.0
  }
}

impl From<u32> for ScheduleId {
  #[inline]
  fn from(id: u32) -> Self {
    Self(id)
  }
}

impl From<ScheduleId> for u32 {
  #[inline]
  fn from(id: ScheduleId) -> Self {
    id.0
  }
}

impl fmt::Display for ScheduleId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for ScheduleId {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u32>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for ScheduleId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u32(self.0)
    }
  }

  impl<'de> Deserialize<'de> for ScheduleId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ScheduleIdVisitor;

      impl Visitor<'_> for ScheduleIdVisitor {
        type Value = ScheduleId;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u32 schedule ID as integer or decimal string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          u32::try_from(value)
            .map(ScheduleId)
            .map_err(|_| E::custom(format_args!("ScheduleId out of range: {value}")))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u32::try_from(value)
            .map(ScheduleId)
            .map_err(|_| E::custom(format_args!("ScheduleId out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u32>()
            .map(ScheduleId)
            .map_err(|_| E::custom(format_args!("invalid ScheduleId string `{value}`")))
        }
      }

      deserializer.deserialize_any(ScheduleIdVisitor)
    }
  }
};

/// Per-trader, per-pair position or open-limit slot index (`uint8`, `0..=255`).
///
/// Serializes canonically as a JSON integer (`CloseIntent.index`, `RemoveCollateralIntent.index`,
/// `OrderExecution.tradeIndex`) and deserializes from either an integer or decimal string (`"3"`
/// on `OpenPosition.index`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TradeSlotIndex(u8);

impl TradeSlotIndex {
  /// Creates a [`TradeSlotIndex`] from its raw `uint8` slot number.
  #[inline]
  pub const fn new(index: u8) -> Self {
    Self(index)
  }

  /// Returns the underlying `uint8` slot index.
  #[inline]
  pub const fn get(self) -> u8 {
    self.0
  }
}

impl From<u8> for TradeSlotIndex {
  #[inline]
  fn from(index: u8) -> Self {
    Self(index)
  }
}

impl From<TradeSlotIndex> for u8 {
  #[inline]
  fn from(index: TradeSlotIndex) -> Self {
    index.0
  }
}

impl fmt::Display for TradeSlotIndex {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TradeSlotIndex {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u8>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for TradeSlotIndex {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u8(self.0)
    }
  }

  impl<'de> Deserialize<'de> for TradeSlotIndex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct TradeSlotIndexVisitor;

      impl Visitor<'_> for TradeSlotIndexVisitor {
        type Value = TradeSlotIndex;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u8 trade slot index as integer or decimal string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          u8::try_from(value)
            .map(TradeSlotIndex)
            .map_err(|_| E::custom(format_args!("TradeSlotIndex out of range: {value}")))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u8::try_from(value)
            .map(TradeSlotIndex)
            .map_err(|_| E::custom(format_args!("TradeSlotIndex out of range: {value}")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u8>()
            .map(TradeSlotIndex)
            .map_err(|_| E::custom(format_args!("invalid TradeSlotIndex string `{value}`")))
        }
      }

      deserializer.deserialize_any(TradeSlotIndexVisitor)
    }
  }
};

/// Unix epoch timestamp in **seconds** (`i64`).
///
/// Used by `POST /v1/ohlc` (`fromTimestampSeconds`, `toTimestampSeconds`, `lastRequestTimestamp`,
/// `cutoffTimestamps`), `PriceTick.timestampSeconds`, `GET /v1/orders` `since`, subgraph
/// timestamps, and EIP-712 `expiry` / `deadline` fields. Distinct from [`TimestampMs`] to prevent
/// 1000x unit confusion.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampSec(i64);

impl TimestampSec {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampSec`] from raw Unix seconds.
  #[inline]
  pub const fn new(secs: i64) -> Self {
    Self(secs)
  }

  /// Returns the raw Unix seconds value.
  #[inline]
  pub const fn as_secs(self) -> i64 {
    self.0
  }

  /// Converts to [`TimestampMs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_millis(self) -> Option<TimestampMs> {
    match self.0.checked_mul(1_000) {
      Some(ms) => Some(TimestampMs::new(ms)),
      None => None,
    }
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampSec {
  #[inline]
  fn from(secs: i64) -> Self {
    Self(secs)
  }
}

impl From<TimestampSec> for i64 {
  #[inline]
  fn from(ts: TimestampSec) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampSec {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampSec {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

/// Unix epoch timestamp in **milliseconds** (`i64`).
///
/// Used by `OhlcCandle.time`, `ServiceStatus.time`, `PriceFeedStatus.lastTickAt`,
/// `PricesResponse.generatedAt`, `PriceTick.{timestampMs,generatedTsMs}`, and
/// `DepthQuote.priceTimestampMs` / `DepthLadder.priceTimestampMs`. Distinct from [`TimestampSec`]
/// to prevent 1000x unit confusion.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampMs(i64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> TimestampSec {
    TimestampSec::new(self.0 / 1_000)
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Hyphenated Ostium trading pair symbol in `BASE-QUOTE` format (for example, `BTC-USD`,
  /// `SKHY-USD`, or `FTSE-GBP`).
  PairSymbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl PairSymbol {
  /// Converts this hyphenated `BASE-QUOTE` symbol into the unhyphenated [`MarketKey`] spelling
  /// (`BASEQUOTE`, e.g. `BTC-USD` -> `BTCUSD`) used exclusively by `GET /v1/market-hours`.
  pub fn to_market_key(&self) -> MarketKey {
    MarketKey::from_pair_symbol(self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Unhyphenated pair key (for example, `BTCUSD` or `EURUSD`) used exclusively in the `markets`
  /// map returned by `GET /v1/market-hours`.
  MarketKey
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl MarketKey {
  /// Builds a [`MarketKey`] from a hyphenated [`PairSymbol`] by stripping `'-'`.
  pub fn from_pair_symbol(symbol: &PairSymbol) -> Self {
    let mut buf = std::string::String::with_capacity(symbol.len());
    for ch in symbol.as_str().chars() {
      if ch != '-' {
        buf.push(ch);
      }
    }
    Self::from(buf)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Base or quote asset symbol (for example, `BTC`, `USD`, `EUR`, `XAU`, `NVDA`, or `GBP`).
  AssetSymbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Protocol trade identifier encoded as a decimal string on the wire (for example, `"151146"`).
  TradeId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl TradeId {
  /// Parses the trade ID as a `u128`.
  #[inline]
  pub fn parse_u128(&self) -> Result<u128, core::num::ParseIntError> {
    self.as_str().parse::<u128>()
  }

  /// Parses the trade ID as a Solidity `uint256` ([`Uint256`]).
  #[inline]
  pub fn parse_u256(&self) -> Result<Uint256, ParseUintError> {
    Uint256::from_dec_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl From<u64> for TradeId {
  #[inline]
  fn from(id: u64) -> Self {
    Self::from(std::format!("{id}"))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl From<u128> for TradeId {
  #[inline]
  fn from(id: u128) -> Self {
    Self::from(std::format!("{id}"))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Variable-length `0x`-prefixed hexadecimal byte string (for example, EIP-712 / ERC-1271
  /// signatures in `POST /v1/orders` and `POST /v1/onboard` `permit.signature`, or ABI calldata).
  HexBytes
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl HexBytes {
  /// Validates and constructs a non-empty, even-length `0x`-prefixed [`HexBytes`] value.
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidHexError> {
    let hex = value.into();
    Self::validate_str(hex.as_str())?;
    Ok(hex)
  }

  /// Validates that `s` starts with `0x`/`0X` followed by a non-empty even number of ASCII hex
  /// digits (matching OpenAPI `^0x([a-fA-F0-9]{2})+$`).
  pub fn validate_str(s: &str) -> Result<(), InvalidHexError> {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return Err(InvalidHexError::MissingPrefix);
    };
    if hex.is_empty() {
      return Err(InvalidHexError::Empty);
    }
    if !hex.len().is_multiple_of(2) {
      return Err(InvalidHexError::OddLength);
    }
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
      return Err(InvalidHexError::InvalidChar);
    }
    Ok(())
  }

  /// Returns `true` if `s` is a valid non-empty even-length `0x`-prefixed hex string.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    Self::validate_str(s).is_ok()
  }

  /// Returns `true` if the stored string is valid `0x`-prefixed hex bytes.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }

  /// Returns the decoded byte length when the stored string is valid hex, or `None` otherwise.
  #[inline]
  pub fn byte_len(&self) -> Option<usize> {
    if self.is_valid() {
      Some((self.len() - 2) / 2)
    } else {
      None
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl From<EvmSignature65> for HexBytes {
  #[inline]
  fn from(sig: EvmSignature65) -> Self {
    Self::from(std::format!("{sig}"))
  }
}
