//! Pure-data Solidity ABI parameter structs (`IOstiumTradingStorage`, `Delegatable`, and
//! ERC-2612 `Permit`) for Sans-I/O calldata encoding in `ostiumcurl-proto`.
//!
//! Every type in this module is `Copy` and compiles in core-only `no_std` builds without
//! allocation or cryptographic dependencies.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::{Bps4, Leverage2, Price18, Uint256, UsdcAmount6},
  enums::{LimitOrderKind, OpenOrderType},
  ids::{EvmAddress, EvmSignature65, PairId, TimestampSec, TradeSlotIndex},
};

/// EIP-712 domain name for `OstiumTrading` (`Delegatable`).
pub const OSTIUM_TRADING_DOMAIN_NAME: &str = "Ostium";

/// EIP-712 domain version for `OstiumTrading` (`Delegatable`).
pub const OSTIUM_TRADING_DOMAIN_VERSION: &str = "1";

/// EIP-712 domain name for `OstiumAtomicTrading` gasless intents.
pub const OSTIUM_ATOMIC_TRADING_DOMAIN_NAME: &str = "OstiumAtomicTrading";

/// EIP-712 domain version for `OstiumAtomicTrading` gasless intents.
pub const OSTIUM_ATOMIC_TRADING_DOMAIN_VERSION: &str = "1";

/// Live-verified EIP-712 primary type string for `OstiumTrading.setDelegateWithSignature`.
///
/// Verified via `eth_call` `DELEGATION_TYPEHASH()` on both Arbitrum One and Arbitrum Sepolia
/// (public repo `Delegatable.sol` still lists stale `Delegation(...)`).
pub const OSTIUM_DELEGATION_TYPE_STRING: &str =
  "OstiumDelegation(address delegator,address delegate,uint256 nonce,uint256 expiry)";

/// Live-verified `keccak256(OSTIUM_DELEGATION_TYPE_STRING)` returned by
/// `OstiumTrading.DELEGATION_TYPEHASH()` on both Arbitrum One and Arbitrum Sepolia.
pub const OSTIUM_DELEGATION_TYPEHASH: [u8; 32] = [
  0x21, 0xbf, 0x94, 0xf4, 0x4c, 0x12, 0xf8, 0x76, 0xa7, 0xe7, 0xcd, 0xca, 0x90, 0xf9, 0x97, 0x97,
  0xbb, 0xb9, 0xd0, 0x2a, 0x78, 0xd8, 0x8e, 0x6e, 0x6e, 0x93, 0xcf, 0x61, 0x7a, 0xc4, 0xc1, 0x45,
];

/// Canonical EIP-712 primary type string for ERC-2612 USDC `Permit`.
pub const ERC2612_PERMIT_TYPE_STRING: &str =
  "Permit(address owner,address spender,uint256 value,uint256 nonce,uint256 deadline)";

/// Canonical EIP-712 primary type string for `OstiumAtomicTrading.OpenIntent`.
pub const OPEN_INTENT_TYPE_STRING: &str = "OpenIntent(uint256 collateral,uint192 openPrice,uint192 tp,uint192 sl,address trader,uint32 leverage,uint16 pairIndex,bool buy,bool isDayTrade,address builder,uint32 builderFee,uint256 slippageP,uint256 nonce,uint256 deadline)";

/// Canonical EIP-712 primary type string for `OstiumAtomicTrading.CloseIntent`.
pub const CLOSE_INTENT_TYPE_STRING: &str = "CloseIntent(address trader,uint16 pairIndex,uint8 index,uint256 tradeId,uint16 closePercentage,uint192 marketPrice,uint32 slippageP,uint256 nonce,uint256 deadline)";

/// Canonical EIP-712 primary type string for `OstiumAtomicTrading.RemoveCollateralIntent`.
pub const REMOVE_COLLATERAL_INTENT_TYPE_STRING: &str = "RemoveCollateralIntent(address trader,uint16 pairIndex,uint8 index,uint256 tradeId,uint256 removeAmount,uint256 nonce,uint256 deadline)";

