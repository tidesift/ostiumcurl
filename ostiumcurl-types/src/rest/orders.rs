//! Gasless EIP-712 onboarding (`POST /v1/onboard`) and order intent execution (`POST /v1/orders`).

use std::boxed::Box;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ThinVec, Utf8Bytes,
  contracts::BuilderFee,
  decimal::{Bps4, Decimal, Leverage2, Price18, Uint256, UsdcAmount6},
  enums::{IntentStatus, OnboardRequirement, OnboardStatus, OrderIntentKind},
  error::InvalidIntentBoundsError,
  ids::{
    ChainId, EvmAddress, EvmSignature65, HexBytes, PairId, TimestampSec, TradeId, TradeSlotIndex,
    TxHash, UserOpHash,
  },
};

/// Maximum `slippageP` accepted by `POST /v1/orders` (`100` in `1e4` scale = `1%`).
pub const MAX_API_SLIPPAGE_P: u32 = 100;

/// Signed `OstiumDelegation` payload submitted inside [`OnboardRequest`].
///
/// The contract verifies the signature with `ecrecover`, so `signature` must be a 65-byte EOA
/// signature ([`EvmSignature65`]) over the live-verified `OstiumDelegation(...)` EIP-712 type.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DelegationPayload {
  /// Must match the target chain's `OstiumAtomicTrading` address.
  delegate: EvmAddress,
  /// Current `OstiumTrading.delegatableNonces(partner)` value (`uint256` decimal string).
  nonce: Uint256,
  /// Signature expiry in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  expiry: TimestampSec,
  /// 65-byte EOA EIP-712 signature (`0x` + 130 hex characters).
  signature: EvmSignature65,
}

/// Signed ERC-2612 USDC `Permit` payload submitted inside [`OnboardRequest`] (Arbitrum One only;
/// Arbitrum Sepolia test USDC lacks `permit`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PermitPayload {
  /// USDC allowance granted to `OstiumTradingStorage` (`1e6`-scaled `uint256`, often
  /// [`Uint256::MAX`]).
  value: Uint256,
  /// Current `USDC.nonces(partner)` value (`uint256` decimal string).
  nonce: Uint256,
  /// Signature deadline in Unix seconds (quoted decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  deadline: TimestampSec,
  /// 65-byte EOA or variable-length ERC-1271 contract wallet signature (`0x...`).
  signature: HexBytes,
}

/// Request body for `POST /v1/onboard` (host-pinned to the matching `chain_id` host).
///
/// At least one of `delegation` or `permit` must be supplied.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OnboardRequest {
  /// Target chain (`42161` on prod host, `421614` on stage host).
  chain_id: ChainId,
  /// Partner wallet address being onboarded.
  partner: EvmAddress,
  /// Optional gasless `OstiumDelegation` signature.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  delegation: Option<DelegationPayload>,
  /// Optional gasless ERC-2612 USDC `Permit` signature (Arbitrum One only).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  permit: Option<PermitPayload>,
}

impl OnboardRequest {
  /// Returns `true` if at least one onboarding action (`delegation` or `permit`) is populated.
  #[inline]
  pub const fn has_action(&self) -> bool {
    self.delegation.is_some() || self.permit.is_some()
  }
}

/// On-chain onboarding state read back after `POST /v1/onboard`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OnboardState {
  /// `true` when both delegation and non-zero USDC allowance are in place.
  onboarded: bool,
  /// Outstanding prerequisites (empty when `onboarded` is `true`).
  #[view(get(const = false))]
  missing: ThinVec<OnboardRequirement>,
  /// Current delegate registered on `OstiumTrading` (`EvmAddress::ZERO` if unset).
  delegate: EvmAddress,
  /// Current USDC allowance granted to `OstiumTradingStorage` (`1e6`-scaled `uint256`).
  allowance: Uint256,
}

