//! Zero-crypto Ostium EIP-712 signing domains, live-verified `OstiumDelegation` typehash guard,
//! gasless intent bounds/deadline validation, and external signer boundary.
//!
//! No cryptographic primitives or key material live in `ostiumcurl-proto` Layer 1A. Callers supply
//! an implementation of [`OstiumSigner`] to sign validated [`OstiumSignRequest`] payloads.

use std::boxed::Box;

use ostiumcurl_types::{
  ChainId, EvmAddress, EvmSignature65, HexBytes, TimestampSec, Uint256, Utf8Bytes,
  contracts::{
    CLOSE_INTENT_TYPE_STRING, ERC2612_PERMIT_TYPE_STRING, OPEN_INTENT_TYPE_STRING,
    OSTIUM_ATOMIC_TRADING_DOMAIN_NAME, OSTIUM_ATOMIC_TRADING_DOMAIN_VERSION,
    OSTIUM_DELEGATION_TYPE_STRING, OSTIUM_DELEGATION_TYPEHASH, OSTIUM_TRADING_DOMAIN_NAME,
    OSTIUM_TRADING_DOMAIN_VERSION, REMOVE_COLLATERAL_INTENT_TYPE_STRING,
  },
  rest::orders::{
    CloseIntent, DelegationPayload, OpenIntent, OrderIntentRequest, PermitPayload,
    RemoveCollateralIntent,
  },
};
use vitrina::View;

use crate::{error::SigningError, network::MAX_INTENT_DEADLINE_SECS};

/// Canonical EIP-712 primary type for Ostium gasless onboarding and trading intents.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum Eip712PrimaryType {
  /// Live-verified `OstiumDelegation(...)` on `OstiumTrading` (`DELEGATION_TYPEHASH = 0x21bf94...`).
  #[view(str = "OstiumDelegation")]
  OstiumDelegation,
  /// ERC-2612 USDC `Permit(...)` on Arbitrum One USDC (`spender = OstiumTradingStorage`).
  #[view(str = "Permit")]
  Permit,
  /// `OstiumAtomicTrading.OpenIntent(...)` (`slippageP` is `uint256`).
  #[view(str = "OpenIntent")]
  OpenIntent,
  /// `OstiumAtomicTrading.CloseIntent(...)` (`slippageP` is `uint32`).
  #[view(str = "CloseIntent")]
  CloseIntent,
  /// `OstiumAtomicTrading.RemoveCollateralIntent(...)`.
  #[view(str = "RemoveCollateralIntent")]
  RemoveCollateralIntent,
}

impl Eip712PrimaryType {
  /// Returns the canonical Solidity EIP-712 type definition string for this primary type.
  #[inline]
  pub const fn type_string(self) -> &'static str {
    match self {
      Self::OstiumDelegation => OSTIUM_DELEGATION_TYPE_STRING,
      Self::Permit => ERC2612_PERMIT_TYPE_STRING,
      Self::OpenIntent => OPEN_INTENT_TYPE_STRING,
      Self::CloseIntent => CLOSE_INTENT_TYPE_STRING,
      Self::RemoveCollateralIntent => REMOVE_COLLATERAL_INTENT_TYPE_STRING,
    }
  }

  /// Returns the live-verified on-chain typehash when known as a compile-time constant
  /// (`Some(OSTIUM_DELEGATION_TYPEHASH)` for [`Self::OstiumDelegation`]).
  #[inline]
  pub const fn known_typehash(self) -> Option<[u8; 32]> {
    match self {
      Self::OstiumDelegation => Some(OSTIUM_DELEGATION_TYPEHASH),
      _ => None,
    }
  }

  /// Returns `true` if the on-chain verifier uses `ecrecover` exclusively (requiring a 65-byte EOA
  /// signature rather than ERC-1271 contract wallet bytes).
  #[inline]
  pub const fn requires_eoa_signature(self) -> bool {
    matches!(self, Self::OstiumDelegation)
  }
}

impl core::fmt::Display for Eip712PrimaryType {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// EIP-712 domain separator parameters for Ostium Arbitrum signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Eip712Domain {
  /// EIP-712 domain `name` (`"Ostium"`, `"OstiumAtomicTrading"`, or dynamically read `USDC.name()`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// EIP-712 domain `version` (`"1"`, or dynamically read `USDC.version()`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// Target Arbitrum [`ChainId`] (`42161` or `421614`).
  chain_id: ChainId,
  /// Target EIP-712 `verifyingContract` address.
  verifying_contract: EvmAddress,
}