/// Solidity `IOstiumTradingStorage.Trade` struct passed to `OstiumTrading.openTrade`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "Solidity IOstiumTradingStorage.Trade tuple has 10 fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Trade {
  /// Margin collateral (`uint256`, `PRECISION_6`).
  collateral: UsdcAmount6,
  /// Entry or trigger price (`uint192`, `PRECISION_18`).
  open_price: Price18,
  /// Take-profit price (`uint192`, `PRECISION_18`; `0` for none).
  tp: Price18,
  /// Stop-loss price (`uint192`, `PRECISION_18`; `0` for none).
  sl: Price18,
  /// Owning trader address (`address`).
  trader: EvmAddress,
  /// Position leverage (`uint32`, `PRECISION_2`).
  leverage: Leverage2,
  /// Pair index (`uint16`).
  pair_index: PairId,
  /// Per-pair trade slot index (`uint8`).
  index: TradeSlotIndex,
  /// `true` for long, `false` for short.
  buy: bool,
  /// `true` for intraday day-trade margin.
  is_day_trade: bool,
}

/// Solidity `IOstiumTradingStorage.BuilderFee` struct passed alongside `Trade` in `openTrade`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderFee {
  /// Builder attribution address (`EvmAddress::ZERO` for no builder).
  builder: EvmAddress,
  /// Builder fee parameter (`uint32`; `0` when `builder` is `EvmAddress::ZERO`).
  builder_fee: u32,
}

impl BuilderFee {
  /// Zero builder attribution (`EvmAddress::ZERO`, fee `0`).
  pub const NONE: Self = Self {
    builder: EvmAddress::ZERO,
    builder_fee: 0,
  };

  /// Returns `true` when no builder attribution is configured.
  #[inline]
  pub const fn is_none(&self) -> bool {
    self.builder.is_zero() && self.builder_fee == 0
  }
}

/// Solidity `IOstiumTradingStorage.TradeInfo` metadata tuple returned by `getOpenTradeInfo`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradeInfo {
  /// Unique trade identifier (`uint256`).
  trade_id: Uint256,
  /// Position open-interest notional (`uint256`, `PRECISION_18`).
  oi_notional: Uint256,
  /// Initial leverage at position open (`uint32`, `PRECISION_2`).
  initial_leverage: Leverage2,
  /// Last `block.timestamp` when TP was updated (`uint32`).
  tp_last_updated: u32,
  /// Last `block.timestamp` when SL was updated (`uint32`).
  sl_last_updated: u32,
  /// Creation `block.timestamp` (`uint32`).
  created_at: u32,
  /// Obsolete market-close flag replaced by `LimitOrderKind::PendingClose`.
  deprecated_being_market_closed: bool,
}

/// Solidity `IOstiumTradingStorage.OpenLimitOrder` struct stored for resting limit/stop orders.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "Solidity IOstiumTradingStorage.OpenLimitOrder tuple has 13 fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenLimitOrder {
  /// Margin collateral (`uint256`, `PRECISION_6`).
  collateral: UsdcAmount6,
  /// Trigger price (`uint192`, `PRECISION_18`).
  target_price: Price18,
  /// Take-profit price (`uint192`, `PRECISION_18`; `0` for none).
  tp: Price18,
  /// Stop-loss price (`uint192`, `PRECISION_18`; `0` for none).
  sl: Price18,
  /// Owning trader address (`address`).
  trader: EvmAddress,
  /// Leverage (`uint32`, `PRECISION_2`).
  leverage: Leverage2,
  /// Creation `block.timestamp` (`uint32`).
  created_at: u32,
  /// Last-modified `block.timestamp` (`uint32`).
  last_updated: u32,
  /// Pair index (`uint16`).
  pair_index: PairId,
  /// Resting order trigger type (`LIMIT` or `STOP`).
  order_type: OpenOrderType,
  /// Per-pair open-limit slot index (`uint8`).
  index: TradeSlotIndex,
  /// `true` to open long, `false` to open short.
  buy: bool,
  /// `true` for intraday day-trade margin.
  is_day_trade: bool,
}

