// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use core::time::Duration;
use std::string::ToString;

use ostiumcurl_types::ChainId;

use crate::{
  AuthRequirement, ClockOffsetTracker, EndpointHost, EndpointUrlField, HttpMethod,
  OstiumRateLimitHeaders, RateLimitBucket, VERSION,
};

#[test]
fn network_hosts_rate_limit_headers_and_core_types() {
  assert!(!VERSION.is_empty());

  assert_eq!(EndpointHost::BuilderRest.as_str(), "builder_rest");
  assert_eq!(EndpointHost::BuilderWs.as_str(), "builder_ws");
  assert_eq!(EndpointHost::LegacyMetadata.as_str(), "legacy_metadata");
  assert_eq!(EndpointHost::BuilderRest.to_string(), "builder_rest");
  assert!(!EndpointHost::BuilderRest.is_websocket());
  assert!(EndpointHost::BuilderWs.is_websocket());
  assert!(!EndpointHost::LegacyMetadata.is_websocket());

  assert_eq!(
    EndpointHost::BuilderRest.default_url(ChainId::ArbitrumOne),
    "https://builder.prod.bedrock.ostium.io"
  );
  assert_eq!(
    EndpointHost::BuilderRest.default_url(ChainId::ArbitrumSepolia),
    "https://builder.stage.bedrock.ostium.io"
  );
  assert_eq!(
    EndpointHost::BuilderWs.default_url(ChainId::ArbitrumOne),
    "wss://builder.prod.bedrock.ostium.io/v1/prices/stream"
  );
  assert_eq!(
    EndpointHost::BuilderWs.default_url(ChainId::ArbitrumSepolia),
    "wss://builder.stage.bedrock.ostium.io/v1/prices/stream"
  );
  assert_eq!(
    EndpointHost::LegacyMetadata.default_url(ChainId::ArbitrumOne),
    "https://metadata-backend.ostium.io"
  );

  assert_eq!(EndpointUrlField::BuilderRest.as_str(), "builder_rest_url");
  assert_eq!(EndpointUrlField::BuilderWs.to_string(), "builder_ws_url");
  assert_eq!(
    EndpointUrlField::LegacyMetadata.as_str(),
    "legacy_metadata_url"
  );

  assert_eq!(RateLimitBucket::GeneralRest.as_str(), "general_rest");
  assert_eq!(RateLimitBucket::Onboard.to_string(), "onboard");
  assert_eq!(RateLimitBucket::WsControl.as_str(), "ws_control");

  assert!(AuthRequirement::Public.is_public());
  assert!(AuthRequirement::Eip712Signed.is_eip712_signed());
  assert_eq!(AuthRequirement::Eip712Signed.as_str(), "eip712-signed");
  assert_eq!(HttpMethod::Post.as_str(), "POST");

  let parsed = OstiumRateLimitHeaders::parse([
    ("Content-Type", "application/json"),
    ("X-RateLimit-Limit", " 120 "),
    ("x-ratelimit-remaining", "42"),
    ("X-RATELIMIT-RESET", "60"),
    ("Retry-After", "5"),
  ]);
  assert_eq!(parsed.ratelimit_limit(), Some(120));
  assert_eq!(parsed.ratelimit_remaining(), Some(42));
  assert_eq!(parsed.ratelimit_reset_secs(), Some(60));
  assert_eq!(parsed.retry_after(), Some(Duration::from_secs(5)));

  let mut clock = ClockOffsetTracker::new();
  assert_eq!(clock.adjust_from_server_time_ms(1_000, 1_150), 150);
  assert_eq!(clock.offset_ms(), 150);
  assert_eq!(clock.adjusted_timestamp_ms(2_000), 2_150);
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::{str::FromStr, time::Duration};
  use std::string::ToString;

  use ostiumcurl_types::{
    Bps4, ChainId, EvmAddress, EvmSignature65, HexBytes, Leverage2, PairId, PairSymbol, Price18,
    ThinVec, TimestampSec, TradeId, TradeSlotIndex, Uint256, UsdcAmount6, Utf8Bytes,
    contracts::OSTIUM_DELEGATION_TYPEHASH,
    rest::orders::{CloseIntent, OpenIntent, RemoveCollateralIntent},
    ws::WsPriceStreamQuery,
  };

  use crate::{
    AuthRequirement, DelegationSignMessage, Eip712Domain, Eip712PrimaryType, EncodeError,
    EncodedBody, EncodedRequest, EndpointHost, EndpointOptions, EndpointUrlField, Endpoints,
    HttpMethod, OstiumRateLimitHeaders, OstiumSignRequest, OstiumSigner, PermitSignMessage,
    RateLimitBucket, RateLimitTracker, SigningError, parse_request_id, sign_close_intent_request,
    sign_delegation_payload, sign_open_intent_request, sign_permit_payload,
    sign_remove_collateral_intent_request,
  };

  struct MockEoaSigner {
    addr: EvmAddress,
    sig: EvmSignature65,
  }

  impl OstiumSigner for MockEoaSigner {
    fn signer_address(&self) -> EvmAddress {
      self.addr
    }

    fn sign_eoa(&self, _request: &OstiumSignRequest) -> Result<EvmSignature65, SigningError> {
      Ok(self.sig)
    }
  }

  struct MockContractWalletSigner {
    addr: EvmAddress,
    eoa_sig: EvmSignature65,
    erc1271_sig: &'static str,
  }

  impl OstiumSigner for MockContractWalletSigner {
    fn signer_address(&self) -> EvmAddress {
      self.addr
    }

    fn sign_eoa(&self, _request: &OstiumSignRequest) -> Result<EvmSignature65, SigningError> {
      Ok(self.eoa_sig)
    }

    fn sign_intent(&self, _request: &OstiumSignRequest) -> Result<HexBytes, SigningError> {
      Ok(HexBytes::from_static(self.erc1271_sig))
    }
  }

  fn sample_trader() -> EvmAddress {
    EvmAddress::from_hex("0x98279066957A9eAF627D33983409A548CF3e2207").unwrap()
  }

  fn sample_open_intent(deadline: TimestampSec) -> OpenIntent {
    OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      sample_trader(),
      Leverage2::new(1000),
      PairId::new(0),
      true,
      false,
      sample_trader(),
      25,
      Uint256::from_u64(100),
      Uint256::from_u64(42),
      deadline,
    )
  }

  #[test]
  fn endpoints_validation_overrides_and_ws_query() {
    let mainnet = Endpoints::mainnet();
    assert_eq!(mainnet, Endpoints::default());
    assert_eq!(mainnet.chain_id(), ChainId::ArbitrumOne);
    assert_eq!(
      mainnet.base_url_for(EndpointHost::BuilderRest),
      "https://builder.prod.bedrock.ostium.io"
    );
    assert_eq!(
      mainnet.resolve_url(EndpointHost::BuilderRest, "/v1/status"),
      "https://builder.prod.bedrock.ostium.io/v1/status"
    );
    assert_eq!(
      mainnet.resolve_url(EndpointHost::LegacyMetadata, "/PricePublish/latest-prices"),
      "https://metadata-backend.ostium.io/PricePublish/latest-prices"
    );
    assert_eq!(
      mainnet.ws_price_stream_url(&WsPriceStreamQuery::all()),
      "wss://builder.prod.bedrock.ostium.io/v1/prices/stream"
    );
    let filtered = WsPriceStreamQuery::new(ThinVec::from_slice(&[
      PairSymbol::from_static("BTC-USD"),
      PairSymbol::from_static("EUR-USD"),
    ]));
    assert_eq!(
      mainnet.ws_price_stream_url(&filtered),
      "wss://builder.prod.bedrock.ostium.io/v1/prices/stream?pairs=BTC-USD,EUR-USD"
    );

    let testnet = Endpoints::testnet();
    assert_eq!(testnet.chain_id(), ChainId::ArbitrumSepolia);
    assert_eq!(
      testnet.base_url_for(EndpointHost::BuilderRest),
      "https://builder.stage.bedrock.ostium.io"
    );
    assert_eq!(
      testnet.ws_price_stream_url(&WsPriceStreamQuery::all()),
      "wss://builder.stage.bedrock.ostium.io/v1/prices/stream"
    );

    let custom = EndpointOptions::official(ChainId::ArbitrumSepolia)
      .with_builder_rest_url("https://custom.ostium.internal/")
      .with_builder_ws_url("wss://custom.ostium.internal/v1/prices/stream")
      .with_legacy_metadata_url("https://legacy.ostium.internal")
      .resolve()
      .unwrap();
    assert_eq!(
      custom.base_url_for(EndpointHost::BuilderRest),
      "https://custom.ostium.internal"
    );
    assert_eq!(
      custom.base_url_for(EndpointHost::LegacyMetadata),
      "https://legacy.ostium.internal"
    );

    let bad_rest = EndpointOptions::default()
      .with_builder_rest_url("ftp://builder.prod.bedrock.ostium.io")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_rest.field(), EndpointUrlField::BuilderRest);

    let bad_ws = EndpointOptions::default()
      .with_builder_ws_url("https://builder.prod.bedrock.ostium.io/v1/prices/stream")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_ws.field(), EndpointUrlField::BuilderWs);

    let bad_legacy = EndpointOptions::default()
      .with_legacy_metadata_url("https://metadata-backend.ostium.io?foo=1")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_legacy.field(), EndpointUrlField::LegacyMetadata);
  }

  #[test]
  fn rate_limit_buckets_headers_and_request_id() {
    assert_eq!(
      parse_request_id([
        ("Content-Type", "application/json"),
        ("X-Request-Id", " req-42 ")
      ]),
      Some(Utf8Bytes::from_static("req-42"))
    );
    assert_eq!(parse_request_id([("x-request-id", "   ")]), None);

    let mut tracker = RateLimitTracker::default();
    assert_eq!(tracker.remaining(RateLimitBucket::GeneralRest, 0), 120);
    assert_eq!(tracker.remaining(RateLimitBucket::Onboard, 0), 10);
    assert_eq!(tracker.remaining(RateLimitBucket::WsControl, 0), 120);

    // Exhaust Onboard burst (10 req / 10 s) without impacting GeneralRest.
    for _ in 0..10 {
      assert!(
        tracker
          .try_acquire(RateLimitBucket::Onboard, 1_000, 1)
          .is_ok()
      );
    }
    assert!(
      tracker
        .try_acquire(RateLimitBucket::Onboard, 1_000, 1)
        .is_err()
    );
    assert!(
      tracker
        .try_acquire(RateLimitBucket::GeneralRest, 1_000, 1)
        .is_ok()
    );
    assert!(
      tracker
        .try_acquire(RateLimitBucket::Onboard, 11_000, 1)
        .is_ok()
    );

    // Reconcile server headers: dynamic limit + retry-after backoff.
    let headers = OstiumRateLimitHeaders::parse([
      ("x-ratelimit-limit", "60"),
      ("x-ratelimit-remaining", "0"),
      ("x-ratelimit-reset", "15"),
      ("retry-after", "5"),
    ]);
    tracker.sync_from_headers(RateLimitBucket::GeneralRest, 2_000, &headers);
    assert_eq!(
      tracker
        .bucket(RateLimitBucket::GeneralRest)
        .config()
        .max_weight(),
      60
    );
    let wait = tracker
      .try_acquire(RateLimitBucket::GeneralRest, 2_000, 1)
      .unwrap_err();
    assert!(wait >= Duration::from_secs(5));
  }

  #[test]
  fn auth_eip712_domains_guards_and_signers() {
    assert_eq!(
      Eip712PrimaryType::OstiumDelegation.known_typehash(),
      Some(OSTIUM_DELEGATION_TYPEHASH)
    );
    assert!(Eip712PrimaryType::OstiumDelegation.requires_eoa_signature());
    assert!(!Eip712PrimaryType::OpenIntent.requires_eoa_signature());
    assert_eq!(Eip712PrimaryType::Permit.to_string(), "Permit");
    assert!(
      Eip712PrimaryType::OpenIntent
        .type_string()
        .contains("uint256 slippageP")
    );
    assert!(
      Eip712PrimaryType::CloseIntent
        .type_string()
        .contains("uint32 slippageP")
    );
    assert_eq!(
      Eip712PrimaryType::RemoveCollateralIntent.known_typehash(),
      None
    );

    let trading_domain = Eip712Domain::ostium_trading(ChainId::ArbitrumOne);
    assert_eq!(trading_domain.name(), "Ostium");
    assert_eq!(trading_domain.version(), "1");
    assert_eq!(
      trading_domain.verifying_contract(),
      ChainId::ArbitrumOne.trading_contract()
    );

    let atomic_domain = Eip712Domain::ostium_atomic_trading(ChainId::ArbitrumSepolia);
    assert_eq!(atomic_domain.name(), "OstiumAtomicTrading");
    assert_eq!(
      atomic_domain.verifying_contract(),
      ChainId::ArbitrumSepolia.atomic_trading_contract()
    );

    let permit_domain = Eip712Domain::usdc_permit(ChainId::ArbitrumOne, "USD Coin", "2").unwrap();
    assert_eq!(
      permit_domain.verifying_contract(),
      ChainId::ArbitrumOne.usdc_contract()
    );
    assert_eq!(
      Eip712Domain::usdc_permit(ChainId::ArbitrumSepolia, "USD Coin", "2").unwrap_err(),
      SigningError::PermitUnsupportedOnChain(ChainId::ArbitrumSepolia)
    );
    assert!(
      Eip712Domain::usdc_permit(ChainId::ArbitrumOne, "", "2")
        .unwrap_err()
        .is_invalid_parameter()
    );

    let trader = sample_trader();
    let eoa = MockEoaSigner {
      addr: trader,
      sig: EvmSignature65::from_rsv([0x11; 32], [0x22; 32], 27),
    };
    assert_eq!(eoa.signer_address(), trader);

    // Delegation delegate mismatch guard.
    let bad_deleg = DelegationSignMessage::new(
      trader,
      ChainId::ArbitrumOne.trading_contract(),
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
    );
    assert!(matches!(
      OstiumSignRequest::for_builder_delegation(ChainId::ArbitrumOne, bad_deleg),
      Err(SigningError::DelegateMismatch { .. })
    ));

    let good_deleg = DelegationSignMessage::new(
      trader,
      ChainId::ArbitrumOne.atomic_trading_contract(),
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
    );
    let signed_deleg = sign_delegation_payload(&eoa, ChainId::ArbitrumOne, good_deleg).unwrap();
    assert_eq!(
      signed_deleg.delegate(),
      ChainId::ArbitrumOne.atomic_trading_contract()
    );
    assert_eq!(signed_deleg.signature(), eoa.sig);

    // Permit spender guard (must be OstiumTradingStorage, NOT OstiumTrading).
    let bad_permit = PermitSignMessage::new(
      trader,
      ChainId::ArbitrumOne.trading_contract(),
      Uint256::MAX,
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
    );
    assert!(matches!(
      OstiumSignRequest::for_usdc_permit(ChainId::ArbitrumOne, "USD Coin", "2", bad_permit),
      Err(SigningError::SpenderMismatch { .. })
    ));

    let good_permit = PermitSignMessage::new(
      trader,
      ChainId::ArbitrumOne.trading_storage_contract(),
      Uint256::MAX,
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
    );
    let signed_permit =
      sign_permit_payload(&eoa, ChainId::ArbitrumOne, "USD Coin", "2", good_permit).unwrap();
    assert_eq!(signed_permit.value(), Uint256::MAX);
    assert_eq!(signed_permit.signature().byte_len(), Some(65));

    // Deadline window guard: must satisfy now < deadline <= now + 60.
    let now = TimestampSec::new(1_797_304_000);
    assert_eq!(
      OstiumSignRequest::for_open_intent(ChainId::ArbitrumOne, sample_open_intent(now), now)
        .unwrap_err(),
      SigningError::DeadlineWindowExceeded
    );
    assert_eq!(
      OstiumSignRequest::for_open_intent(
        ChainId::ArbitrumOne,
        sample_open_intent(TimestampSec::new(now.as_secs() + 61)),
        now,
      )
      .unwrap_err(),
      SigningError::DeadlineWindowExceeded
    );

    // Builder zero-address with non-zero builder_fee rejected.
    let bad_builder = OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      trader,
      Leverage2::new(1000),
      PairId::new(0),
      true,
      false,
      EvmAddress::ZERO,
      10,
      Uint256::from_u64(100),
      Uint256::from_u64(42),
      TimestampSec::new(now.as_secs() + 30),
    );
    assert!(
      OstiumSignRequest::for_open_intent(ChainId::ArbitrumOne, bad_builder, now)
        .unwrap_err()
        .is_invalid_parameter()
    );

    // Valid open, close, and removeCollateral signing including ERC-1271 variable-length bytes.
    let scw = MockContractWalletSigner {
      addr: trader,
      eoa_sig: eoa.sig,
      erc1271_sig: "0x3045022100abcdef",
    };
    let open_req = sign_open_intent_request(
      &scw,
      ChainId::ArbitrumOne,
      sample_open_intent(TimestampSec::new(now.as_secs() + 60)),
      now,
    )
    .unwrap();
    assert_eq!(open_req.signature().as_str(), "0x3045022100abcdef");

    let close_intent = CloseIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      Bps4::FULL,
      Price18::from_str("79547890000000000000000").unwrap(),
      100,
      Uint256::from_u64(43),
      TimestampSec::new(now.as_secs() + 30),
    );
    let close_req =
      sign_close_intent_request(&eoa, ChainId::ArbitrumOne, close_intent, now).unwrap();
    assert_eq!(close_req.signature().byte_len(), Some(65));

    let rm_intent = RemoveCollateralIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      UsdcAmount6::new(2_000_000),
      Uint256::from_u64(44),
      TimestampSec::new(now.as_secs() + 30),
    );
    let rm_req =
      sign_remove_collateral_intent_request(&eoa, ChainId::ArbitrumSepolia, rm_intent, now)
        .unwrap();
    assert_eq!(rm_req.chain_id(), ChainId::ArbitrumSepolia);
  }

  #[test]
  fn encoded_request_host_pinning() {
    let pinned = EncodedRequest::new(
      EndpointHost::BuilderRest,
      Some(ChainId::ArbitrumOne),
      HttpMethod::Post,
      Utf8Bytes::from_static("/v1/orders"),
      EncodedBody::Empty,
      AuthRequirement::Eip712Signed,
      RateLimitBucket::GeneralRest,
      1,
      false,
    );
    assert!(pinned.requires_eip712_signature());
    assert_eq!(
      pinned.resolve_url(&Endpoints::mainnet()).unwrap(),
      "https://builder.prod.bedrock.ostium.io/v1/orders"
    );
    assert_eq!(
      pinned.resolve_url(&Endpoints::testnet()).unwrap_err(),
      EncodeError::HostChainMismatch {
        expected: ChainId::ArbitrumSepolia,
        actual: ChainId::ArbitrumOne,
      }
    );

    let unpinned = EncodedRequest::new(
      EndpointHost::BuilderRest,
      None,
      HttpMethod::Get,
      Utf8Bytes::from_static("/v1/pairs?chainId=421614"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    );
    assert!(!unpinned.requires_eip712_signature());
    assert_eq!(
      unpinned.resolve_url(&Endpoints::mainnet()).unwrap(),
      "https://builder.prod.bedrock.ostium.io/v1/pairs?chainId=421614"
    );
  }

  #[test]
  fn auth_endpoints_and_rate_limit_edge_cases() {
    // Endpoints default resolution via EndpointOptions & BuilderWs lookup.
    let resolved = EndpointOptions::official(ChainId::ArbitrumOne)
      .resolve()
      .unwrap();
    assert_eq!(resolved, Endpoints::mainnet());
    assert_eq!(
      resolved.base_url_for(EndpointHost::BuilderWs),
      "wss://builder.prod.bedrock.ostium.io/v1/prices/stream"
    );

    // Eip712PrimaryType::type_string & OstiumSignRequest::primary_type for all 5 payloads.
    assert!(
      Eip712PrimaryType::OstiumDelegation
        .type_string()
        .starts_with("OstiumDelegation(")
    );
    assert!(
      Eip712PrimaryType::Permit
        .type_string()
        .starts_with("Permit(")
    );
    assert!(
      Eip712PrimaryType::RemoveCollateralIntent
        .type_string()
        .starts_with("RemoveCollateralIntent(")
    );

    let trader = sample_trader();
    let now = TimestampSec::new(1_797_304_000);
    let deadline = TimestampSec::new(now.as_secs() + 30);

    let deleg_req = OstiumSignRequest::for_builder_delegation(
      ChainId::ArbitrumOne,
      DelegationSignMessage::new(
        trader,
        ChainId::ArbitrumOne.atomic_trading_contract(),
        Uint256::ZERO,
        deadline,
      ),
    )
    .unwrap();
    assert_eq!(
      deleg_req.primary_type(),
      Eip712PrimaryType::OstiumDelegation
    );

    let permit_req = OstiumSignRequest::for_usdc_permit(
      ChainId::ArbitrumOne,
      "USD Coin",
      "2",
      PermitSignMessage::new(
        trader,
        ChainId::ArbitrumOne.trading_storage_contract(),
        Uint256::MAX,
        Uint256::ZERO,
        deadline,
      ),
    )
    .unwrap();
    assert_eq!(permit_req.primary_type(), Eip712PrimaryType::Permit);

    let open_req =
      OstiumSignRequest::for_open_intent(ChainId::ArbitrumOne, sample_open_intent(deadline), now)
        .unwrap();
    assert_eq!(open_req.primary_type(), Eip712PrimaryType::OpenIntent);

    let close_req = OstiumSignRequest::for_close_intent(
      ChainId::ArbitrumOne,
      CloseIntent::new(
        trader,
        PairId::new(0),
        TradeSlotIndex::new(1),
        TradeId::from_static("151066"),
        Bps4::FULL,
        Price18::from_str("79547890000000000000000").unwrap(),
        100,
        Uint256::from_u64(43),
        deadline,
      ),
      now,
    )
    .unwrap();
    assert_eq!(close_req.primary_type(), Eip712PrimaryType::CloseIntent);

    let rm_req = OstiumSignRequest::for_remove_collateral_intent(
      ChainId::ArbitrumOne,
      RemoveCollateralIntent::new(
        trader,
        PairId::new(0),
        TradeSlotIndex::new(1),
        TradeId::from_static("151066"),
        UsdcAmount6::new(2_000_000),
        Uint256::from_u64(44),
        deadline,
      ),
      now,
    )
    .unwrap();
    assert_eq!(
      rm_req.primary_type(),
      Eip712PrimaryType::RemoveCollateralIntent
    );

    // RateLimitBudget used/can_acquire/retry_after, empty & zero-limit headers, all buckets.
    let mut tracker = RateLimitTracker::default();
    assert_eq!(
      tracker
        .bucket(RateLimitBucket::Onboard)
        .config()
        .max_weight(),
      10
    );
    assert_eq!(
      tracker
        .bucket(RateLimitBucket::WsControl)
        .config()
        .max_weight(),
      120
    );
    let onboard = tracker.bucket_mut(RateLimitBucket::Onboard);
    assert_eq!(onboard.used(0), 0);
    assert!(onboard.can_acquire(0, 1));
    assert_eq!(onboard.retry_after(0, 1), None);
    onboard.sync_from_headers(0, &OstiumRateLimitHeaders::default());
    onboard.sync_from_headers(
      0,
      &OstiumRateLimitHeaders::parse([("x-ratelimit-limit", "0")]),
    );
    assert_eq!(onboard.config().max_weight(), 10);
    for _ in 0..10 {
      onboard.try_acquire(1_000, 1).unwrap();
    }
    assert_eq!(onboard.used(1_000), 10);
    assert!(!onboard.can_acquire(1_000, 1));
    assert!(onboard.retry_after(1_000, 1).is_some());
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use core::str::FromStr;
  use std::string::ToString;

  use ostiumcurl_types::{
    AssetGroup, Bps4, ChainId, Decimal, EvmAddress, EvmSignature65, HexBytes, Leverage2,
    OhlcResolution, OrderAction, PairId, PairSymbol, Price18, RestingLimitType, TimestampMs,
    TimestampSec, TradeId, TradeSlotIndex, Uint256, UsdcAmount6, Utf8Bytes, WsAckFor, WsErrorCode,
    rest::{
      ohlc::OhlcRequest,
      orders::{
        CloseIntent, DelegationPayload, OnboardRequest, OpenIntent, OrderIntentRequest,
        PermitPayload, RemoveCollateralIntent,
      },
      prices::PricesResponse,
      subgraph::SubgraphRequest,
    },
  };
  use serde::Deserialize;

  use crate::{
    AuthRequirement, DecodeError, EncodeError, EndpointHost, Endpoints, HttpMethod, HttpOperation,
    JsonCodec, RateLimitBucket, SequenceGap, SerdeJson, WsOutbound, WsPriceEvent, WsPriceSession,
    WsPriceSessionConfig, WsProtocolError,
    http::{
      decode_ostium_error,
      market::{
        GetDepthLadder, GetDepthQuote, GetLegacyLatestPrice, GetLegacyLatestPrices, GetMarketHours,
        GetPairPrice, GetPairs, GetPrices, GetStatus, PostOhlc,
      },
      orders::{PostOnboard, PostOrderIntent},
      portfolio::{GetLimits, GetOrders, GetTrades, PostSubgraphQuery},
    },
  };

  fn sample_trader() -> EvmAddress {
    EvmAddress::from_hex("0x98279066957A9eAF627D33983409A548CF3e2207").unwrap()
  }

  #[test]
  fn market_and_legacy_rest_operations() {
    let codec = SerdeJson;
    let endpoints = Endpoints::mainnet();

    // GET /v1/status
    let req = GetStatus::new().encode(&codec).unwrap();
    assert_eq!(req.method(), HttpMethod::Get);
    assert_eq!(req.path_and_query(), "/v1/status");
    assert_eq!(req.bucket(), RateLimitBucket::GeneralRest);
    assert!(req.idempotent());
    let status = GetStatus
      .decode(
        200,
        br#"{"status":"ok","prices":{"pairs":89,"stale":false,"lastTickAt":1797304371163},"time":1797304371569}"#,
        &codec,
      )
      .unwrap();
    assert!(status.is_healthy());
    assert_eq!(status.prices().pairs(), 89);

    // GET /v1/pairs + pagination bounds validation
    let pairs_req = GetPairs::new()
      .with_chain_id(ChainId::ArbitrumOne)
      .with_first(100)
      .with_skip(0)
      .encode(&codec)
      .unwrap();
    assert_eq!(
      pairs_req.path_and_query(),
      "/v1/pairs?chainId=42161&first=100&skip=0"
    );
    assert!(
      GetPairs::new()
        .with_first(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetPairs::new()
        .with_first(1_001)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetPairs::new()
        .with_skip(5_001)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let pairs_resp = GetPairs::new()
      .decode(
        200,
        br#"{
          "chainId": 42161,
          "first": 100,
          "skip": 0,
          "count": 1,
          "pairs": [{
            "id": "0",
            "from": "BTC",
            "to": "USD",
            "symbol": "BTC-USD",
            "feed": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "group": {"id": "0", "name": "crypto"},
            "maxLeverage": 100,
            "minLeverage": 1,
            "lastTradePrice": 45259.59327,
            "longOIInUnits": 0.8246,
            "shortOIInUnits": 0.2338,
            "maxOIInUsd": 150000,
            "volumeInUsd": 8498561822.72,
            "totalOpenTrades": "92",
            "totalOpenLimitOrders": "-8835",
            "usageFeeP": "0",
            "utilizationThresholdP": "0",
            "curRollover": "1304325159",
            "lastFundingRate": "-125000",
            "lastFundingTime": "1797303815",
            "lastRolloverTime": "1797303815"
          }]
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(pairs_resp.pairs()[0].group().name(), &AssetGroup::Crypto);
    assert_eq!(pairs_resp.pairs()[0].total_open_limit_orders().get(), -8835);

    // GET /v1/market-hours
    let mh_req = GetMarketHours::new().encode(&codec).unwrap();
    assert_eq!(mh_req.path_and_query(), "/v1/market-hours");
    let mh = GetMarketHours
      .decode(
        200,
        br#"{
          "schedules": {"1": {"id": 1, "alwaysOpen": true}},
          "markets": {"BTCUSD": 1},
          "lastUpdated": "2026-12-15T03:12:25.006Z"
        }"#,
        &codec,
      )
      .unwrap();
    assert!(
      mh.schedule_for_pair(&PairSymbol::from_static("BTC-USD"))
        .unwrap()
        .is_always_open()
    );

    // GET /v1/prices & GET /v1/prices/{pair}
    assert_eq!(
      GetPrices::new().encode(&codec).unwrap().path_and_query(),
      "/v1/prices"
    );
    let prices = GetPrices
      .decode(
        200,
        br#"{
          "prices": [{
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 45357.25,
            "mid": 45376.42,
            "ask": 45395.45,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1797304377,
            "schedule": {"id": 1, "alwaysOpen": true}
          }],
          "stale": false,
          "generatedAt": 1797304377999
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(prices.prices().len(), 1);

    let pair_op = GetPairPrice::new(PairSymbol::from_static("BTC-USD"));
    assert_eq!(
      pair_op.encode(&codec).unwrap().path_and_query(),
      "/v1/prices/BTC-USD"
    );
    assert!(
      GetPairPrice::new(PairSymbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let single = pair_op
      .decode(
        200,
        br#"{"price":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":45325.6,"mid":45344.9,"ask":45364.0,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1797304485},"stale":false,"generatedAt":1797304485717}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(single.price().pair(), &PairSymbol::from_static("BTC-USD"));

    // POST /v1/ohlc
    let ohlc_op = PostOhlc::from(OhlcRequest::new(
      PairSymbol::from_static("BTC-USD"),
      TimestampSec::new(1_733_961_600),
      TimestampSec::new(1_734_048_000),
      OhlcResolution::Min60,
    ));
    let ohlc_req = ohlc_op.encode(&codec).unwrap();
    assert_eq!(ohlc_req.method(), HttpMethod::Post);
    assert_eq!(ohlc_req.path_and_query(), "/v1/ohlc");
    assert!(ohlc_req.body().is_json());
    assert!(
      PostOhlc::new(OhlcRequest::new(
        PairSymbol::from_static("BTC-USD"),
        TimestampSec::new(200),
        TimestampSec::new(100),
        OhlcResolution::Min60,
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    let ohlc = ohlc_op
      .decode(
        200,
        br#"{"from":"BTC","to":"USD","data":[{"from":"BTC","to":"USD","open":101191.11,"high":101267.5,"low":100641.25,"close":100826.36,"time":1733961600000}],"lastRequestTimestamp":null,"cutoffTimestamps":[]}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(ohlc.data()[0].time(), TimestampMs::new(1_733_961_600_000));

    // GET /v1/depth/{pair}/quote & GET /v1/depth/{pair}
    let quote_op = GetDepthQuote::new(
      PairSymbol::from_static("BTC-USD"),
      Decimal::from(10_000_u32),
    );
    assert_eq!(
      quote_op.encode(&codec).unwrap().path_and_query(),
      "/v1/depth/BTC-USD/quote?sizeUsd=10000"
    );
    assert!(
      GetDepthQuote::new(PairSymbol::from_static("BTC-USD"), Decimal::ZERO)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let quote = quote_op
      .decode(
        200,
        br#"{"pair":"BTC-USD","sizeUsd":10000,"mid":45371.19,"bid":{"price":45352.0,"impactBps":4.23,"availableNotionalUsd":139388.6},"ask":{"price":45390.38,"impactBps":4.23,"availableNotionalUsd":112585.87},"topOfBook":{"bid":45352.45,"ask":45390.6},"priceTimestampMs":1797304380000}"#,
        &codec,
      )
      .unwrap();
    assert!(quote.is_ask_executable());

    let ladder_op = GetDepthLadder::new(PairSymbol::from_static("BTC-USD")).with_steps(20);
    assert_eq!(
      ladder_op.encode(&codec).unwrap().path_and_query(),
      "/v1/depth/BTC-USD?steps=20"
    );
    assert!(
      GetDepthLadder::new(PairSymbol::from_static("BTC-USD"))
        .with_steps(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let ladder = ladder_op
      .decode(
        200,
        br#"{"pair":"BTC-USD","mid":45372.92,"asks":[{"cumSizeUsd":7500,"cumAvgPrice":45391.77,"impactBps":4.15}],"bids":[{"cumSizeUsd":7500,"cumAvgPrice":45354.07,"impactBps":4.15}],"maxNotionalUsd":150000,"availableNotionalUsd":{"bid":139388.23,"ask":112584.45},"openInterest":{"longUsd":37415.55,"shortUsd":10611.77,"capUsd":150000},"topOfBook":{"bid":45354.15,"ask":45391.68},"priceTimestampMs":1797304379000}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(ladder.asks().len(), 1);

    // Legacy metadata backend operations
    let legacy_all = GetLegacyLatestPrices::new().encode(&codec).unwrap();
    assert_eq!(legacy_all.host(), EndpointHost::LegacyMetadata);
    assert_eq!(
      legacy_all.resolve_url(&endpoints).unwrap(),
      "https://metadata-backend.ostium.io/PricePublish/latest-prices"
    );
    let legacy_list = GetLegacyLatestPrices
      .decode(
        200,
        br#"[{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.0736,"mid":1.07375,"ask":1.0738,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381}]"#,
        &codec,
      )
      .unwrap();
    assert_eq!(legacy_list.len(), 1);
    assert_eq!(legacy_list[0].from().as_str(), "EUR");

    let legacy_one_op = GetLegacyLatestPrice::new("EURUSD");
    let legacy_one_req = legacy_one_op.encode(&codec).unwrap();
    assert_eq!(
      legacy_one_req.resolve_url(&endpoints).unwrap(),
      "https://metadata-backend.ostium.io/PricePublish/latest-price?asset=EURUSD"
    );
    assert!(
      GetLegacyLatestPrice::new("")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let legacy_tick = legacy_one_op
      .decode(
        200,
        br#"{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.0736,"mid":1.07375,"ask":1.0738,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(legacy_tick.to().as_str(), "USD");
  }

  #[test]
  fn portfolio_and_subgraph_rest_operations() {
    let codec = SerdeJson;
    let trader = sample_trader();

    let trades_op = GetTrades::new(trader)
      .with_chain_id(ChainId::ArbitrumSepolia)
      .with_first(100)
      .with_skip(0);
    assert_eq!(
      trades_op.encode(&codec).unwrap().path_and_query(),
      "/v1/trades?trader=0x98279066957a9eaf627d33983409a548cf3e2207&chainId=421614&first=100&skip=0"
    );
    let trades = trades_op
      .decode(
        200,
        br#"{
          "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
          "chainId": 421614,
          "first": 100,
          "skip": 0,
          "count": 1,
          "trades": [{
            "id": "151146",
            "tradeID": "151146",
            "tradeType": "Market",
            "index": "3",
            "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
            "isBuy": true,
            "isOpen": true,
            "isDayTrade": false,
            "openPrice": 77498.43,
            "stopLossPrice": 0,
            "takeProfitPrice": 147247.02,
            "collateral": 49.2,
            "notionalInUsd": 492,
            "notionalInUnits": 0.0063,
            "leverage": 10,
            "openingFee": 0.8,
            "builder": "0x0000000000000000000000000000000000000000",
            "builderFee": 0,
            "closeInitiated": "0",
            "timestamp": "1787942238",
            "pair": {"id": "0", "from": "BTC", "to": "USD"}
          }]
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(trades.trades()[0].index(), TradeSlotIndex::new(3));

    let limits_op = GetLimits::new(trader).with_chain_id(ChainId::ArbitrumOne);
    assert_eq!(
      limits_op.encode(&codec).unwrap().path_and_query(),
      "/v1/limits?trader=0x98279066957a9eaf627d33983409a548cf3e2207&chainId=42161"
    );
    let limits = limits_op
      .decode(
        200,
        br#"{
          "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
          "chainId": 42161,
          "first": 100,
          "skip": 0,
          "count": 1,
          "limits": [{
            "id": "0x98279066957a9eaf627d33983409a548cf3e2207_2_0",
            "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
            "isActive": true,
            "isBuy": false,
            "isDayTrade": false,
            "limitType": "STOP",
            "openPrice": 1.16064,
            "stopLossPrice": 0,
            "takeProfitPrice": 0,
            "collateral": 302.77,
            "notionalInUsd": 1513.85,
            "notionalInUnits": 1304.3,
            "leverage": 50,
            "orderId": "2189730",
            "initiatedAt": "1788164716",
            "updatedAt": "1788164716",
            "pair": {"id": "2", "from": "EUR", "to": "USD"}
          }]
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(limits.limits()[0].limit_type(), &RestingLimitType::Stop);

    let orders_op = GetOrders::new(trader)
      .with_chain_id(ChainId::ArbitrumSepolia)
      .with_first(2)
      .with_skip(0)
      .with_since(TimestampSec::ZERO)
      .with_order_action(OrderAction::Liquidation)
      .with_is_cancelled(false);
    assert_eq!(
      orders_op.encode(&codec).unwrap().path_and_query(),
      "/v1/orders?trader=0x98279066957a9eaf627d33983409a548cf3e2207&chainId=421614&first=2&skip=0&since=0&orderAction=Liquidation&isCancelled=false"
    );
    let orders = orders_op
      .decode(
        200,
        br#"{
          "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
          "chainId": 421614,
          "first": 2,
          "skip": 0,
          "since": 0,
          "count": 1,
          "orders": [{
            "id": "151106",
            "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
            "tradeID": "150888",
            "orderType": "Limit",
            "orderAction": "Liquidation",
            "cancelReason": "",
            "isPending": false,
            "isCancelled": false,
            "isBuy": true,
            "price": 4511.41,
            "builder": "",
            "executedAt": "1787933300",
            "executedTx": "0x7557adb054fb04cbb71833ad344bd7f2e2937ea9ab44b53bce21c885a7af1147",
            "pair": {"id": "5", "from": "XAU", "to": "USD"}
          }]
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(orders.orders()[0].order_action(), &OrderAction::Liquidation);

    #[derive(Debug, PartialEq, Deserialize)]
    struct PairCount {
      count: u32,
    }

    let sg_op = PostSubgraphQuery::<PairCount>::new(SubgraphRequest::new("{ pairs { id } }"))
      .with_chain_id(ChainId::ArbitrumOne);
    let sg_req = sg_op.encode(&codec).unwrap();
    assert_eq!(sg_req.method(), HttpMethod::Post);
    assert_eq!(sg_req.path_and_query(), "/v1/subgraph/gn?chainId=42161");
    assert!(
      PostSubgraphQuery::<PairCount>::new(SubgraphRequest::new("   "))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let sg_resp = sg_op
      .decode(200, br#"{"data":{"count":83}}"#, &codec)
      .unwrap();
    assert!(!sg_resp.has_errors());
    assert_eq!(sg_resp.data(), Some(&PairCount { count: 83 }));
  }

  #[test]
  fn host_pinned_onboard_and_order_intent_operations() {
    let codec = SerdeJson;
    let trader = sample_trader();
    let sig65 = EvmSignature65::from_rsv([0x12; 32], [0x34; 32], 27);

    // Reject empty onboard action.
    assert!(
      PostOnboard::new(OnboardRequest::new(ChainId::ArbitrumOne, trader))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    // Reject wrong delegate address.
    let wrong_delegate = DelegationPayload::new(
      ChainId::ArbitrumOne.trading_contract(),
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
      sig65,
    );
    assert!(
      PostOnboard::new(
        OnboardRequest::new(ChainId::ArbitrumOne, trader).with_delegation(wrong_delegate)
      )
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );

    // Reject ERC-2612 USDC permit on Arbitrum Sepolia.
    let permit = PermitPayload::new(
      Uint256::MAX,
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
      HexBytes::from_static("0xabcd"),
    );
    assert_eq!(
      PostOnboard::new(
        OnboardRequest::new(ChainId::ArbitrumSepolia, trader).with_permit(permit.clone())
      )
      .encode(&codec)
      .unwrap_err(),
      EncodeError::PermitUnsupportedOnChain(ChainId::ArbitrumSepolia)
    );

    // Valid mainnet onboard is host-pinned to ArbitrumOne.
    let good_deleg = DelegationPayload::new(
      ChainId::ArbitrumOne.atomic_trading_contract(),
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
      sig65,
    );
    let onboard_op = PostOnboard::from(
      OnboardRequest::new(ChainId::ArbitrumOne, trader)
        .with_delegation(good_deleg)
        .with_permit(permit),
    );
    let onboard_req = onboard_op.encode(&codec).unwrap();
    assert_eq!(onboard_req.path_and_query(), "/v1/onboard");
    assert_eq!(onboard_req.auth(), AuthRequirement::Eip712Signed);
    assert_eq!(onboard_req.bucket(), RateLimitBucket::Onboard);
    assert!(!onboard_req.idempotent());
    assert_eq!(
      onboard_req.resolve_url(&Endpoints::mainnet()).unwrap(),
      "https://builder.prod.bedrock.ostium.io/v1/onboard"
    );
    assert_eq!(
      onboard_req.resolve_url(&Endpoints::testnet()).unwrap_err(),
      EncodeError::HostChainMismatch {
        expected: ChainId::ArbitrumSepolia,
        actual: ChainId::ArbitrumOne,
      }
    );
    let onboard_resp = onboard_op
      .decode(
        200,
        br#"{
          "status": "confirmed",
          "userOpHash": "0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7",
          "transactionHash": "0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279",
          "state": {
            "onboarded": true,
            "missing": [],
            "delegate": "0x5eB3960C3fd3274cD81fE5972e0de01084bDa325",
            "allowance": "115792089237316195423570985008687907853269984665640564039457584007913129639935"
          }
        }"#,
        &codec,
      )
      .unwrap();
    assert!(onboard_resp.is_confirmed());

    // POST /v1/orders bounds, signature validation, host-pinning, filled & reverted responses.
    let open = OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      trader,
      Leverage2::new(1000),
      PairId::new(0),
      true,
      false,
      EvmAddress::ZERO,
      0,
      Uint256::from_u64(100),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(
      PostOrderIntent::new(OrderIntentRequest::open(
        ChainId::ArbitrumOne,
        open,
        HexBytes::from_static("not-hex"),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_hex()
    );

    let open_op = PostOrderIntent::from(OrderIntentRequest::open(
      ChainId::ArbitrumOne,
      open,
      HexBytes::from(sig65),
    ));
    let open_req = open_op.encode(&codec).unwrap();
    assert_eq!(open_req.path_and_query(), "/v1/orders");
    assert_eq!(open_req.pinned_chain(), Some(ChainId::ArbitrumOne));
    assert!(!open_req.idempotent());
    assert!(open_req.resolve_url(&Endpoints::testnet()).is_err());

    let filled = open_op
      .decode(
        200,
        br#"{
          "status": "filled",
          "userOpHash": "0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7",
          "transactionHash": "0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279",
          "execution": {
            "tradeId": "150885",
            "tradeIndex": 0,
            "fillPrice": "79680.281023459830864072",
            "collateral": "98.9",
            "tradeNotional": "0.01241210481811446"
          }
        }"#,
        &codec,
      )
      .unwrap();
    assert!(filled.is_filled());

    let reverted = open_op
      .decode(
        200,
        br#"{
          "status": "reverted",
          "userOpHash": "0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7",
          "transactionHash": "0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279",
          "reason": "NotDelegate"
        }"#,
        &codec,
      )
      .unwrap();
    assert!(!reverted.is_filled());
    assert_eq!(reverted.reason(), Some("NotDelegate"));

    // CloseIntent & RemoveCollateralIntent invalid bounds rejected on encode.
    let bad_close = CloseIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      Bps4::ZERO,
      Price18::from_str("79547890000000000000000").unwrap(),
      100,
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(
      PostOrderIntent::new(OrderIntentRequest::close(
        ChainId::ArbitrumOne,
        bad_close,
        HexBytes::from(sig65),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_intent_bounds()
    );

    let bad_rm = RemoveCollateralIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      UsdcAmount6::ZERO,
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(
      PostOrderIntent::new(OrderIntentRequest::remove_collateral(
        ChainId::ArbitrumOne,
        bad_rm,
        HexBytes::from(sig65),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_intent_bounds()
    );
  }

  #[test]
  fn dual_shape_error_decoding() {
    let codec = SerdeJson;

    // Standard Framework error with Zod issues & request ID.
    let err = decode_ostium_error(
      400,
      br#"{"error":"Bad Request","message":"Validation failed","issues":[{"code":"invalid_type"}]}"#,
      Some(Utf8Bytes::from_static("req-123")),
      &codec,
    );
    let DecodeError::Api(api) = err else {
      panic!("expected DecodeError::Api");
    };
    assert_eq!(api.status(), 400);
    assert_eq!(api.request_id(), Some("req-123"));
    assert_eq!(api.error(), "Bad Request");
    assert_eq!(api.detail(), "Validation failed");
    assert!(!api.is_rate_limit());
    assert!(!api.is_auth_error());
    assert!(!api.is_stale_prices());

    // 503 stale price feed.
    let DecodeError::Api(stale) = decode_ostium_error(
      503,
      br#"{"error":"Service Unavailable","message":"Price feed is stale","stale":true}"#,
      None,
      &codec,
    ) else {
      panic!("expected stale Api error");
    };
    assert!(stale.is_stale_prices());

    // 429 rate limit & 403 allowlist error.
    let DecodeError::Api(rl) = decode_ostium_error(
      429,
      br#"{"error":"Too Many Requests","message":"Rate limit exceeded"}"#,
      None,
      &codec,
    ) else {
      panic!("expected 429 Api error");
    };
    assert!(rl.is_rate_limit());

    let DecodeError::Api(forbidden) = decode_ostium_error(
      403,
      br#"{"error":"Forbidden","message":"Partner wallet not allowlisted"}"#,
      None,
      &codec,
    ) else {
      panic!("expected 403 Api error");
    };
    assert!(forbidden.is_auth_error());

    // 502 OHLC UpstreamProxy error (omitting "message").
    let DecodeError::Api(proxy) = decode_ostium_error(
      502,
      br#"{"error":"Failed to reach OHLC upstream."}"#,
      None,
      &codec,
    ) else {
      panic!("expected UpstreamProxy Api error");
    };
    assert!(proxy.body().is_upstream_proxy());
    assert_eq!(proxy.detail(), "Failed to reach OHLC upstream.");

    // Unstructured non-JSON HTTP error.
    let raw = decode_ostium_error(502, b"Bad Gateway", None, &codec);
    assert!(raw.is_http_status());
  }

  #[test]
  fn ws_price_session_unfiltered_filtered_dynamic_subscribe_gaps_and_recovery() {
    let codec = SerdeJson;
    let btc = PairSymbol::from_static("BTC-USD");
    let eur = PairSymbol::from_static("EUR-USD");

    // Unfiltered session blocks unsubscribe (server rejects with `no_filter`).
    let mut unfiltered = WsPriceSession::unfiltered(WsPriceSessionConfig::default());
    assert!(unfiltered.is_unfiltered());
    assert_eq!(unfiltered.filtered_pairs(), None);
    assert_eq!(unfiltered.connect_path_and_query(), "/v1/prices/stream");
    unfiltered.on_connected(0);
    assert_eq!(unfiltered.poll_event(), Some(WsPriceEvent::Connected));
    assert!(unfiltered.poll_outbound().is_none());
    assert!(
      !unfiltered
        .subscribe(core::slice::from_ref(&btc), &codec)
        .unwrap()
    );
    assert_eq!(
      unfiltered
        .unsubscribe(core::slice::from_ref(&btc), &codec)
        .unwrap_err(),
      WsProtocolError::UnsubscribeRequiresFilter
    );

    // Filtered session deduplicates pairs and builds `?pairs=` URL.
    let mut session =
      WsPriceSession::filtered(WsPriceSessionConfig::new(), &[btc.clone(), btc.clone()]);
    assert!(!session.is_unfiltered());
    assert_eq!(session.filtered_pairs(), Some(core::slice::from_ref(&btc)));
    assert_eq!(
      session.connect_path_and_query(),
      "/v1/prices/stream?pairs=BTC-USD"
    );

    session.on_connected(1_000);
    assert!(session.is_connected());
    assert_eq!(session.poll_event(), Some(WsPriceEvent::Connected));
    assert!(session.poll_outbound().is_none());

    // Initial snapshot seeds BTC-USD at seq 41.
    session
      .on_text_frame(
        1_010,
        r#"{
          "type": "snapshot",
          "seq": {"BTC-USD": 41},
          "data": [{
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 97421.5,
            "mid": 97422,
            "ask": 97422.5,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000000
          }]
        }"#,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsPriceEvent::Snapshot(_))
    ));
    assert_eq!(session.price_cache().len(), 1);
    assert_eq!(session.price_cache().last_sequence(&btc), Some(41));
    assert!(!session.resync_needed());

    // Contiguous tick seq 42 updates BTC-USD without SequenceGap.
    session
      .on_text_frame(
        1_020,
        r#"{
          "type": "tick",
          "seq": 42,
          "data": {
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 97425.0,
            "mid": 97425.5,
            "ask": 97426.0,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000001
          }
        }"#,
        &codec,
      )
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsPriceEvent::Tick(_))));
    assert!(session.poll_event().is_none());
    assert_eq!(session.price_cache().last_sequence(&btc), Some(42));
    assert_eq!(
      session.price_cache().get(&btc).unwrap().mid(),
      Decimal::from_str_exact("97425.5").unwrap()
    );

    // Dynamic subscribe EUR-USD -> sends control frame, receives ack, first tick seeds baseline
    // without emitting a false SequenceGap.
    assert!(
      session
        .subscribe(core::slice::from_ref(&eur), &codec)
        .unwrap()
    );
    let WsOutbound::SendText(sub_text) = session.poll_outbound().unwrap() else {
      panic!("expected SendText subscribe frame");
    };
    assert_eq!(
      sub_text.as_str(),
      r#"{"type":"subscribe","pairs":["EUR-USD"]}"#
    );

    session
      .on_text_frame(
        1_030,
        r#"{"type":"ack","for":"subscribe","pairCount":2}"#,
        &codec,
      )
      .unwrap();
    let Some(WsPriceEvent::Ack(ack)) = session.poll_event() else {
      panic!("expected Ack event");
    };
    assert_eq!(ack.action(), WsAckFor::Subscribe);
    assert_eq!(ack.pair_count(), Some(2));

    session
      .on_text_frame(
        1_040,
        r#"{
          "type": "tick",
          "seq": 7,
          "data": {
            "feed_id": "0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917",
            "pair": "EUR-USD",
            "from": "EUR",
            "to": "USD",
            "bid": 1.0736,
            "mid": 1.07375,
            "ask": 1.0739,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000002
          }
        }"#,
        &codec,
      )
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsPriceEvent::Tick(_))));
    assert!(session.poll_event().is_none());
    assert_eq!(session.price_cache().last_sequence(&eur), Some(7));
    assert!(!session.resync_needed());

    // Per-pair sequence jump (BTC-USD 42 -> 45) emits SequenceGap + Tick and flags resync_needed.
    session
      .on_text_frame(
        1_050,
        r#"{
          "type": "tick",
          "seq": 45,
          "data": {
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 97430.0,
            "mid": 97430.5,
            "ask": 97431.0,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000003
          }
        }"#,
        &codec,
      )
      .unwrap();
    assert_eq!(
      session.poll_event(),
      Some(WsPriceEvent::SequenceGap {
        pair: btc.clone(),
        gap: SequenceGap::new(43, 45),
      })
    );
    assert!(matches!(session.poll_event(), Some(WsPriceEvent::Tick(_))));
    assert!(session.resync_needed());

    // Server slow-client `gap` frame clears sequences & flags resync_needed; REST recovery clears it.
    session
      .on_text_frame(1_060, r#"{"type":"gap","dropped":17}"#, &codec)
      .unwrap();
    assert_eq!(
      session.poll_event(),
      Some(WsPriceEvent::DroppedTicks { dropped: 17 })
    );
    assert_eq!(session.price_cache().last_sequence(&btc), None);
    assert!(session.resync_needed());

    let rest_snap: PricesResponse = codec
      .decode_slice(
        br#"{
          "prices": [{
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 97440.0,
            "mid": 97440.5,
            "ask": 97441.0,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000005,
            "schedule": {"id": 1, "alwaysOpen": true}
          }],
          "stale": false,
          "generatedAt": 1710000005500
        }"#,
      )
      .unwrap();
    session.apply_rest_snapshot(&rest_snap);
    assert!(!session.resync_needed());
    assert_eq!(
      session.price_cache().get(&btc).unwrap().mid(),
      Decimal::from_str_exact("97440.5").unwrap()
    );

    // Unsubscribe EUR-USD removes it from active filter and queues control frame.
    assert!(
      session
        .unsubscribe(core::slice::from_ref(&eur), &codec)
        .unwrap()
    );
    let WsOutbound::SendText(unsub_text) = session.poll_outbound().unwrap() else {
      panic!("expected SendText unsubscribe frame");
    };
    assert_eq!(
      unsub_text.as_str(),
      r#"{"type":"unsubscribe","pairs":["EUR-USD"]}"#
    );
    assert_eq!(session.filtered_pairs(), Some(core::slice::from_ref(&btc)));

    // Server error frame maps to WsProtocolError::ServerError.
    let err = session
      .on_text_frame(
        1_070,
        r#"{"type":"error","code":"rate_limited","message":"too many control frames"}"#,
        &codec,
      )
      .unwrap_err();
    let WsProtocolError::ServerError(ref frame) = err else {
      panic!("expected ServerError");
    };
    assert_eq!(frame.code(), &WsErrorCode::RateLimited);
    assert!(err.to_string().contains("too many control frames"));

    // Heartbeat ping/pong and reconnect timeout.
    session.on_ping(2_000, b"hi");
    assert_eq!(
      session.poll_outbound(),
      Some(WsOutbound::SendPong(b"hi".to_vec()))
    );
    session.on_tick(22_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::SendPing));
    session.on_tick(32_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::Reconnect));

    session.on_disconnected();
    assert!(!session.is_connected());
    assert_eq!(session.poll_event(), Some(WsPriceEvent::Disconnected));
    assert_eq!(session.filtered_pairs(), Some(core::slice::from_ref(&btc)));
  }

  #[test]
  fn rest_and_ws_edge_cases_and_cache_methods() {
    let codec = SerdeJson;
    let trader = sample_trader();
    let sig65 = EvmSignature65::from_rsv([0x12; 32], [0x34; 32], 27);

    // Non-2xx response through decode_ostium_json + UpstreamProxy is_stale_prices().
    let status_err = GetStatus
      .decode(
        503,
        br#"{"error":"Service Unavailable","message":"stale","stale":true}"#,
        &codec,
      )
      .unwrap_err();
    assert!(status_err.is_api());
    let DecodeError::Api(proxy) = decode_ostium_error(
      502,
      br#"{"error":"Failed to reach OHLC upstream."}"#,
      None,
      &codec,
    ) else {
      panic!("expected UpstreamProxy Api error");
    };
    assert!(!proxy.is_stale_prices());

    // Market operations: default/None query parameters and empty pair guards.
    assert_eq!(
      GetPairs::new().encode(&codec).unwrap().path_and_query(),
      "/v1/pairs"
    );
    assert!(
      PostOhlc::new(OhlcRequest::new(
        PairSymbol::from_static(""),
        TimestampSec::new(100),
        TimestampSec::new(200),
        OhlcResolution::Min60,
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      GetDepthQuote::new(PairSymbol::from_static(""), Decimal::ONE)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetDepthLadder::new(PairSymbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert_eq!(
      GetDepthLadder::new(PairSymbol::from_static("BTC-USD"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/v1/depth/BTC-USD"
    );

    // Portfolio & subgraph operations: default/None optional filters, GetLimits first/skip, accessors.
    let expected_trader = "0x98279066957a9eaf627d33983409a548cf3e2207";
    assert_eq!(
      GetTrades::new(trader)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      std::format!("/v1/trades?trader={expected_trader}")
    );
    assert_eq!(
      GetLimits::new(trader)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      std::format!("/v1/limits?trader={expected_trader}")
    );
    assert_eq!(
      GetLimits::new(trader)
        .with_first(10)
        .with_skip(5)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      std::format!("/v1/limits?trader={expected_trader}&first=10&skip=5")
    );
    assert_eq!(
      GetOrders::new(trader)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      std::format!("/v1/orders?trader={expected_trader}")
    );

    let sg_no_chain = PostSubgraphQuery::<u32>::new(SubgraphRequest::new("{ pairs { id } }"));
    assert_eq!(sg_no_chain.request().query(), "{ pairs { id } }");
    assert_eq!(sg_no_chain.chain_id(), None);
    assert_eq!(
      sg_no_chain.encode(&codec).unwrap().path_and_query(),
      "/v1/subgraph/gn"
    );

    // PostOnboard delegation-only + bad permit signature hex; PostOrderIntent zero-builder w/ fee.
    let good_deleg = DelegationPayload::new(
      ChainId::ArbitrumOne.atomic_trading_contract(),
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
      sig65,
    );
    assert!(
      PostOnboard::new(
        OnboardRequest::new(ChainId::ArbitrumOne, trader).with_delegation(good_deleg)
      )
      .encode(&codec)
      .is_ok()
    );
    let bad_permit = PermitPayload::new(
      Uint256::MAX,
      Uint256::ZERO,
      TimestampSec::new(1_800_000_000),
      HexBytes::from_static("not-hex"),
    );
    assert!(
      PostOnboard::new(OnboardRequest::new(ChainId::ArbitrumOne, trader).with_permit(bad_permit))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_hex()
    );

    let bad_builder_open = OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      trader,
      Leverage2::new(1000),
      PairId::new(0),
      true,
      false,
      EvmAddress::ZERO,
      10,
      Uint256::from_u64(100),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(
      PostOrderIntent::new(OrderIntentRequest::open(
        ChainId::ArbitrumOne,
        bad_builder_open,
        HexBytes::from(sig65),
      ))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );

    // PriceCache is_empty/prices/clear & WsPriceSession edge paths.
    let btc = PairSymbol::from_static("BTC-USD");
    let eur = PairSymbol::from_static("EUR-USD");
    let sol = PairSymbol::from_static("SOL-USD");

    let empty_filtered = WsPriceSession::filtered(WsPriceSessionConfig::default(), &[]);
    assert!(empty_filtered.is_unfiltered());
    assert_eq!(empty_filtered.config(), WsPriceSessionConfig::default());

    let mut session =
      WsPriceSession::filtered(WsPriceSessionConfig::default(), core::slice::from_ref(&btc));
    assert!(session.price_cache().is_empty());
    assert!(session.price_cache().prices().is_empty());

    // Disconnected no-ops & filter updates without outbound control frames.
    session.on_disconnected();
    assert!(session.poll_event().is_none());
    session.on_tick(500);
    assert!(session.poll_outbound().is_none());
    assert!(!session.subscribe(&[], &codec).unwrap());
    assert!(
      !session
        .subscribe(core::slice::from_ref(&eur), &codec)
        .unwrap()
    );
    assert!(!session.unsubscribe(&[], &codec).unwrap());
    assert!(
      !session
        .unsubscribe(core::slice::from_ref(&eur), &codec)
        .unwrap()
    );
    assert!(session.poll_outbound().is_none());

    // Connected edge paths: duplicate subscribe, absent unsubscribe, whitespace frame, pong, idle
    // tick, non-UTF-8 codec error, and PriceCache::clear.
    session.on_connected(1_000);
    let _ = session.poll_event();
    assert!(
      !session
        .subscribe(core::slice::from_ref(&btc), &codec)
        .unwrap()
    );
    assert!(
      !session
        .unsubscribe(core::slice::from_ref(&sol), &codec)
        .unwrap()
    );
    session.on_text_frame(1_010, "   \r\n\t ", &codec).unwrap();
    assert!(session.poll_event().is_none());

    session
      .on_text_frame(
        1_020,
        r#"{
          "type": "snapshot",
          "seq": {"BTC-USD": 1},
          "data": [{
            "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
            "pair": "BTC-USD",
            "from": "BTC",
            "to": "USD",
            "bid": 100.0,
            "mid": 100.5,
            "ask": 101.0,
            "isMarketOpen": true,
            "isDayTradingClosed": false,
            "secondsToToggleIsDayTradingClosed": -1,
            "timestampSeconds": 1710000000
          }]
        }"#,
        &codec,
      )
      .unwrap();
    let mut cache_clone = session.price_cache().clone();
    assert!(!cache_clone.is_empty());
    assert_eq!(cache_clone.prices().len(), 1);
    cache_clone.clear();
    assert!(cache_clone.is_empty());
    assert!(!cache_clone.resync_needed());

    session.on_pong(1_500);
    session.on_tick(1_505);
    assert!(session.poll_outbound().is_none());

    struct NonUtf8Codec;

    impl JsonCodec for NonUtf8Codec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        _value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        Ok(std::vec![0xff, 0xfe])
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        SerdeJson.decode_slice(bytes)
      }
    }

    let utf8_err = session
      .subscribe(core::slice::from_ref(&sol), &NonUtf8Codec)
      .unwrap_err();
    assert!(matches!(
      utf8_err,
      WsProtocolError::Decode(DecodeError::InvalidUtf8(_))
    ));
  }
}