/// Response body returned by `POST /v1/onboard`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OnboardResponse {
  /// Atomic batch status (`"confirmed"` or `"reverted"`).
  status: OnboardStatus,
  /// Submitted ERC-4337 user operation hash.
  user_op_hash: UserOpHash,
  /// Landing Arbitrum transaction hash.
  transaction_hash: TxHash,
  /// Decoded revert reason (present only when `status` is `"reverted"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<Utf8Bytes>,
  /// Post-submission onboarding state read back from chain (absent if readback failed).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  state: Option<OnboardState>,
}

impl OnboardResponse {
  /// Returns `true` when `status` is [`OnboardStatus::Confirmed`].
  #[inline]
  pub const fn is_confirmed(&self) -> bool {
    self.status.is_confirmed()
  }
}

/// EIP-712 `OpenIntent` signed for `POST /v1/orders` (`"type": "open"`).
///
/// **Wire width invariant:** `slippage_p` is Solidity `uint256` ([`Uint256`], serialized as a
/// decimal JSON string `"100"`), whereas [`CloseIntent::slippage_p`] is Solidity `uint32`
/// (serialized as a JSON integer `100`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "EIP-712 OpenIntent schema requires all 14 contract fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenIntent {
  /// Margin collateral in USDC scaled by `1e6` (`uint256` string, e.g. `"50000000"`).
  collateral: UsdcAmount6,
  /// Acceptable opening price bound scaled by `1e18` (`uint192` string).
  open_price: Price18,
  /// Take-profit price scaled by `1e18` (`"0"` for none).
  tp: Price18,
  /// Stop-loss price scaled by `1e18` (`"0"` for none).
  sl: Price18,
  /// Signing trader wallet address.
  trader: EvmAddress,
  /// Leverage scaled by `100` (`PRECISION_2`, e.g. `1000` for 10x).
  leverage: Leverage2,
  /// On-chain pair index (`uint16`, e.g. `0` for `BTC-USD`).
  pair_index: PairId,
  /// `true` to open long, `false` to open short.
  buy: bool,
  /// `true` to open under intraday day-trade margin rules.
  is_day_trade: bool,
  /// Builder attribution address (`EvmAddress::ZERO` for none).
  builder: EvmAddress,
  /// Builder fee rate (`uint32`; send `0` when `builder` is `EvmAddress::ZERO`).
  builder_fee: u32,
  /// Maximum acceptable slippage relative to `open_price` (`uint256` string; Builder API enforces
  /// `0 < slippageP <= 100`).
  slippage_p: Uint256,
  /// Any unused random `uint256` nonce for this trader (unordered).
  nonce: Uint256,
  /// Intent expiry in Unix seconds (`now < deadline <= now + 60`, quoted string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  deadline: TimestampSec,
}

impl OpenIntent {
  /// Projects `(builder, builder_fee)` into the on-chain [`BuilderFee`] contract parameter struct.
  #[inline]
  pub const fn builder_fee_config(&self) -> BuilderFee {
    BuilderFee::new(self.builder, self.builder_fee)
  }

  /// Validates Builder API numeric bounds (`collateral > 0`, `leverage > 0`,
  /// `0 < slippage_p <= MAX_API_SLIPPAGE_P`).
  #[inline]
  pub const fn validate_api_bounds(&self) -> Result<(), InvalidIntentBoundsError> {
    if self.collateral.is_zero() {
      return Err(InvalidIntentBoundsError::ZeroAmount);
    }
    if self.leverage.get() == 0 {
      return Err(InvalidIntentBoundsError::ZeroLeverage);
    }
    match self.slippage_p.try_to_u64() {
      Some(s) if s > 0 && s <= MAX_API_SLIPPAGE_P as u64 => Ok(()),
      _ => Err(InvalidIntentBoundsError::SlippageOutOfRange),
    }
  }
}