impl Eip712Domain {
  /// Constructs the canonical `OstiumTrading` (`Delegatable`) EIP-712 domain for `chain_id`.
  #[inline]
  pub const fn ostium_trading(chain_id: ChainId) -> Self {
    Self {
      name: Utf8Bytes::from_static(OSTIUM_TRADING_DOMAIN_NAME),
      version: Utf8Bytes::from_static(OSTIUM_TRADING_DOMAIN_VERSION),
      chain_id,
      verifying_contract: chain_id.trading_contract(),
    }
  }

  /// Constructs the canonical `OstiumAtomicTrading` gasless intent EIP-712 domain for `chain_id`.
  #[inline]
  pub const fn ostium_atomic_trading(chain_id: ChainId) -> Self {
    Self {
      name: Utf8Bytes::from_static(OSTIUM_ATOMIC_TRADING_DOMAIN_NAME),
      version: Utf8Bytes::from_static(OSTIUM_ATOMIC_TRADING_DOMAIN_VERSION),
      chain_id,
      verifying_contract: chain_id.atomic_trading_contract(),
    }
  }

  /// Constructs an ERC-2612 USDC `Permit` EIP-712 domain using token `name` and `version` read
  /// dynamically from `USDC.name()` / `USDC.version()`.
  ///
  /// Fails with [`SigningError::PermitUnsupportedOnChain`] on Arbitrum Sepolia because test USDC
  /// lacks `permit` / `nonces`.
  pub fn usdc_permit(
    chain_id: ChainId,
    token_name: impl Into<Utf8Bytes>,
    token_version: impl Into<Utf8Bytes>,
  ) -> Result<Self, SigningError> {
    if !chain_id.supports_usdc_permit() {
      return Err(SigningError::PermitUnsupportedOnChain(chain_id));
    }
    let name = token_name.into();
    let version = token_version.into();
    if name.as_str().is_empty() || version.as_str().is_empty() {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "USDC EIP-712 name and version must not be empty",
      )));
    }
    Ok(Self {
      name,
      version,
      chain_id,
      verifying_contract: chain_id.usdc_contract(),
    })
  }
}

/// Unsigned EIP-712 `OstiumDelegation` message signed for `POST /v1/onboard` or direct
/// `Delegatable.setDelegateWithSignature`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct DelegationSignMessage {
  /// Delegating trader EOA address.
  delegator: EvmAddress,
  /// Authorized delegate address (`OstiumAtomicTrading` for gasless Builder API).
  delegate: EvmAddress,
  /// Current `OstiumTrading.delegatableNonces(delegator)` value.
  nonce: Uint256,
  /// Signature expiration timestamp in Unix seconds.
  expiry: TimestampSec,
}

/// Unsigned EIP-712 ERC-2612 `Permit` message signed for `POST /v1/onboard` on Arbitrum One.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PermitSignMessage {
  /// USDC token owner address.
  owner: EvmAddress,
  /// Spender receiving allowance (must be `OstiumTradingStorage`, NOT `OstiumTrading`).
  spender: EvmAddress,
  /// Allowance value in `1e6`-scaled micro-USDC (`uint256`, often [`Uint256::MAX`]).
  value: Uint256,
  /// Current `USDC.nonces(owner)` value.
  nonce: Uint256,
  /// Permit expiration timestamp in Unix seconds.
  deadline: TimestampSec,
}

/// Discriminated unsigned payload carried inside [`OstiumSignRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OstiumSignPayload {
  /// `OstiumDelegation` message on `OstiumTrading`.
  Delegation(Box<DelegationSignMessage>),
  /// ERC-2612 `Permit` message on Arbitrum One `USDC`.
  Permit(Box<PermitSignMessage>),
  /// `OpenIntent` message on `OstiumAtomicTrading`.
  OpenIntent(Box<OpenIntent>),
  /// `CloseIntent` message on `OstiumAtomicTrading`.
  CloseIntent(Box<CloseIntent>),
  /// `RemoveCollateralIntent` message on `OstiumAtomicTrading`.
  RemoveCollateralIntent(Box<RemoveCollateralIntent>),
}

impl OstiumSignPayload {
  /// Returns the canonical [`Eip712PrimaryType`] for this payload.
  #[inline]
  pub const fn primary_type(&self) -> Eip712PrimaryType {
    match self {
      Self::Delegation(_) => Eip712PrimaryType::OstiumDelegation,
      Self::Permit(_) => Eip712PrimaryType::Permit,
      Self::OpenIntent(_) => Eip712PrimaryType::OpenIntent,
      Self::CloseIntent(_) => Eip712PrimaryType::CloseIntent,
      Self::RemoveCollateralIntent(_) => Eip712PrimaryType::RemoveCollateralIntent,
    }
  }
}