/// Solidity `IOstiumTradingStorage.PendingMarketOrderV2` struct awaiting Gelato keeper callback.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PendingMarketOrderV2 {
  /// Block number when the order was initiated (`uint256`).
  block: Uint256,
  /// Caller-supplied reference price (`uint192`, `PRECISION_18`).
  wanted_price: Price18,
  /// Acceptable slippage bound (`uint32`, `PRECISION_2` %).
  slippage_p: u32,
  /// Underlying [`Trade`] tuple.
  trade: Trade,
  /// Close percentage (`uint16`, `PRECISION_2` %, `10000` = 100%).
  percentage: Bps4,
}

/// Solidity `IOstiumTradingStorage.PendingAutomationOrder` struct awaiting keeper execution.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PendingAutomationOrder {
  /// Owning trader address.
  trader: EvmAddress,
  /// Pair index (`uint16`).
  pair_index: PairId,
  /// Per-pair slot index (`uint8`).
  index: TradeSlotIndex,
  /// Automation trigger kind (`TP`, `SL`, `LIQ`, `OPEN`, `CLOSE_DAY_TRADE`, etc.).
  order_type: LimitOrderKind,
  /// Target trade identifier (`uint256`).
  trade_id: Uint256,
}

/// Solidity `IOstiumTradingStorage.PendingRemoveCollateral` struct awaiting callback settlement.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PendingRemoveCollateral {
  /// USDC amount requested for withdrawal (`uint256`, `PRECISION_6`).
  remove_amount: UsdcAmount6,
  /// Owning trader address.
  trader: EvmAddress,
  /// Pair index (`uint16`).
  pair_index: PairId,
  /// Per-pair slot index (`uint8`).
  index: TradeSlotIndex,
  /// Target trade identifier (`uint256`).
  trade_id: Uint256,
}

/// Parameters for `Delegatable.setDelegateWithSignature` (`OstiumTrading`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DelegationAuth {
  /// Delegating trader EOA address.
  delegator: EvmAddress,
  /// Authorized delegate address (for gasless Builder API, `OstiumAtomicTrading`).
  delegate: EvmAddress,
  /// `OstiumTrading.delegatableNonces(delegator)` value (`uint256`).
  nonce: Uint256,
  /// Signature expiration timestamp in Unix seconds.
  expiry: TimestampSec,
  /// 65-byte EOA ECDSA signature (`r || s || v`).
  signature: EvmSignature65,
}

impl DelegationAuth {
  /// Returns the 32-byte `r` signature coordinate for ABI encoding.
  #[inline]
  pub const fn r(&self) -> [u8; 32] {
    self.signature.r()
  }

  /// Returns the 32-byte `s` signature coordinate for ABI encoding.
  #[inline]
  pub const fn s(&self) -> [u8; 32] {
    self.signature.s()
  }

  /// Returns the `v` recovery byte for ABI encoding.
  #[inline]
  pub const fn v(&self) -> u8 {
    self.signature.v()
  }
}

/// Parameters for ERC-2612 `USDC.permit` on Arbitrum One (`spender` is `OstiumTradingStorage`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Erc2612Permit {
  /// Token owner granting allowance.
  owner: EvmAddress,
  /// Spender receiving allowance (`OstiumTradingStorage`, not `OstiumTrading`).
  spender: EvmAddress,
  /// Allowance value in `1e6`-scaled micro-USDC (`uint256`, often [`Uint256::MAX`]).
  value: Uint256,
  /// `USDC.nonces(owner)` value (`uint256`).
  nonce: Uint256,
  /// Permit expiration timestamp in Unix seconds.
  deadline: TimestampSec,
  /// 65-byte EOA ECDSA signature (`r || s || v`).
  signature: EvmSignature65,
}

impl Erc2612Permit {
  /// Returns the 32-byte `r` signature coordinate for ABI encoding.
  #[inline]
  pub const fn r(&self) -> [u8; 32] {
    self.signature.r()
  }

  /// Returns the 32-byte `s` signature coordinate for ABI encoding.
  #[inline]
  pub const fn s(&self) -> [u8; 32] {
    self.signature.s()
  }

  /// Returns the `v` recovery byte for ABI encoding.
  #[inline]
  pub const fn v(&self) -> u8 {
    self.signature.v()
  }
}