/// EIP-712 `CloseIntent` signed for `POST /v1/orders` (`"type": "close"`).
///
/// **Wire width invariant:** `slippage_p` is Solidity `uint32` (serialized as a JSON integer
/// `100`), whereas [`OpenIntent::slippage_p`] is Solidity `uint256` (serialized as a decimal JSON
/// string `"100"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "EIP-712 CloseIntent schema requires all 9 contract fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CloseIntent {
  /// Signing trader wallet address (must own the trade).
  trader: EvmAddress,
  /// On-chain pair index (`uint16`).
  pair_index: PairId,
  /// Trade slot index within the pair (`uint8`, `execution.tradeIndex` from open).
  index: TradeSlotIndex,
  /// Trade identifier (`execution.tradeId` from open).
  trade_id: TradeId,
  /// Portion of the position to close in `1e4` scale (`1..=10000`, where `10000` is 100%).
  close_percentage: Bps4,
  /// Acceptable close price bound scaled by `1e18` (`uint192` string).
  market_price: Price18,
  /// Maximum acceptable slippage (`uint32` integer; Builder API enforces `0 < slippageP <= 100`).
  slippage_p: u32,
  /// Any unused random `uint256` nonce for this trader.
  nonce: Uint256,
  /// Intent expiry in Unix seconds (`now < deadline <= now + 60`, quoted string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  deadline: TimestampSec,
}

impl CloseIntent {
  /// Validates Builder API numeric bounds (`1 <= close_percentage <= 10000`,
  /// `1 <= slippage_p <= MAX_API_SLIPPAGE_P`).
  #[inline]
  pub const fn validate_api_bounds(&self) -> Result<(), InvalidIntentBoundsError> {
    let pct = self.close_percentage.get();
    if pct == 0 || pct > Bps4::MAX {
      return Err(InvalidIntentBoundsError::ClosePercentageOutOfRange);
    }
    if self.slippage_p == 0 || self.slippage_p > MAX_API_SLIPPAGE_P {
      return Err(InvalidIntentBoundsError::SlippageOutOfRange);
    }
    Ok(())
  }
}

/// EIP-712 `RemoveCollateralIntent` signed for `POST /v1/orders` (`"type": "removeCollateral"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RemoveCollateralIntent {
  /// Signing trader wallet address (must own the trade).
  trader: EvmAddress,
  /// On-chain pair index (`uint16`).
  pair_index: PairId,
  /// Trade slot index within the pair (`uint8`).
  index: TradeSlotIndex,
  /// Trade identifier to withdraw collateral from.
  trade_id: TradeId,
  /// Collateral amount to withdraw in USDC scaled by `1e6` (`uint256` string, strictly positive).
  remove_amount: UsdcAmount6,
  /// Any unused random `uint256` nonce for this trader.
  nonce: Uint256,
  /// Intent expiry in Unix seconds (`now < deadline <= now + 60`, quoted string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::timestamp_sec_as_str")
  )]
  deadline: TimestampSec,
}

impl RemoveCollateralIntent {
  /// Validates Builder API numeric bounds (`remove_amount > 0`).
  #[inline]
  pub const fn validate_api_bounds(&self) -> Result<(), InvalidIntentBoundsError> {
    if self.remove_amount.is_zero() {
      return Err(InvalidIntentBoundsError::ZeroAmount);
    }
    Ok(())
  }
}

/// Discriminated intent payload carried inside [`OrderIntentRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderIntentPayload {
  /// Open a new position (`"type": "open"`).
  Open(Box<OpenIntent>),
  /// Close an open position (`"type": "close"`).
  Close(CloseIntent),
  /// Withdraw collateral from an open position (`"type": "removeCollateral"`).
  RemoveCollateral(RemoveCollateralIntent),
}

impl OrderIntentPayload {
  /// Returns the matching [`OrderIntentKind`] wire discriminator (`"open"`, `"close"`, or
  /// `"removeCollateral"`).
  #[inline]
  pub const fn kind(&self) -> OrderIntentKind {
    match self {
      Self::Open(_) => OrderIntentKind::Open,
      Self::Close(_) => OrderIntentKind::Close,
      Self::RemoveCollateral(_) => OrderIntentKind::RemoveCollateral,
    }
  }
}