/// Complete, validated EIP-712 signing request passed across the [`OstiumSigner`] boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct OstiumSignRequest {
  /// Derived EIP-712 domain separator parameters.
  domain: Eip712Domain,
  /// Typed Ostium message payload.
  payload: OstiumSignPayload,
}

fn validate_intent_deadline(
  now_sec: TimestampSec,
  deadline: TimestampSec,
) -> Result<(), SigningError> {
  let delta = deadline.as_secs().checked_sub(now_sec.as_secs());
  match delta {
    Some(d) if d > 0 && d <= MAX_INTENT_DEADLINE_SECS => Ok(()),
    _ => Err(SigningError::DeadlineWindowExceeded),
  }
}

impl OstiumSignRequest {
  /// Returns the [`Eip712PrimaryType`] of the inner payload.
  #[inline]
  pub const fn primary_type(&self) -> Eip712PrimaryType {
    self.payload.primary_type()
  }

  /// Validates and constructs an `OstiumDelegation` signing request for gasless Builder API
  /// onboarding (verifying `delegate == chain_id.atomic_trading_contract()`).
  pub fn for_builder_delegation(
    chain_id: ChainId,
    message: DelegationSignMessage,
  ) -> Result<Self, SigningError> {
    let expected = chain_id.atomic_trading_contract();
    if message.delegate() != expected {
      return Err(SigningError::DelegateMismatch {
        expected,
        actual: message.delegate(),
      });
    }
    Ok(Self::for_custom_delegation(chain_id, message))
  }

  /// Constructs an `OstiumDelegation` signing request for direct on-chain delegation to any
  /// delegate address.
  #[inline]
  pub fn for_custom_delegation(chain_id: ChainId, message: DelegationSignMessage) -> Self {
    Self {
      domain: Eip712Domain::ostium_trading(chain_id),
      payload: OstiumSignPayload::Delegation(Box::new(message)),
    }
  }

  /// Validates and constructs an ERC-2612 USDC `Permit` signing request on Arbitrum One, verifying
  /// `spender == chain_id.trading_storage_contract()`.
  pub fn for_usdc_permit(
    chain_id: ChainId,
    token_name: impl Into<Utf8Bytes>,
    token_version: impl Into<Utf8Bytes>,
    message: PermitSignMessage,
  ) -> Result<Self, SigningError> {
    let domain = Eip712Domain::usdc_permit(chain_id, token_name, token_version)?;
    let expected = chain_id.trading_storage_contract();
    if message.spender() != expected {
      return Err(SigningError::SpenderMismatch {
        expected,
        actual: message.spender(),
      });
    }
    Ok(Self {
      domain,
      payload: OstiumSignPayload::Permit(Box::new(message)),
    })
  }

  /// Validates Builder API bounds, builder attribution consistency, and the `now < deadline <=
  /// now + 60` window for an [`OpenIntent`].
  pub fn for_open_intent(
    chain_id: ChainId,
    intent: OpenIntent,
    now_sec: TimestampSec,
  ) -> Result<Self, SigningError> {
    intent.validate_api_bounds()?;
    validate_intent_deadline(now_sec, intent.deadline())?;
    if intent.builder().is_zero() && intent.builder_fee() != 0 {
      return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
        "open intent builder_fee must be zero when builder is zero address",
      )));
    }
    Ok(Self {
      domain: Eip712Domain::ostium_atomic_trading(chain_id),
      payload: OstiumSignPayload::OpenIntent(Box::new(intent)),
    })
  }

  /// Validates Builder API bounds and the `now < deadline <= now + 60` window for a
  /// [`CloseIntent`].
  pub fn for_close_intent(
    chain_id: ChainId,
    intent: CloseIntent,
    now_sec: TimestampSec,
  ) -> Result<Self, SigningError> {
    intent.validate_api_bounds()?;
    validate_intent_deadline(now_sec, intent.deadline())?;
    Ok(Self {
      domain: Eip712Domain::ostium_atomic_trading(chain_id),
      payload: OstiumSignPayload::CloseIntent(Box::new(intent)),
    })
  }

  /// Validates Builder API bounds and the `now < deadline <= now + 60` window for a
  /// [`RemoveCollateralIntent`].
  pub fn for_remove_collateral_intent(
    chain_id: ChainId,
    intent: RemoveCollateralIntent,
    now_sec: TimestampSec,
  ) -> Result<Self, SigningError> {
    intent.validate_api_bounds()?;
    validate_intent_deadline(now_sec, intent.deadline())?;
    Ok(Self {
      domain: Eip712Domain::ostium_atomic_trading(chain_id),
      payload: OstiumSignPayload::RemoveCollateralIntent(Box::new(intent)),
    })
  }
}

/// Zero-crypto external EIP-712 signer boundary for Ostium.
///
/// EOA wallets only need to implement [`Self::signer_address`] and [`Self::sign_eoa`]; ERC-1271
/// smart-contract wallets may additionally override [`Self::sign_intent`] for variable-length
/// intent and permit signatures (note that `OstiumDelegation` always requires a 65-byte EOA
/// signature via [`Self::sign_eoa`]).
pub trait OstiumSigner {
  /// Returns the signing trader EVM address.
  fn signer_address(&self) -> EvmAddress;

  /// Produces a 65-byte EOA secp256k1 signature (`r || s || v`) for `request`.
  fn sign_eoa(&self, request: &OstiumSignRequest) -> Result<EvmSignature65, SigningError>;

  /// Produces a `0x`-prefixed variable-length signature (65-byte EOA or ERC-1271 contract wallet
  /// bytes) for `Permit` or gasless intent requests.
  #[inline]
  fn sign_intent(&self, request: &OstiumSignRequest) -> Result<HexBytes, SigningError> {
    self.sign_eoa(request).map(HexBytes::from)
  }
}

fn sign_intent_checked<S: OstiumSigner + ?Sized>(
  signer: &S,
  request: &OstiumSignRequest,
) -> Result<HexBytes, SigningError> {
  let sig = signer.sign_intent(request)?;
  HexBytes::validate_str(sig.as_str())?;
  Ok(sig)
}

/// Validates and signs a gasless Builder API [`DelegationPayload`] using `OstiumDelegation`.
pub fn sign_delegation_payload<S: OstiumSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  message: DelegationSignMessage,
) -> Result<DelegationPayload, SigningError> {
  let req = OstiumSignRequest::for_builder_delegation(chain_id, message)?;
  let sig = signer.sign_eoa(&req)?;
  Ok(DelegationPayload::new(
    message.delegate(),
    message.nonce(),
    message.expiry(),
    sig,
  ))
}

/// Validates and signs an Arbitrum One ERC-2612 USDC [`PermitPayload`].
pub fn sign_permit_payload<S: OstiumSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  token_name: impl Into<Utf8Bytes>,
  token_version: impl Into<Utf8Bytes>,
  message: PermitSignMessage,
) -> Result<PermitPayload, SigningError> {
  let req = OstiumSignRequest::for_usdc_permit(chain_id, token_name, token_version, message)?;
  let sig = sign_intent_checked(signer, &req)?;
  Ok(PermitPayload::new(
    message.value(),
    message.nonce(),
    message.deadline(),
    sig,
  ))
}

/// Validates and signs a gasless `open` [`OrderIntentRequest`].
pub fn sign_open_intent_request<S: OstiumSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  intent: OpenIntent,
  now_sec: TimestampSec,
) -> Result<OrderIntentRequest, SigningError> {
  let req = OstiumSignRequest::for_open_intent(chain_id, intent, now_sec)?;
  let sig = sign_intent_checked(signer, &req)?;
  Ok(OrderIntentRequest::open(chain_id, intent, sig))
}

/// Validates and signs a gasless `close` [`OrderIntentRequest`].
pub fn sign_close_intent_request<S: OstiumSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  intent: CloseIntent,
  now_sec: TimestampSec,
) -> Result<OrderIntentRequest, SigningError> {
  let req = OstiumSignRequest::for_close_intent(chain_id, intent.clone(), now_sec)?;
  let sig = sign_intent_checked(signer, &req)?;
  Ok(OrderIntentRequest::close(chain_id, intent, sig))
}

/// Validates and signs a gasless `removeCollateral` [`OrderIntentRequest`].
pub fn sign_remove_collateral_intent_request<S: OstiumSigner + ?Sized>(
  signer: &S,
  chain_id: ChainId,
  intent: RemoveCollateralIntent,
  now_sec: TimestampSec,
) -> Result<OrderIntentRequest, SigningError> {
  let req = OstiumSignRequest::for_remove_collateral_intent(chain_id, intent.clone(), now_sec)?;
  let sig = sign_intent_checked(signer, &req)?;
  Ok(OrderIntentRequest::remove_collateral(chain_id, intent, sig))
}