/// Tagged request envelope for `POST /v1/orders` (`{"type", "chainId", "intent", "signature"}`).
///
/// Supports arbitrary JSON key ordering (including `"intent"` before `"type"`) without
/// `serde(flatten)` while enforcing `strict-serde` unknown-field rejection.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct OrderIntentRequest {
  /// Target chain (`42161` on prod host, `421614` on stage host).
  chain_id: ChainId,
  /// Typed EIP-712 intent body (`Open`, `Close`, or `RemoveCollateral`).
  intent: OrderIntentPayload,
  /// EIP-712 signature (`0x...`; 65-byte ECDSA or ERC-1271 contract wallet bytes).
  signature: HexBytes,
}

impl OrderIntentRequest {
  /// Builds an `"open"` order intent request.
  #[inline]
  pub fn open(chain_id: ChainId, intent: OpenIntent, signature: HexBytes) -> Self {
    Self {
      chain_id,
      intent: OrderIntentPayload::Open(Box::new(intent)),
      signature,
    }
  }

  /// Builds a `"close"` order intent request.
  #[inline]
  pub const fn close(chain_id: ChainId, intent: CloseIntent, signature: HexBytes) -> Self {
    Self {
      chain_id,
      intent: OrderIntentPayload::Close(intent),
      signature,
    }
  }

  /// Builds a `"removeCollateral"` order intent request.
  #[inline]
  pub const fn remove_collateral(
    chain_id: ChainId,
    intent: RemoveCollateralIntent,
    signature: HexBytes,
  ) -> Self {
    Self {
      chain_id,
      intent: OrderIntentPayload::RemoveCollateral(intent),
      signature,
    }
  }

  /// Returns the `"type"` discriminator for this request.
  #[inline]
  pub const fn kind(&self) -> OrderIntentKind {
    self.intent.kind()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  fn decode_buffered_intent<E: DeError>(
    kind: OrderIntentKind,
    raw: BufferedValue,
  ) -> Result<OrderIntentPayload, E> {
    match kind {
      OrderIntentKind::Open => Ok(OrderIntentPayload::Open(Box::new(raw.deserialize_into()?))),
      OrderIntentKind::Close => Ok(OrderIntentPayload::Close(raw.deserialize_into()?)),
      OrderIntentKind::RemoveCollateral => Ok(OrderIntentPayload::RemoveCollateral(
        raw.deserialize_into()?,
      )),
    }
  }

  impl Serialize for OrderIntentRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(4))?;
      map.serialize_entry("type", &self.intent.kind())?;
      map.serialize_entry("chainId", &self.chain_id)?;
      match &self.intent {
        OrderIntentPayload::Open(v) => map.serialize_entry("intent", v)?,
        OrderIntentPayload::Close(v) => map.serialize_entry("intent", v)?,
        OrderIntentPayload::RemoveCollateral(v) => map.serialize_entry("intent", v)?,
      }
      map.serialize_entry("signature", &self.signature)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for OrderIntentRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct OrderIntentRequestVisitor;

      impl<'de> Visitor<'de> for OrderIntentRequestVisitor {
        type Value = OrderIntentRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a POST /v1/orders intent request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut kind: Option<OrderIntentKind> = None;
          let mut chain_id: Option<ChainId> = None;
          let mut intent: Option<OrderIntentPayload> = None;
          let mut raw_intent: Option<BufferedValue> = None;
          let mut signature: Option<HexBytes> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "type" => {
                if kind.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                kind = Some(map.next_value()?);
              }
              "chainId" => {
                if chain_id.is_some() {
                  return Err(A::Error::duplicate_field("chainId"));
                }
                chain_id = Some(map.next_value()?);
              }
              "intent" => {
                if intent.is_some() || raw_intent.is_some() {
                  return Err(A::Error::duplicate_field("intent"));
                }
                if let Some(tag) = kind {
                  let parsed = match tag {
                    OrderIntentKind::Open => OrderIntentPayload::Open(Box::new(map.next_value()?)),
                    OrderIntentKind::Close => OrderIntentPayload::Close(map.next_value()?),
                    OrderIntentKind::RemoveCollateral => {
                      OrderIntentPayload::RemoveCollateral(map.next_value()?)
                    }
                  };
                  intent = Some(parsed);
                } else {
                  raw_intent = Some(map.next_value()?);
                }
              }
              "signature" => {
                if signature.is_some() {
                  return Err(A::Error::duplicate_field("signature"));
                }
                signature = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["type", "chainId", "intent", "signature"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let kind = kind.ok_or_else(|| A::Error::missing_field("type"))?;
          let chain_id = chain_id.ok_or_else(|| A::Error::missing_field("chainId"))?;
          let intent = match (intent, raw_intent) {
            (Some(v), None) => v,
            (None, Some(raw)) => decode_buffered_intent(kind, raw)?,
            (None, None) => return Err(A::Error::missing_field("intent")),
            (Some(_), Some(_)) => unreachable!(),
          };
          let signature = signature.ok_or_else(|| A::Error::missing_field("signature"))?;

          Ok(OrderIntentRequest {
            chain_id,
            intent,
            signature,
          })
        }
      }

      deserializer.deserialize_map(OrderIntentRequestVisitor)
    }
  }
};

/// Execution summary nested under [`OrderIntentResponse::execution`] when `status` is `"filled"`.
///
/// Populated fields depend on the submitted intent `type`; amounts are human-scale decimal strings
/// parsed losslessly into [`Decimal`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderExecution {
  /// Trade identifier acted on (for `"open"`, the newly assigned trade ID).
  trade_id: TradeId,
  /// Assigned trade slot index (`"open"` only).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trade_index: Option<TradeSlotIndex>,
  /// Actual executed fill price (`"open"` and `"close"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fill_price: Option<Decimal>,
  /// Remaining collateral after opening fees (`"open"` only).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  collateral: Option<Decimal>,
  /// Executed position quantity in base asset units (`"open"` only, e.g. `0.0124` BTC).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trade_notional: Option<Decimal>,
  /// USDC sent back to the trader (`"close"` only).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  usdc_sent_to_trader: Option<Decimal>,
  /// Signed realized PnL percentage (`"close"` only; negative on loss).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  percent_profit: Option<Decimal>,
  /// Closed percentage (`"close"` only; `100` for a full close).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  percent_closed: Option<Decimal>,
  /// Collateral withdrawn in USDC (`"removeCollateral"` only).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  removed_amount: Option<Decimal>,
  /// Resulting position leverage after collateral withdrawal (`"removeCollateral"` only).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  new_leverage: Option<Decimal>,
}

/// Response body returned by `POST /v1/orders`.
///
/// **Important:** HTTP `200` does NOT imply execution succeeded — always inspect
/// [`Self::is_filled`] (`status == IntentStatus::Filled`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderIntentResponse {
  /// On-chain outcome (`"filled"` or `"reverted"`).
  status: IntentStatus,
  /// Submitted ERC-4337 user operation hash.
  user_op_hash: UserOpHash,
  /// Landing Arbitrum transaction hash.
  transaction_hash: TxHash,
  /// Decoded revert reason (present only when `status` is `"reverted"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<Utf8Bytes>,
  /// Execution summary (present only when `status` is `"filled"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  execution: Option<OrderExecution>,
}

impl OrderIntentResponse {
  /// Returns `true` when `status` is [`IntentStatus::Filled`].
  #[inline]
  pub const fn is_filled(&self) -> bool {
    self.status.is_filled()
  }
}
