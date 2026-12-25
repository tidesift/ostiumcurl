// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use core::{mem::size_of, str::FromStr};
use std::string::ToString;

use crate::{
  Bps4, BuilderFee, CancelReason, ChainId, ClientMode, ContractTradeType, Decimal, DelegationAuth,
  Erc2612Permit, EvmAddress, EvmSignature65, FeedId, IntentStatus, InvalidHexError,
  InvalidHexLength, Leverage2, LimitOrderKind, OnboardRequirement, OnboardStatus, OpenLimitOrder,
  OpenOrderType, OrderIntentKind, PairId, ParseUintError, PendingAutomationOrder,
  PendingMarketOrderV2, PendingRemoveCollateral, Price18, ScheduleId, ServiceHealth,
  SignedStringI64, StringI128, StringU64, ThinVec, TimestampMs, TimestampSec, Trade, TradeInfo,
  TradeSlotIndex, TxHash, Uint256, UsdcAmount6, UserOpHash, Utf8Bytes, WsAckFor,
  contracts::{
    CLOSE_INTENT_TYPE_STRING, ERC2612_PERMIT_TYPE_STRING, OPEN_INTENT_TYPE_STRING,
    OSTIUM_ATOMIC_TRADING_DOMAIN_NAME, OSTIUM_DELEGATION_TYPE_STRING, OSTIUM_DELEGATION_TYPEHASH,
    OSTIUM_TRADING_DOMAIN_NAME, REMOVE_COLLATERAL_INTENT_TYPE_STRING,
  },
};

#[test]
fn decimal_exact_precision_and_arithmetic() {
  let fill = Decimal::from_str_exact("79680.281023459830864072").unwrap();
  assert_eq!(fill.to_string(), "79680.281023459830864072");
  assert_eq!(fill.scale(), 18);
  assert!(fill.is_positive());
  assert!(!fill.is_negative());
  assert!(!fill.is_zero());

  let trailing = Decimal::from_str("100.00").unwrap();
  assert_eq!(trailing.to_string(), "100.00");
  assert_eq!(trailing.normalize().to_string(), "100");

  let sci = Decimal::from_scientific("1.5e-6").unwrap();
  assert_eq!(sci, Decimal::from_str_exact("0.0000015").unwrap());

  let neg = -Decimal::ONE;
  assert!(neg.is_negative());
  assert_eq!(neg.abs(), Decimal::ONE);
  assert!(Decimal::ZERO.is_zero());
  assert!(!Decimal::ZERO.is_negative());
  assert!(!Decimal::ZERO.is_positive());

  assert_eq!(
    Decimal::from_scaled_i64(-250, 2).unwrap().to_string(),
    "-2.50"
  );
  assert_eq!(
    Decimal::from_scaled_u64(5000, 6).unwrap().to_string(),
    "0.005000"
  );
  assert_eq!(
    Decimal::from_scaled_i128(-123_456_789_012_345_678, 6)
      .unwrap()
      .to_string(),
    "-123456789012.345678"
  );
  assert_eq!(
    Decimal::from_scaled_u128(79_680_280_000_000_000_000_000, 18)
      .unwrap()
      .normalize()
      .to_string(),
    "79680.28"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  assert_eq!(
    Decimal::from(2_u32).checked_add(Decimal::from(3_u32)),
    Some(Decimal::from(5_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u32))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);

  assert_eq!(
    Decimal::try_from(Utf8Bytes::from_static("42.50")).unwrap(),
    Decimal::from_str_exact("42.50").unwrap()
  );
  assert_eq!(
    Decimal::try_from(Utf8Bytes::copy_from_str("42.50")).unwrap(),
    Decimal::from_str_exact("42.50").unwrap()
  );

  let err = Decimal::from_str_exact("not-a-decimal").unwrap_err();
  assert_eq!(err, Decimal::from_str_exact("not-a-decimal").unwrap_err());
  assert!(err.to_string().contains("invalid decimal"));
}

#[test]
fn scaled_contract_numerics_and_uint256() {
  assert!(Uint256::ZERO.is_zero());
  assert_eq!(Uint256::ZERO.to_string(), "0");
  assert_eq!(Uint256::ONE.to_string(), "1");
  assert_eq!(Uint256::ONE.try_to_u64(), Some(1));

  let max_str = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
  let parsed_max = Uint256::from_str(max_str).unwrap();
  assert_eq!(parsed_max, Uint256::MAX);
  assert_eq!(parsed_max.to_string(), max_str);
  assert_eq!(parsed_max.try_to_u128(), None);

  let overflow_str =
    "115792089237316195423570985008687907853269984665640564039457584007913129639936";
  assert_eq!(
    Uint256::from_str(overflow_str).unwrap_err(),
    ParseUintError::Overflow
  );
  assert_eq!(Uint256::from_str("").unwrap_err(), ParseUintError::Empty);
  assert_eq!(
    Uint256::from_str("12a").unwrap_err(),
    ParseUintError::InvalidDigit
  );

  let live_nonce = "84305382736775539472473887403939913494969546473727073051743279873203688380042";
  let nonce = Uint256::from_str(live_nonce).unwrap();
  assert_eq!(nonce.to_string(), live_nonce);
  assert!(nonce < Uint256::MAX);
  assert!(Uint256::ONE < nonce);

  let price = Price18::from_str("79680280000000000000000").unwrap();
  assert!(!price.is_zero());
  assert_eq!(price.to_string(), "79680280000000000000000");
  assert_eq!(
    price.to_decimal().unwrap().normalize(),
    Decimal::from_str_exact("79680.28").unwrap()
  );
  assert_eq!(
    Price18::MAX.to_string(),
    "6277101735386680763835789423207666416102355444464034512895"
  );
  assert_eq!(
    Price18::from_str("6277101735386680763835789423207666416102355444464034512896").unwrap_err(),
    ParseUintError::Overflow
  );

  let usdc = UsdcAmount6::new(50_000_000);
  assert_eq!(usdc.to_decimal().unwrap().normalize().to_string(), "50");
  assert_eq!(usdc.to_u256(), Uint256::from_u64(50_000_000));

  assert!(Leverage2::try_new(0).is_err());
  let lev = Leverage2::try_new(1000).unwrap();
  assert_eq!(lev.to_decimal().to_string(), "10.00");

  assert!(Bps4::try_new(10_001).is_err());
  assert!(Bps4::try_new_nonzero(0).is_err());
  let full = Bps4::try_new_nonzero(10_000).unwrap();
  assert_eq!(full, Bps4::FULL);
  assert_eq!(full.to_decimal_fraction().to_string(), "1.0000");

  let neg_limits = SignedStringI64::from_str("-8835").unwrap();
  assert!(neg_limits.is_negative());
  assert_eq!(neg_limits.get(), -8835);
  assert_eq!(StringU64::from_str("92").unwrap().get(), 92);
  assert_eq!(
    StringI128::from_str("-1304325159").unwrap().get(),
    -1_304_325_159
  );
}

#[test]
fn evm_hex_primitives_and_chains() {
  let trading_one = ChainId::ArbitrumOne.trading_contract();
  assert_eq!(
    trading_one.to_string(),
    "0x6d0ba1f9996dbd8885827e1b2e8f6593e7702411"
  );
  assert_eq!(
    ChainId::ArbitrumOne.trading_storage_contract().to_string(),
    "0xccd5891083a8acd2074690f65d3024e7d13d66e7"
  );
  assert_eq!(
    ChainId::ArbitrumOne.atomic_trading_contract().to_string(),
    "0x5eb3960c3fd3274cd81fe5972e0de01084bda325"
  );
  assert_eq!(
    ChainId::ArbitrumOne.usdc_contract().to_string(),
    "0xaf88d065e77c8cc2239327c5edb3a432268e5831"
  );
  assert!(ChainId::ArbitrumOne.is_mainnet());
  assert!(ChainId::ArbitrumOne.supports_usdc_permit());
  assert_eq!(
    ChainId::ArbitrumOne.builder_host(),
    "https://builder.prod.bedrock.ostium.io"
  );

  assert!(ChainId::ArbitrumSepolia.is_testnet());
  assert!(!ChainId::ArbitrumSepolia.supports_usdc_permit());
  assert_eq!(
    ChainId::ArbitrumSepolia.trading_contract().to_string(),
    "0x2a9b9c988393f46a2537b0ff11e98c2c15a95afe"
  );
  assert_eq!(
    ChainId::ArbitrumSepolia
      .trading_storage_contract()
      .to_string(),
    "0x0b9f5243b29938668c9cfbd7557a389ec7ef88b8"
  );
  assert_eq!(
    ChainId::ArbitrumSepolia
      .atomic_trading_contract()
      .to_string(),
    "0x32c06a3ec2a40dabf6a8f645f29321cb7236daa3"
  );
  assert_eq!(
    ChainId::ArbitrumSepolia.usdc_contract().to_string(),
    "0xe73b11fb1e3eeee8af2a23079a4410fe1b370548"
  );
  assert_eq!(ChainId::from_u64(42_161).unwrap(), ChainId::ArbitrumOne);
  assert_eq!(
    ChainId::from_str("421614").unwrap(),
    ChainId::ArbitrumSepolia
  );
  assert!(ChainId::from_u64(1).is_err());

  assert!(EvmAddress::ZERO.is_zero());
  assert_eq!(
    EvmAddress::from_hex("6d0ba1f9996dbd8885827e1b2e8f6593e7702411").unwrap_err(),
    InvalidHexError::MissingPrefix
  );
  assert!(
    EvmAddress::from_hex("0x1234")
      .unwrap_err()
      .is_invalid_length()
  );
  assert_eq!(
    EvmAddress::from_hex("0xzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").unwrap_err(),
    InvalidHexError::InvalidChar
  );

  let feed =
    FeedId::from_hex("0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de").unwrap();
  assert_eq!(
    feed.to_string(),
    "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de"
  );
  let tx =
    TxHash::from_hex("0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279").unwrap();
  assert!(!tx.is_zero());
  let op =
    UserOpHash::from_hex("0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7")
      .unwrap();
  assert!(!op.is_zero());

  let sig = EvmSignature65::from_rsv([0x11; 32], [0x22; 32], 27);
  assert_eq!(sig.r(), [0x11; 32]);
  assert_eq!(sig.s(), [0x22; 32]);
  assert_eq!(sig.v(), 27);
  assert_eq!(EvmSignature65::from_str(&sig.to_string()).unwrap(), sig);

  assert_eq!(PairId::from_str("0").unwrap().get(), 0);
  assert_eq!(ScheduleId::from_str("15").unwrap().get(), 15);
  assert_eq!(TradeSlotIndex::from_str("3").unwrap().get(), 3);

  let sec = TimestampSec::new(1_797_304_485);
  assert_eq!(sec.to_millis(), Some(TimestampMs::new(1_797_304_485_000)));
  assert_eq!(TimestampSec::new(i64::MAX).to_millis(), None);
  assert_eq!(
    TimestampMs::new(1_797_304_485_717).as_secs_trunc(),
    TimestampSec::new(1_797_304_485)
  );
}

#[test]
fn utf8_bytes_and_thin_vec_core() {
  use vitrina::Viewable;

  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  let empty: ThinVec<u64> = ThinVec::empty();
  assert!(empty.is_empty());
  let empty_view: &[u64] = empty.view();
  assert!(empty_view.is_empty());

  let empty_str = Utf8Bytes::new();
  assert!(empty_str.is_empty());
  assert_eq!(empty_str.len(), 0);

  let static_text = Utf8Bytes::from_static("BTC-USD");
  assert_eq!(static_text, "BTC-USD");
  assert_eq!("BTC-USD", static_text);
  assert_eq!(&static_text[0..3], "BTC");
  assert_eq!(static_text.as_bytes(), b"BTC-USD");
  let str_view: &str = static_text.view();
  assert_eq!(str_view, "BTC-USD");

  let copied = Utf8Bytes::copy_from_str("SKHY-USD");
  assert_eq!(copied.as_str(), "SKHY-USD");
  let parsed = Utf8Bytes::try_copy_from_str("EUR-USD").unwrap();
  assert_eq!(parsed, Utf8Bytes::from_static("EUR-USD"));
  assert_eq!(Utf8Bytes::from("EUR-USD"), parsed);
  assert_eq!(packvec::format_utf8bytes!("{}-USD", "ETH"), "ETH-USD");
}

#[test]
fn closed_enums_and_cancel_reason_core() {
  assert_eq!(ServiceHealth::from_str("ok").unwrap(), ServiceHealth::Ok);
  assert_eq!(
    ServiceHealth::from_str("degraded").unwrap(),
    ServiceHealth::Degraded
  );
  assert!(ServiceHealth::from_str("down").is_err());

  assert_eq!(
    OrderIntentKind::from_str("removeCollateral").unwrap(),
    OrderIntentKind::RemoveCollateral
  );
  assert_eq!(OpenOrderType::Market.as_u8(), 0);
  assert_eq!(OpenOrderType::from_u8(2).unwrap(), OpenOrderType::Stop);
  assert!(OpenOrderType::from_u8(3).is_err());

  for code in 0_u8..=6 {
    let kind = LimitOrderKind::from_u8(code).unwrap();
    assert_eq!(kind.as_u8(), code);
    assert_eq!(LimitOrderKind::from_str(kind.as_str()).unwrap(), kind);
  }
  assert!(LimitOrderKind::from_u8(7).is_err());

  assert_eq!(
    ContractTradeType::from_u8(1).unwrap(),
    ContractTradeType::Limit
  );
  assert!(IntentStatus::from_str("filled").unwrap().is_filled());
  assert!(OnboardStatus::from_str("confirmed").unwrap().is_confirmed());
  assert_eq!(
    OnboardRequirement::from_str("delegation").unwrap(),
    OnboardRequirement::Delegation
  );

  assert!(ClientMode::DelegatedGasless.is_delegated());
  assert!(ClientMode::DelegatedGasless.is_gasless());
  assert!(ClientMode::ReadOnly.is_read_only());
  assert!(!ClientMode::SelfSelf.is_delegated());
  assert!(!ClientMode::SelfSelf.is_gasless());
  assert_eq!(
    ClientMode::from_str("delegated-self").unwrap(),
    ClientMode::DelegatedSelf
  );

  assert_eq!(
    WsAckFor::from_str("subscribe").unwrap(),
    WsAckFor::Subscribe
  );
  assert_eq!(
    WsAckFor::from_str("unsubscribe").unwrap(),
    WsAckFor::Unsubscribe
  );

  // All 16 Solidity CancelReason variants (0..=15), subgraph Timeout, and open Other(u8).
  for code in 0_u8..=15 {
    let reason = CancelReason::from_u8(code);
    assert!(!reason.is_other());
    assert_eq!(reason.as_u8(), Some(code));
    let name = reason.as_str().unwrap();
    assert_eq!(CancelReason::from_str(name).unwrap(), reason);
    assert_eq!(reason.to_string(), name);
  }
  assert_eq!(
    CancelReason::from_str("TIMEOUT").unwrap(),
    CancelReason::Timeout
  );
  assert_eq!(CancelReason::Timeout.as_str(), Some("TIMEOUT"));
  assert_eq!(CancelReason::Timeout.as_u8(), None);
  assert_eq!(CancelReason::Timeout.to_string(), "TIMEOUT");
  assert!(u8::try_from(CancelReason::Timeout).is_err());

  let future = CancelReason::from_u8(99);
  assert!(future.is_other());
  assert_eq!(future.as_u8(), Some(99));
  assert_eq!(future.as_str(), None);
  assert_eq!(future.to_string(), "OTHER(99)");
}

#[test]
fn contract_abi_structs_core() {
  assert_eq!(OSTIUM_TRADING_DOMAIN_NAME, "Ostium");
  assert_eq!(OSTIUM_ATOMIC_TRADING_DOMAIN_NAME, "OstiumAtomicTrading");
  assert!(OSTIUM_DELEGATION_TYPE_STRING.starts_with("OstiumDelegation("));
  assert_eq!(OSTIUM_DELEGATION_TYPEHASH[0], 0x21);
  assert_eq!(OSTIUM_DELEGATION_TYPEHASH[31], 0x45);
  assert!(ERC2612_PERMIT_TYPE_STRING.starts_with("Permit("));
  assert!(OPEN_INTENT_TYPE_STRING.contains("uint256 slippageP"));
  assert!(CLOSE_INTENT_TYPE_STRING.contains("uint32 slippageP"));
  assert!(REMOVE_COLLATERAL_INTENT_TYPE_STRING.starts_with("RemoveCollateralIntent("));

  let trader = EvmAddress::from_hex("0x98279066957A9eAF627D33983409A548CF3e2207").unwrap();
  let trade = Trade::new(
    UsdcAmount6::new(50_000_000),
    Price18::from_str("79680280000000000000000").unwrap(),
    Price18::ZERO,
    Price18::ZERO,
    trader,
    Leverage2::new(1000),
    PairId::new(0),
    TradeSlotIndex::new(1),
    true,
    false,
  );
  assert_eq!(trade.trader(), trader);
  assert_eq!(trade.pair_index(), PairId::new(0));
  assert!(BuilderFee::NONE.is_none());

  let info = TradeInfo::new(
    Uint256::from_u64(151_146),
    Uint256::from_u128(492_000_000_000_000_000_000),
    Leverage2::new(1000),
    1_787_942_238,
    1_787_942_238,
    1_787_942_238,
    false,
  );
  assert_eq!(info.trade_id().try_to_u64(), Some(151_146));

  let limit = OpenLimitOrder::new(
    UsdcAmount6::new(302_771_190),
    Price18::from_str("1160640000000000000").unwrap(),
    Price18::ZERO,
    Price18::ZERO,
    trader,
    Leverage2::new(5000),
    1_788_164_716,
    1_788_164_716,
    PairId::new(2),
    OpenOrderType::Stop,
    TradeSlotIndex::new(0),
    false,
    false,
  );
  assert_eq!(limit.order_type(), OpenOrderType::Stop);

  let pending_mkt = PendingMarketOrderV2::new(
    Uint256::from_u64(327_914_609),
    trade.open_price(),
    100,
    trade,
    Bps4::FULL,
  );
  assert_eq!(pending_mkt.percentage(), Bps4::FULL);

  let pending_auto = PendingAutomationOrder::new(
    trader,
    PairId::new(0),
    TradeSlotIndex::new(1),
    LimitOrderKind::CloseDayTrade,
    Uint256::from_u64(151_146),
  );
  assert_eq!(pending_auto.order_type(), LimitOrderKind::CloseDayTrade);

  let pending_rm = PendingRemoveCollateral::new(
    UsdcAmount6::new(2_000_000),
    trader,
    PairId::new(0),
    TradeSlotIndex::new(1),
    Uint256::from_u64(151_146),
  );
  assert_eq!(pending_rm.remove_amount(), UsdcAmount6::new(2_000_000));

  let sig = EvmSignature65::from_rsv([0xaa; 32], [0xbb; 32], 28);
  let deleg = DelegationAuth::new(
    trader,
    ChainId::ArbitrumOne.atomic_trading_contract(),
    Uint256::ZERO,
    TimestampSec::new(1_800_000_000),
    sig,
  );
  assert_eq!(deleg.r(), [0xaa; 32]);
  assert_eq!(deleg.s(), [0xbb; 32]);
  assert_eq!(deleg.v(), 28);

  let permit = Erc2612Permit::new(
    trader,
    ChainId::ArbitrumOne.trading_storage_contract(),
    Uint256::MAX,
    Uint256::ZERO,
    TimestampSec::new(1_800_000_000),
    sig,
  );
  assert_eq!(permit.value(), Uint256::MAX);
  assert_eq!(permit.r(), [0xaa; 32]);
  assert_eq!(permit.s(), [0xbb; 32]);
  assert_eq!(permit.v(), 28);
  assert!(!BuilderFee::new(trader, 25).is_none());
  assert!(!BuilderFee::new(EvmAddress::ZERO, 1).is_none());
}

#[test]
fn core_decimal_scaled_hex_ids_and_enums_exhaustive() {
  // Decimal parts, conversions, and arithmetic.
  let from_parts = Decimal::from_parts(12_345, 0, 0, true, 2);
  assert_eq!(from_parts.to_string(), "-123.45");
  assert_eq!(
    Decimal::try_from("12.34").unwrap(),
    Decimal::from_str_exact("12.34").unwrap()
  );
  assert!(Decimal::try_from("not-a-num").is_err());
  assert_eq!(Decimal::from(1_u8), Decimal::ONE);
  assert_eq!(Decimal::from(10_u16), Decimal::TEN);
  assert_eq!(Decimal::from(10_u64), Decimal::TEN);
  assert_eq!(Decimal::from(-1_i8), -Decimal::ONE);
  assert_eq!(Decimal::from(-10_i16), -Decimal::TEN);
  assert_eq!(Decimal::from(5_i32), Decimal::from(5_u32));
  assert_eq!(Decimal::from(-5_i64), -Decimal::from(5_u32));
  assert_eq!(Decimal::ONE + Decimal::TEN, Decimal::from(11_u32));
  assert_eq!(Decimal::TEN - Decimal::ONE, Decimal::from(9_u32));

  // Uint256 & Price18 bytes, conversions, Debug, and boundary checks.
  let raw32 = [0x12_u8; 32];
  assert_eq!(Uint256::from_be_bytes(raw32).to_be_bytes(), raw32);
  assert_eq!(
    Uint256::from_u128(u128::from(u64::MAX) + 1).try_to_u64(),
    None
  );
  assert!(!Uint256::ONE.is_zero());
  assert_eq!(Uint256::from(42_u64).try_to_u64(), Some(42));
  assert_eq!(Uint256::from(42_u128).try_to_u128(), Some(42));
  assert_eq!(std::format!("{:?}", Uint256::ONE), "Uint256(1)");

  let raw24 = [0x01_u8; 24];
  assert_eq!(Price18::from_be_bytes(raw24).to_be_bytes(), raw24);
  let one_eth = Price18::from_u128(1_000_000_000_000_000_000);
  assert_eq!(one_eth, Price18::from(1_000_000_000_000_000_000_u128));
  assert_eq!(one_eth.to_decimal().unwrap().normalize(), Decimal::ONE);
  assert_eq!(Price18::MAX.try_to_u128(), None);
  assert_eq!(Price18::MAX.to_decimal(), None);
  assert!(Price18::ZERO.is_zero());
  assert_eq!(std::format!("{:?}", Price18::ZERO), "Price18(0)");

  // UsdcAmount6, Leverage2, Bps4, SignedStringI64, StringU64, StringI128 conversions & Display.
  let usdc = UsdcAmount6::from(25_000_000_u128);
  assert_eq!(usdc.get(), 25_000_000);
  assert_eq!(u128::from(usdc), 25_000_000);
  assert_eq!(usdc.to_string(), "25000000");
  assert_eq!(UsdcAmount6::from_str("25000000").unwrap(), usdc);
  assert!(UsdcAmount6::from_str("bad").is_err());

  let lev = Leverage2::from(500_u32);
  assert_eq!(u32::from(lev), 500);
  assert_eq!(lev.to_string(), "500");
  assert_eq!(Leverage2::from_str("500").unwrap(), lev);
  assert!(Leverage2::from_str("bad").is_err());

  let bps = Bps4::new(500);
  assert_eq!(Bps4::try_new(500).unwrap(), bps);
  assert!(Bps4::try_new_nonzero(10_001).is_err());
  assert_eq!(Bps4::from(500_u16), bps);
  assert_eq!(u16::from(bps), 500);
  assert_eq!(bps.to_string(), "500");
  assert_eq!(Bps4::from_str("500").unwrap(), bps);
  assert!(Bps4::from_str("bad").is_err());

  let s64 = SignedStringI64::from(-42_i64);
  assert_eq!(i64::from(s64), -42);
  assert_eq!(s64.to_string(), "-42");

  let u64s = StringU64::from(99_u64);
  assert_eq!(u64::from(u64s), 99);
  assert_eq!(u64s.to_string(), "99");

  let i128s = StringI128::from(-7_i128);
  assert!(i128s.is_negative());
  assert!(!StringI128::new(7).is_negative());
  assert_eq!(i128::from(i128s), -7);
  assert_eq!(i128s.to_string(), "-7");

  // InvalidHexLength display & parse_fixed_hex low-nibble error + uppercase 0X prefix.
  let len_err = InvalidHexLength::new(40, 4);
  assert_eq!(len_err.expected(), 40);
  assert_eq!(len_err.actual(), 4);
  assert_eq!(len_err.to_string(), "expected 40 hex digits, got 4");
  assert!(
    InvalidHexError::InvalidLength(len_err)
      .to_string()
      .contains("expected 40 hex digits, got 4")
  );
  assert_eq!(
    EvmAddress::from_hex("0x0z00000000000000000000000000000000000000").unwrap_err(),
    InvalidHexError::InvalidChar
  );
  assert_eq!(
    EvmAddress::from_hex("0X0000000000000000000000000000000000000000").unwrap(),
    EvmAddress::ZERO
  );

  // fixed_hex_bytes_newtype! generated impls on EvmAddress.
  let raw20 = [0xab_u8; 20];
  let addr = EvmAddress::new(raw20);
  assert_eq!(addr.as_bytes(), &raw20);
  assert_eq!(addr.into_bytes(), raw20);
  assert_eq!(EvmAddress::default(), EvmAddress::ZERO);
  assert_eq!(EvmAddress::from(raw20), addr);
  assert_eq!(<[u8; 20]>::from(addr), raw20);
  assert_eq!(addr.as_ref(), &raw20[..]);
  assert!(std::format!("{addr:?}").starts_with("EvmAddress(0x"));
  assert_eq!(
    EvmAddress::try_from("0x0000000000000000000000000000000000000000").unwrap(),
    EvmAddress::ZERO
  );
  assert_eq!(
    EvmAddress::try_from(Utf8Bytes::from_static(
      "0x0000000000000000000000000000000000000000"
    ))
    .unwrap(),
    EvmAddress::ZERO
  );

  // ChainId, PairId, ScheduleId, TradeSlotIndex, TimestampSec, TimestampMs conversions & Display.
  assert_eq!(ChainId::try_from(42_161_u64).unwrap(), ChainId::ArbitrumOne);
  assert!(ChainId::try_from(1_u64).is_err());
  assert_eq!(u64::from(ChainId::ArbitrumSepolia), 421_614);
  assert_eq!(ChainId::ArbitrumOne.to_string(), "42161");
  assert_eq!(ChainId::from_str("42161").unwrap(), ChainId::ArbitrumOne);
  assert_eq!(ChainId::from_str("1").unwrap_err().chain_id(), 1);
  assert_eq!(ChainId::from_str("abc").unwrap_err().chain_id(), 0);
  assert_eq!(
    ChainId::ArbitrumOne.ws_price_stream_url(),
    "wss://builder.prod.bedrock.ostium.io/v1/prices/stream"
  );
  assert_eq!(
    ChainId::ArbitrumSepolia.ws_price_stream_url(),
    "wss://builder.stage.bedrock.ostium.io/v1/prices/stream"
  );
  assert_eq!(
    ChainId::ArbitrumSepolia.builder_host(),
    "https://builder.stage.bedrock.ostium.io"
  );

  let pid = PairId::from(7_u16);
  assert_eq!(u16::from(pid), 7);
  assert_eq!(pid.to_string(), "7");

  let sid = ScheduleId::new(15);
  assert_eq!(ScheduleId::from(15_u32), sid);
  assert_eq!(u32::from(sid), 15);
  assert_eq!(sid.to_string(), "15");

  let slot = TradeSlotIndex::from(3_u8);
  assert_eq!(u8::from(slot), 3);
  assert_eq!(slot.to_string(), "3");

  assert!(TimestampSec::ZERO.is_zero());
  let tsec = TimestampSec::from(100_i64);
  assert!(!tsec.is_zero());
  assert_eq!(i64::from(tsec), 100);
  assert_eq!(tsec.to_string(), "100");
  assert_eq!(TimestampSec::from_str("100").unwrap(), tsec);

  assert!(TimestampMs::ZERO.is_zero());
  let tms = TimestampMs::from(1_500_i64);
  assert!(!tms.is_zero());
  assert_eq!(tms.as_millis(), 1_500);
  assert_eq!(i64::from(tms), 1_500);
  assert_eq!(tms.to_string(), "1500");
  assert_eq!(TimestampMs::from_str("1500").unwrap(), tms);

  // Closed enum parse arms, u8 conversions, and closed_str_enum_impls! trait coverage.
  assert_eq!(
    OrderIntentKind::from_str("open").unwrap(),
    OrderIntentKind::Open
  );
  assert_eq!(
    OrderIntentKind::from_str("close").unwrap(),
    OrderIntentKind::Close
  );
  assert!(OrderIntentKind::from_str("bad").is_err());

  assert_eq!(OpenOrderType::from_u8(0).unwrap(), OpenOrderType::Market);
  assert_eq!(OpenOrderType::from_u8(1).unwrap(), OpenOrderType::Limit);
  assert_eq!(
    OpenOrderType::from_str("MARKET").unwrap(),
    OpenOrderType::Market
  );
  assert_eq!(
    OpenOrderType::from_str("LIMIT").unwrap(),
    OpenOrderType::Limit
  );
  assert_eq!(
    OpenOrderType::from_str("STOP").unwrap(),
    OpenOrderType::Stop
  );
  assert!(OpenOrderType::from_str("BAD").is_err());
  assert_eq!(OpenOrderType::try_from(1_u8).unwrap(), OpenOrderType::Limit);
  assert_eq!(u8::from(OpenOrderType::Stop), 2);

  assert!(LimitOrderKind::from_str("BAD").is_err());
  assert_eq!(
    LimitOrderKind::try_from(4_u8).unwrap(),
    LimitOrderKind::CloseDayTrade
  );
  assert_eq!(u8::from(LimitOrderKind::PendingClose), 6);

  assert_eq!(ContractTradeType::Market.as_u8(), 0);
  assert_eq!(
    ContractTradeType::from_u8(0).unwrap(),
    ContractTradeType::Market
  );
  assert!(ContractTradeType::from_u8(2).is_err());
  assert_eq!(
    ContractTradeType::from_str("MARKET").unwrap(),
    ContractTradeType::Market
  );
  assert_eq!(
    ContractTradeType::from_str("LIMIT").unwrap(),
    ContractTradeType::Limit
  );
  assert!(ContractTradeType::from_str("BAD").is_err());
  assert_eq!(
    ContractTradeType::try_from(0_u8).unwrap(),
    ContractTradeType::Market
  );
  assert_eq!(u8::from(ContractTradeType::Limit), 1);

  assert_eq!(
    IntentStatus::from_str("reverted").unwrap(),
    IntentStatus::Reverted
  );
  assert!(IntentStatus::from_str("bad").is_err());
  assert_eq!(
    OnboardStatus::from_str("reverted").unwrap(),
    OnboardStatus::Reverted
  );
  assert!(OnboardStatus::from_str("bad").is_err());
  assert_eq!(
    OnboardRequirement::from_str("allowance").unwrap(),
    OnboardRequirement::Allowance
  );
  assert!(OnboardRequirement::from_str("bad").is_err());

  assert_eq!(
    ClientMode::from_str("self-self").unwrap(),
    ClientMode::SelfSelf
  );
  assert_eq!(
    ClientMode::from_str("self-gasless").unwrap(),
    ClientMode::SelfGasless
  );
  assert_eq!(
    ClientMode::from_str("delegated-gasless").unwrap(),
    ClientMode::DelegatedGasless
  );
  assert_eq!(
    ClientMode::from_str("read-only").unwrap(),
    ClientMode::ReadOnly
  );
  assert!(ClientMode::from_str("bad").is_err());
  assert!(WsAckFor::from_str("bad").is_err());

  assert!(CancelReason::from_str("UNKNOWN").is_err());
  assert_eq!(CancelReason::from(3_u8), CancelReason::Slippage);
  assert_eq!(u8::try_from(CancelReason::Slippage).unwrap(), 3);
  assert!(u8::try_from(CancelReason::Timeout).is_err());
  assert_eq!(
    CancelReason::try_from("SLIPPAGE").unwrap(),
    CancelReason::Slippage
  );
  assert_eq!(
    CancelReason::try_from(Utf8Bytes::from_static("PAUSED")).unwrap(),
    CancelReason::Paused
  );

  // closed_str_enum_impls! TryFrom / AsRef / PartialEq<str> / PartialEq<&str>
  let ok_str: &str = "ok";
  assert_eq!(ServiceHealth::try_from(ok_str).unwrap(), ServiceHealth::Ok);
  assert_eq!(
    ServiceHealth::try_from(Utf8Bytes::from_static("degraded")).unwrap(),
    ServiceHealth::Degraded
  );
  assert_eq!(
    <ServiceHealth as AsRef<str>>::as_ref(&ServiceHealth::Ok),
    "ok"
  );
  assert!(<ServiceHealth as PartialEq<str>>::eq(
    &ServiceHealth::Ok,
    ok_str
  ));
  assert!(<ServiceHealth as PartialEq<&str>>::eq(
    &ServiceHealth::Ok,
    &ok_str
  ));
  assert!(<str as PartialEq<ServiceHealth>>::eq(
    ok_str,
    &ServiceHealth::Ok
  ));
  assert!(<&str as PartialEq<ServiceHealth>>::eq(
    &ok_str,
    &ServiceHealth::Ok
  ));
}

#[cfg(feature = "serde")]
mod core_serde_tests {
  use super::*;

  #[test]
  fn decimal_serde_numbers_strings_scientific_and_arbitrary_precision() {
    let from_float: Decimal = serde_json::from_str("45357.24981644175").unwrap();
    assert_eq!(from_float.to_string(), "45357.24981644175");

    let from_int: Decimal = serde_json::from_str("97422").unwrap();
    assert_eq!(from_int.to_string(), "97422");

    let from_neg: Decimal = serde_json::from_str("-73.925212").unwrap();
    assert_eq!(from_neg.to_string(), "-73.925212");

    let from_str_exact: Decimal = serde_json::from_str(r#""79680.281023459830864072""#).unwrap();
    assert_eq!(
      serde_json::to_string(&from_str_exact).unwrap(),
      r#""79680.281023459830864072""#
    );

    let from_sci: Decimal = serde_json::from_str(r#""1.5e-6""#).unwrap();
    assert_eq!(from_sci, Decimal::from_str_exact("0.0000015").unwrap());

    let from_val: Decimal = serde_json::from_value(serde_json::json!(45357.24981644175)).unwrap();
    assert_eq!(from_val, from_float);

    let from_arb: Decimal =
      serde_json::from_str(r#"{"$serde_json::private::Number":"12345.678900"}"#).unwrap();
    assert_eq!(from_arb.to_string(), "12345.678900");
    assert_eq!(from_arb.scale(), 6);
  }

  #[test]
  fn core_scaled_hex_and_cancel_reason_serde() {
    let u256_max: Uint256 = serde_json::from_str(
      r#""115792089237316195423570985008687907853269984665640564039457584007913129639935""#,
    )
    .unwrap();
    assert_eq!(u256_max, Uint256::MAX);
    assert_eq!(
      serde_json::to_string(&u256_max).unwrap(),
      r#""115792089237316195423570985008687907853269984665640564039457584007913129639935""#
    );

    let p18: Price18 = serde_json::from_str(r#""79680280000000000000000""#).unwrap();
    assert_eq!(
      serde_json::to_string(&p18).unwrap(),
      r#""79680280000000000000000""#
    );

    let neg: SignedStringI64 = serde_json::from_str(r#""-8835""#).unwrap();
    assert_eq!(neg.get(), -8835);
    assert_eq!(serde_json::to_string(&neg).unwrap(), r#""-8835""#);

    assert_eq!(
      serde_json::from_str::<ChainId>("42161").unwrap(),
      ChainId::ArbitrumOne
    );
    assert_eq!(
      serde_json::from_str::<ChainId>(r#""421614""#).unwrap(),
      ChainId::ArbitrumSepolia
    );
    assert_eq!(
      serde_json::to_string(&ChainId::ArbitrumOne).unwrap(),
      "42161"
    );

    let utf8: Utf8Bytes = serde_json::from_str(r#""BTC-USD""#).unwrap();
    assert_eq!(utf8, "BTC-USD");
    assert_eq!(serde_json::to_string(&utf8).unwrap(), r#""BTC-USD""#);

    let reason_str: CancelReason = serde_json::from_str(r#""DAY_TRADE_NOT_ALLOWED""#).unwrap();
    assert_eq!(reason_str, CancelReason::DayTradeNotAllowed);
    assert_eq!(
      serde_json::to_string(&reason_str).unwrap(),
      r#""DAY_TRADE_NOT_ALLOWED""#
    );
    let timeout_str: CancelReason = serde_json::from_str(r#""TIMEOUT""#).unwrap();
    assert_eq!(timeout_str, CancelReason::Timeout);
    assert_eq!(serde_json::to_string(&timeout_str).unwrap(), r#""TIMEOUT""#);

    let reason_int: CancelReason = serde_json::from_str("2").unwrap();
    assert_eq!(reason_int, CancelReason::MarketClosed);

    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<CancelReason>("99").is_err());

    #[cfg(not(feature = "strict-serde"))]
    {
      let unknown: CancelReason = serde_json::from_str("99").unwrap();
      assert_eq!(unknown, CancelReason::Other(99));
      assert_eq!(serde_json::to_string(&unknown).unwrap(), "99");
    }
  }

  #[test]
  fn core_serde_visitors_errors_and_edge_cases() {
    use serde::Deserialize;
    use serde::de::value::{
      Error as DeValErr, F64Deserializer, I64Deserializer, I128Deserializer, MapDeserializer,
      U128Deserializer,
    };

    // Decimal visitor branches: expecting, 0.0, non-finite, StackBuf overflow, i128/u128, map errors.
    assert!(serde_json::from_str::<Decimal>("true").is_err());
    assert_eq!(
      serde_json::from_str::<Decimal>("0.0").unwrap(),
      Decimal::ZERO
    );
    assert!(Decimal::deserialize(F64Deserializer::<DeValErr>::new(f64::NAN)).is_err());
    assert!(Decimal::deserialize(F64Deserializer::<DeValErr>::new(f64::INFINITY)).is_err());
    assert!(Decimal::deserialize(F64Deserializer::<DeValErr>::new(1e30_f64)).is_err());
    assert!(Decimal::deserialize(F64Deserializer::<DeValErr>::new(1e100_f64)).is_err());
    assert_eq!(
      Decimal::deserialize(I128Deserializer::<DeValErr>::new(-42)).unwrap(),
      Decimal::from(-42_i64)
    );
    assert!(Decimal::deserialize(I128Deserializer::<DeValErr>::new(i128::MAX)).is_err());
    assert_eq!(
      Decimal::deserialize(U128Deserializer::<DeValErr>::new(42)).unwrap(),
      Decimal::from(42_u64)
    );
    assert!(Decimal::deserialize(U128Deserializer::<DeValErr>::new(u128::MAX)).is_err());
    assert!(serde_json::from_str::<Decimal>("{}").is_err());
    assert!(serde_json::from_str::<Decimal>(r#"{"wrong":"1.0"}"#).is_err());
    assert!(serde_json::from_str::<Decimal>(r#"{"$serde_json::private::Number":123}"#).is_err());
    assert!(serde_json::from_str::<Decimal>(r#"{"$serde_json::private::Number":"bad"}"#).is_err());
    assert!(
      serde_json::from_str::<Decimal>(
        r#"{"$serde_json::private::Number":"1.0","$serde_json::private::Number":"2.0"}"#
      )
      .is_err()
    );
    let non_str_key_map: MapDeserializer<'_, _, DeValErr> =
      MapDeserializer::new([(1_u64, "1.0")].into_iter());
    assert!(Decimal::deserialize(non_str_key_map).is_err());

    // Fixed hex expecting.
    assert!(serde_json::from_str::<EvmAddress>("123").is_err());

    // Uint256 visitor branches.
    assert!(serde_json::from_str::<Uint256>("true").is_err());
    assert_eq!(
      serde_json::from_str::<Uint256>("42").unwrap(),
      Uint256::from_u64(42)
    );
    assert!(serde_json::from_str::<Uint256>("-1").is_err());
    assert_eq!(
      Uint256::deserialize(I64Deserializer::<DeValErr>::new(7)).unwrap(),
      Uint256::from_u64(7)
    );
    assert_eq!(
      Uint256::deserialize(U128Deserializer::<DeValErr>::new(u128::MAX)).unwrap(),
      Uint256::from_u128(u128::MAX)
    );

    // Price18 visitor branches.
    assert!(serde_json::from_str::<Price18>("true").is_err());
    assert_eq!(
      serde_json::from_str::<Price18>("42").unwrap(),
      Price18::from_u128(42)
    );
    assert!(serde_json::from_str::<Price18>("-1").is_err());
    assert_eq!(
      Price18::deserialize(I64Deserializer::<DeValErr>::new(7)).unwrap(),
      Price18::from_u128(7)
    );
    assert_eq!(
      Price18::deserialize(U128Deserializer::<DeValErr>::new(u128::MAX)).unwrap(),
      Price18::from_u128(u128::MAX)
    );

    // UsdcAmount6 visitor branches.
    assert!(serde_json::from_str::<UsdcAmount6>("true").is_err());
    assert_eq!(
      serde_json::from_str::<UsdcAmount6>("42").unwrap(),
      UsdcAmount6::new(42)
    );
    assert!(serde_json::from_str::<UsdcAmount6>("-1").is_err());
    assert_eq!(
      UsdcAmount6::deserialize(I64Deserializer::<DeValErr>::new(7)).unwrap(),
      UsdcAmount6::new(7)
    );
    assert_eq!(
      UsdcAmount6::deserialize(U128Deserializer::<DeValErr>::new(u128::MAX)).unwrap(),
      UsdcAmount6::new(u128::MAX)
    );
    assert!(serde_json::from_str::<UsdcAmount6>(r#""bad""#).is_err());

    // Leverage2 visitor branches.
    assert!(serde_json::from_str::<Leverage2>("true").is_err());
    assert!(serde_json::from_str::<Leverage2>("5000000000").is_err());
    assert!(serde_json::from_str::<Leverage2>("-1").is_err());
    assert_eq!(
      Leverage2::deserialize(I64Deserializer::<DeValErr>::new(1000)).unwrap(),
      Leverage2::new(1000)
    );
    assert_eq!(
      serde_json::from_str::<Leverage2>(r#""1000""#).unwrap(),
      Leverage2::new(1000)
    );
    assert!(serde_json::from_str::<Leverage2>(r#""bad""#).is_err());

    // Bps4 serialize & visitor branches.
    assert_eq!(serde_json::to_string(&Bps4::FULL).unwrap(), "10000");
    assert!(serde_json::from_str::<Bps4>("true").is_err());
    assert!(serde_json::from_str::<Bps4>("70000").is_err());
    assert!(serde_json::from_str::<Bps4>("-1").is_err());
    assert_eq!(
      Bps4::deserialize(I64Deserializer::<DeValErr>::new(500)).unwrap(),
      Bps4::new(500)
    );
    assert_eq!(
      serde_json::from_str::<Bps4>(r#""500""#).unwrap(),
      Bps4::new(500)
    );
    assert!(serde_json::from_str::<Bps4>(r#""bad""#).is_err());

    // SignedStringI64, StringU64, StringI128 visitor branches.
    assert!(serde_json::from_str::<SignedStringI64>("true").is_err());
    assert_eq!(
      serde_json::from_str::<SignedStringI64>("-42")
        .unwrap()
        .get(),
      -42
    );
    assert_eq!(
      serde_json::from_str::<SignedStringI64>("42").unwrap().get(),
      42
    );
    assert!(serde_json::from_str::<SignedStringI64>("18446744073709551615").is_err());
    assert!(serde_json::from_str::<SignedStringI64>(r#""bad""#).is_err());

    assert!(serde_json::from_str::<StringU64>("true").is_err());
    assert_eq!(serde_json::from_str::<StringU64>("42").unwrap().get(), 42);
    assert!(serde_json::from_str::<StringU64>("-1").is_err());
    assert_eq!(
      StringU64::deserialize(I64Deserializer::<DeValErr>::new(42))
        .unwrap()
        .get(),
      42
    );
    assert!(serde_json::from_str::<StringU64>(r#""bad""#).is_err());

    assert!(serde_json::from_str::<StringI128>("true").is_err());
    assert_eq!(
      serde_json::from_str::<StringI128>("-42").unwrap().get(),
      -42
    );
    assert_eq!(serde_json::from_str::<StringI128>("42").unwrap().get(), 42);
    assert_eq!(
      StringI128::deserialize(I128Deserializer::<DeValErr>::new(i128::MIN))
        .unwrap()
        .get(),
      i128::MIN
    );
    assert_eq!(
      StringI128::deserialize(U128Deserializer::<DeValErr>::new(123))
        .unwrap()
        .get(),
      123
    );
    assert!(StringI128::deserialize(U128Deserializer::<DeValErr>::new(u128::MAX)).is_err());
    assert!(serde_json::from_str::<StringI128>(r#""bad""#).is_err());

    // ChainId, PairId, ScheduleId, TradeSlotIndex serde visitors & serialize.
    assert!(serde_json::from_str::<ChainId>("true").is_err());
    assert!(serde_json::from_str::<ChainId>("-1").is_err());
    assert_eq!(
      ChainId::deserialize(I64Deserializer::<DeValErr>::new(42_161)).unwrap(),
      ChainId::ArbitrumOne
    );

    assert!(serde_json::from_str::<PairId>("true").is_err());
    assert!(serde_json::from_str::<PairId>("70000").is_err());
    assert!(serde_json::from_str::<PairId>("-1").is_err());
    assert_eq!(
      PairId::deserialize(I64Deserializer::<DeValErr>::new(5)).unwrap(),
      PairId::new(5)
    );
    assert!(serde_json::from_str::<PairId>(r#""bad""#).is_err());

    assert!(serde_json::from_str::<ScheduleId>("true").is_err());
    assert!(serde_json::from_str::<ScheduleId>("5000000000").is_err());
    assert!(serde_json::from_str::<ScheduleId>("-1").is_err());
    assert_eq!(
      ScheduleId::deserialize(I64Deserializer::<DeValErr>::new(15)).unwrap(),
      ScheduleId::new(15)
    );
    assert_eq!(
      serde_json::from_str::<ScheduleId>(r#""15""#).unwrap(),
      ScheduleId::new(15)
    );
    assert!(serde_json::from_str::<ScheduleId>(r#""bad""#).is_err());

    assert_eq!(serde_json::to_string(&TradeSlotIndex::new(3)).unwrap(), "3");
    assert!(serde_json::from_str::<TradeSlotIndex>("true").is_err());
    assert!(serde_json::from_str::<TradeSlotIndex>("300").is_err());
    assert!(serde_json::from_str::<TradeSlotIndex>("-1").is_err());
    assert_eq!(
      TradeSlotIndex::deserialize(I64Deserializer::<DeValErr>::new(3)).unwrap(),
      TradeSlotIndex::new(3)
    );
    assert!(serde_json::from_str::<TradeSlotIndex>(r#""bad""#).is_err());

    // CancelReason serde serialize Other, expecting, visit_str error, visit_u64 overflow, visit_i64.
    assert_eq!(
      serde_json::to_string(&CancelReason::from_u8(99)).unwrap(),
      "99"
    );
    assert!(serde_json::from_str::<CancelReason>("true").is_err());
    assert!(serde_json::from_str::<CancelReason>(r#""NO_SUCH_REASON""#).is_err());
    assert!(serde_json::from_str::<CancelReason>("300").is_err());
    assert!(serde_json::from_str::<CancelReason>("-1").is_err());
    assert_eq!(
      CancelReason::deserialize(I64Deserializer::<DeValErr>::new(2)).unwrap(),
      CancelReason::MarketClosed
    );
    #[cfg(feature = "strict-serde")]
    assert!(CancelReason::deserialize(I64Deserializer::<DeValErr>::new(99)).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(
      CancelReason::deserialize(I64Deserializer::<DeValErr>::new(99)).unwrap(),
      CancelReason::Other(99)
    );
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::string::String;
  #[cfg(target_has_atomic = "ptr")]
  use std::{borrow::Cow, boxed::Box};

  use super::*;
  use crate::{
    AssetGroup, HexBytes, InvalidIntentBoundsError, MarketKey, OhlcResolution, OrderAction,
    OstiumErrorCode, PairSymbol, RestingLimitType, SubgraphErrorCode, SubgraphOrderType, TradeId,
    WsErrorCode,
    rest::orders::{CloseIntent, OpenIntent, RemoveCollateralIntent},
    ws::WsPriceStreamQuery,
  };

  #[test]
  fn utf8_bytes_alloc_conversions_and_ids() {
    #[cfg(target_has_atomic = "ptr")]
    {
      let from_string = Utf8Bytes::from(String::from("America/New_York"));
      assert_eq!(from_string, String::from("America/New_York"));
      assert_eq!(String::from("America/New_York"), from_string);
      let from_box = Utf8Bytes::from(Box::<str>::from("Asia/Tokyo"));
      assert_eq!(from_box, "Asia/Tokyo");
      let from_cow = Utf8Bytes::from(Cow::Borrowed("Europe/London"));
      assert_eq!(from_cow, Cow::Borrowed("Europe/London"));
      assert_eq!(Cow::Borrowed("Europe/London"), from_cow);
      assert_eq!(from_string.clone().into_string(), "America/New_York");
    }
    assert_eq!(
      Utf8Bytes::from_static("America/New_York").into_string(),
      "America/New_York"
    );

    let pair = PairSymbol::from_static("BTC-USD");
    assert_eq!(pair.to_market_key(), MarketKey::from_static("BTCUSD"));

    let tid = TradeId::from(151_146_u64);
    assert_eq!(tid, "151146");
    assert_eq!(tid.parse_u128().unwrap(), 151_146);
    assert_eq!(tid.parse_u256().unwrap(), Uint256::from_u64(151_146));

    let hex = HexBytes::try_new("0x3045022100abcdef").unwrap();
    assert!(hex.is_valid());
    assert_eq!(hex.byte_len(), Some(8));
    let owned_hex = String::from("0xdeadbeef");
    assert_eq!(
      HexBytes::try_new(owned_hex.as_str()).unwrap().byte_len(),
      Some(4)
    );
    assert_eq!(
      HexBytes::try_new("abcd").unwrap_err(),
      InvalidHexError::MissingPrefix
    );
    assert_eq!(HexBytes::try_new("0x").unwrap_err(), InvalidHexError::Empty);
    assert_eq!(
      HexBytes::try_new("0xabc").unwrap_err(),
      InvalidHexError::OddLength
    );
    assert_eq!(
      HexBytes::try_new("0xzz").unwrap_err(),
      InvalidHexError::InvalidChar
    );

    let sig65 = EvmSignature65::from_rsv([0x01; 32], [0x02; 32], 27);
    let sig_hex = HexBytes::from(sig65);
    assert_eq!(sig_hex.byte_len(), Some(65));

    assert_eq!(AssetGroup::from("stocks"), AssetGroup::Stocks);
    assert_eq!(AssetGroup::from("crypto"), AssetGroup::Crypto);
    assert_eq!(AssetGroup::from("forex"), AssetGroup::Forex);
    assert_eq!(AssetGroup::from("etf"), AssetGroup::Etf);
    assert_eq!(AssetGroup::from("indices"), AssetGroup::Indices);
    assert_eq!(AssetGroup::from("commodities"), AssetGroup::Commodities);
    assert!(AssetGroup::from("bonds").is_other());

    assert_eq!(RestingLimitType::from("STOP"), RestingLimitType::Stop);
    assert_eq!(
      SubgraphOrderType::from("REMOVE_COLLATERAL"),
      SubgraphOrderType::RemoveCollateral
    );
    assert_eq!(
      OrderAction::from("CloseDayTrade"),
      OrderAction::CloseDayTrade
    );
    assert_eq!(OhlcResolution::from("1D"), OhlcResolution::Day1);
    assert_eq!(WsErrorCode::from("no_filter"), WsErrorCode::NoFilter);
    assert_eq!(
      OstiumErrorCode::from("SUBMISSION_PENDING"),
      OstiumErrorCode::SubmissionPending
    );
    assert_eq!(
      SubgraphErrorCode::from("FETCH_FAILED"),
      SubgraphErrorCode::FetchFailed
    );

    assert_eq!(
      WsPriceStreamQuery::all().path_and_query(),
      "/v1/prices/stream"
    );
    #[cfg(target_has_atomic = "ptr")]
    {
      let filtered = WsPriceStreamQuery::new(ThinVec::from([
        PairSymbol::from_static("BTC-USD"),
        PairSymbol::from_static("EUR-USD"),
      ]));
      assert_eq!(
        filtered.path_and_query(),
        "/v1/prices/stream?pairs=BTC-USD,EUR-USD"
      );
    }
  }

  #[test]
  fn intent_api_bounds_validation() {
    let trader = EvmAddress::from_hex("0x98279066957A9eAF627D33983409A548CF3e2207").unwrap();
    let valid_open = OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      trader,
      Leverage2::new(1000),
      PairId::new(0),
      true,
      false,
      trader,
      25,
      Uint256::from_u64(100),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(valid_open.validate_api_bounds().is_ok());
    assert_eq!(valid_open.builder_fee_config(), BuilderFee::new(trader, 25));

    let bad_slippage_open = OpenIntent::new(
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
      Uint256::from_u64(101),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert_eq!(
      bad_slippage_open.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::SlippageOutOfRange
    );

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
    assert_eq!(
      bad_close.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::ClosePercentageOutOfRange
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
    assert_eq!(
      bad_rm.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::ZeroAmount
    );

    // Zero collateral, zero leverage, CloseIntent slippage bounds, and valid Close/RemoveCollateral.
    let zero_collat_open = OpenIntent::new(
      UsdcAmount6::ZERO,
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
      Uint256::from_u64(50),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert_eq!(
      zero_collat_open.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::ZeroAmount
    );

    let zero_lev_open = OpenIntent::new(
      UsdcAmount6::new(50_000_000),
      Price18::from_str("79680280000000000000000").unwrap(),
      Price18::ZERO,
      Price18::ZERO,
      trader,
      Leverage2::new(0),
      PairId::new(0),
      true,
      false,
      EvmAddress::ZERO,
      0,
      Uint256::from_u64(50),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert_eq!(
      zero_lev_open.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::ZeroLeverage
    );

    let bad_close_slip = CloseIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      Bps4::FULL,
      Price18::from_str("79547890000000000000000").unwrap(),
      101,
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert_eq!(
      bad_close_slip.validate_api_bounds().unwrap_err(),
      InvalidIntentBoundsError::SlippageOutOfRange
    );

    let valid_close = CloseIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      Bps4::FULL,
      Price18::from_str("79547890000000000000000").unwrap(),
      100,
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(valid_close.validate_api_bounds().is_ok());

    let valid_rm = RemoveCollateralIntent::new(
      trader,
      PairId::new(0),
      TradeSlotIndex::new(1),
      TradeId::from_static("151066"),
      UsdcAmount6::new(2_000_000),
      Uint256::from_u64(42),
      TimestampSec::new(1_800_000_030),
    );
    assert!(valid_rm.validate_api_bounds().is_ok());
  }

  #[test]
  fn alloc_string_newtypes_open_enums_and_try_from_string() {
    use core::borrow::Borrow;

    // TryFrom<String> on core types gated on alloc/std.
    assert_eq!(
      Decimal::try_from(String::from("99.5")).unwrap(),
      Decimal::from_str_exact("99.5").unwrap()
    );
    assert_eq!(
      ServiceHealth::try_from(String::from("ok")).unwrap(),
      ServiceHealth::Ok
    );
    assert_eq!(
      EvmAddress::try_from(String::from("0x0000000000000000000000000000000000000000")).unwrap(),
      EvmAddress::ZERO
    );
    assert_eq!(
      CancelReason::try_from(String::from("NONE")).unwrap(),
      CancelReason::None
    );

    // TradeId::from(u128) & invalid HexBytes::byte_len().
    assert_eq!(TradeId::from(123_456_u128), "123456");
    assert_eq!(HexBytes::from_static("not-hex").byte_len(), None);

    // string_id_newtype! generated impls on PairSymbol.
    let pair = PairSymbol::new(Utf8Bytes::from_static("BTC-USD"));
    let deref_str: &str = &pair;
    assert_eq!(deref_str, "BTC-USD");
    assert_eq!(<PairSymbol as AsRef<str>>::as_ref(&pair), "BTC-USD");
    assert_eq!(<PairSymbol as Borrow<str>>::borrow(&pair), "BTC-USD");
    assert_eq!(pair.to_string(), "BTC-USD");
    assert_eq!(PairSymbol::from(Utf8Bytes::from_static("BTC-USD")), pair);
    assert_eq!(PairSymbol::from_str("BTC-USD").unwrap(), pair);
    let btc_str: &str = "BTC-USD";
    assert!(<PairSymbol as PartialEq<str>>::eq(&pair, btc_str));
    assert!(<PairSymbol as PartialEq<&str>>::eq(&pair, &btc_str));
    assert!(<str as PartialEq<PairSymbol>>::eq(btc_str, &pair));
    assert!(<&str as PartialEq<PairSymbol>>::eq(&btc_str, &pair));
    assert_eq!(Utf8Bytes::from(pair.clone()), "BTC-USD");
    assert_eq!(pair.into_inner(), "BTC-USD");

    // open_str_enum_impls! generated impls on AssetGroup.
    assert_eq!(AssetGroup::Crypto.to_string(), "crypto");
    assert_eq!(
      <AssetGroup as AsRef<str>>::as_ref(&AssetGroup::Crypto),
      "crypto"
    );
    assert_eq!(
      AssetGroup::from(Utf8Bytes::from_static("crypto")),
      AssetGroup::Crypto
    );
    assert!(AssetGroup::from(Utf8Bytes::from_static("bonds")).is_other());
    assert_eq!(AssetGroup::from(String::from("stocks")), AssetGroup::Stocks);
    assert!(AssetGroup::from(String::from("bonds")).is_other());
    assert_eq!(AssetGroup::from_str("forex").unwrap(), AssetGroup::Forex);
    let crypto_str: &str = "crypto";
    assert!(<AssetGroup as PartialEq<str>>::eq(
      &AssetGroup::Crypto,
      crypto_str
    ));
    assert!(<AssetGroup as PartialEq<&str>>::eq(
      &AssetGroup::Crypto,
      &crypto_str
    ));
    assert!(<str as PartialEq<AssetGroup>>::eq(
      crypto_str,
      &AssetGroup::Crypto
    ));
    assert!(<&str as PartialEq<AssetGroup>>::eq(
      &crypto_str,
      &AssetGroup::Crypto
    ));

    // Exhaustive variant coverage for all 8 open string enums.
    for s in ["stocks", "crypto", "forex", "etf", "indices", "commodities"] {
      let v = AssetGroup::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(AssetGroup::from("custom").as_str(), "custom");

    for s in ["LIMIT", "STOP"] {
      let v = RestingLimitType::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(RestingLimitType::from("CUSTOM").as_str(), "CUSTOM");

    for s in [
      "Market",
      "Limit",
      "Stop",
      "REMOVE_COLLATERAL",
      "TOP_UP_COLLATERAL",
    ] {
      let v = SubgraphOrderType::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(SubgraphOrderType::from("Custom").as_str(), "Custom");

    for s in [
      "Open",
      "Close",
      "TakeProfit",
      "StopLoss",
      "Liquidation",
      "RemoveCollateral",
      "TopUpCollateral",
      "CloseDayTrade",
    ] {
      let v = OrderAction::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(OrderAction::from("Custom").as_str(), "Custom");

    for s in ["1", "5", "15", "30", "60", "240", "1D", "1W"] {
      let v = OhlcResolution::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(OhlcResolution::from("3").as_str(), "3");

    for s in [
      "malformed",
      "unknown_type",
      "invalid_pairs",
      "no_filter",
      "rate_limited",
    ] {
      let v = WsErrorCode::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(WsErrorCode::from("custom").as_str(), "custom");

    for s in [
      "INVALID_CONFIG",
      "VALIDATION_FAILED",
      "ALLOWANCE_INSUFFICIENT",
      "SUBMISSION_FAILED",
      "DELEGATION_FAILED",
      "CONTRACT_ERROR",
      "NETWORK_ERROR",
      "SUBMISSION_PENDING",
    ] {
      let v = OstiumErrorCode::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(OstiumErrorCode::from("CUSTOM").as_str(), "CUSTOM");

    for s in [
      "INVALID_CONFIG",
      "INVALID_PARAMS",
      "FETCH_FAILED",
      "NOT_FOUND",
      "PARSE_ERROR",
    ] {
      let v = SubgraphErrorCode::from(s);
      assert!(!v.is_other());
      assert_eq!(v.as_str(), s);
    }
    assert_eq!(SubgraphErrorCode::from("CUSTOM").as_str(), "CUSTOM");
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_fixture_tests {
  use serde::Deserialize;

  use super::*;
  use crate::{
    AssetGroup, BuilderApiErrorBody, BuilderFrameworkError, BuilderUpstreamError, HexBytes,
    JsonValue, OhlcResolution, OrderAction, PairSymbol, RestingLimitType, SubgraphOrderType,
    TradeId, WsErrorCode,
    rest::{
      depth::{DepthLadder, DepthQuote},
      market_hours::MarketHoursResponse,
      ohlc::{OhlcRequest, OhlcResponse},
      orders::{OnboardRequest, OnboardResponse, OrderIntentRequest, OrderIntentResponse},
      pairs::PairsResponse,
      portfolio::{LimitsResponse, OrdersResponse, TradesResponse},
      prices::{LegacyPriceTick, PriceTick, PricesResponse, SinglePriceResponse},
      status::ServiceStatus,
      subgraph::{SubgraphRequest, SubgraphResponse},
    },
    ws::{WsClientMessage, WsServerMessage},
  };

  #[test]
  fn rest_status_live_fixture() {
    let raw = r#"{"status":"ok","prices":{"pairs":89,"stale":false,"lastTickAt":1797304371163},"time":1797304371569}"#;
    let status: ServiceStatus = serde_json::from_str(raw).unwrap();
    assert!(status.is_healthy());
    assert_eq!(status.prices().pairs(), 89);
    assert_eq!(
      status.prices().last_tick_at(),
      Some(TimestampMs::new(1_797_304_371_163))
    );

    let val = serde_json::to_value(status).unwrap();
    assert_eq!(
      serde_json::from_value::<ServiceStatus>(val).unwrap(),
      status
    );

    let degraded: ServiceStatus = serde_json::from_str(
      r#"{"status":"degraded","prices":{"pairs":0,"stale":true,"lastTickAt":null},"time":1797304371569}"#,
    )
    .unwrap();
    assert!(!degraded.is_healthy());
    assert_eq!(degraded.prices().last_tick_at(), None);
  }

  #[test]
  fn rest_pairs_live_fixture_with_negative_open_limit_orders() {
    let raw = r#"{
      "chainId": 42161,
      "first": 100,
      "skip": 0,
      "count": 2,
      "pairs": [
        {
          "id": "0",
          "from": "BTC",
          "to": "USD",
          "symbol": "BTC-USD",
          "feed": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
          "group": {"id": "0", "name": "crypto"},
          "maxLeverage": 100,
          "minLeverage": 1,
          "lastTradePrice": 45259.59327,
          "longOIInUnits": 0.8246230107144966,
          "shortOIInUnits": 0.23387905086250582,
          "maxOIInUsd": 150000,
          "volumeInUsd": 8498561822.725168,
          "totalOpenTrades": "92",
          "totalOpenLimitOrders": "-8835",
          "usageFeeP": "0",
          "utilizationThresholdP": "0",
          "curRollover": "1304325159",
          "lastFundingRate": "-125000",
          "lastFundingTime": "1797303815",
          "lastRolloverTime": "1797303815"
        },
        {
          "id": "42",
          "from": "NVDA",
          "to": "USD",
          "symbol": "NVDA-USD",
          "feed": "0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917",
          "group": {"id": "4", "name": "stocks"},
          "maxLeverage": null,
          "minLeverage": null,
          "lastTradePrice": null,
          "longOIInUnits": null,
          "shortOIInUnits": null,
          "maxOIInUsd": null,
          "volumeInUsd": null,
          "totalOpenTrades": "0",
          "totalOpenLimitOrders": "-288",
          "usageFeeP": "0",
          "utilizationThresholdP": "0",
          "curRollover": "0",
          "lastFundingRate": "0",
          "lastFundingTime": "1797303815",
          "lastRolloverTime": "1797303815"
        }
      ]
    }"#;

    let resp: PairsResponse = serde_json::from_str(raw).unwrap();
    assert_eq!(resp.chain_id(), ChainId::ArbitrumOne);
    assert_eq!(resp.pairs().len(), 2);

    let btc = &resp.pairs()[0];
    assert_eq!(btc.id(), PairId::new(0));
    assert_eq!(btc.symbol(), &PairSymbol::from_static("BTC-USD"));
    assert_eq!(btc.group().name(), &AssetGroup::Crypto);
    assert_eq!(btc.total_open_limit_orders(), SignedStringI64::new(-8835));
    assert!(btc.total_open_limit_orders().is_negative());
    assert_eq!(btc.last_funding_rate(), StringI128::new(-125_000));

    let nvda = &resp.pairs()[1];
    assert_eq!(nvda.group().name(), &AssetGroup::Stocks);
    assert_eq!(nvda.max_leverage(), None);
    assert_eq!(nvda.total_open_limit_orders().get(), -288);

    let round_trip: PairsResponse =
      serde_json::from_str(&serde_json::to_string(&resp).unwrap()).unwrap();
    assert_eq!(round_trip, resp);
  }

  #[test]
  fn rest_market_hours_live_fixture() {
    let raw = r#"{
      "schedules": {
        "1": {"id": 1, "alwaysOpen": true},
        "15": {
          "id": 15,
          "timezone": "America/New_York",
          "openingHours": ["Mo-Fr 09:31-15:59"],
          "dayTradingHours": {"from": "09:31", "to": "15:45"}
        }
      },
      "markets": {"BTCUSD": 1, "SKHYUSD": 15},
      "lastUpdated": "2026-12-15T03:12:25.006Z"
    }"#;

    let mh: MarketHoursResponse = serde_json::from_str(raw).unwrap();
    let btc_sched = mh
      .schedule_for_pair(&PairSymbol::from_static("BTC-USD"))
      .unwrap();
    assert!(btc_sched.is_always_open());

    let skhy_sched = mh
      .schedule_for_pair(&PairSymbol::from_static("SKHY-USD"))
      .unwrap();
    assert!(!skhy_sched.is_always_open());
    assert_eq!(skhy_sched.timezone(), Some("America/New_York"));
    assert_eq!(skhy_sched.day_trading_hours().unwrap().from(), "09:31");
    assert_eq!(skhy_sched.day_trading_hours().unwrap().to(), "15:45");

    let serialized = serde_json::to_string(&mh).unwrap();
    let round_trip: MarketHoursResponse = serde_json::from_str(&serialized).unwrap();
    assert_eq!(round_trip, mh);

    let from_val: MarketHoursResponse =
      serde_json::from_value(serde_json::to_value(&mh).unwrap()).unwrap();
    assert_eq!(from_val, mh);
  }

  #[test]
  fn rest_prices_and_legacy_live_fixtures() {
    let prices_raw = r#"{
      "prices": [
        {
          "feed_id": "0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de",
          "pair": "BTC-USD",
          "from": "BTC",
          "to": "USD",
          "bid": 45357.24981644175,
          "mid": 45376.41934,
          "ask": 45395.44622355825,
          "isMarketOpen": true,
          "isDayTradingClosed": false,
          "secondsToToggleIsDayTradingClosed": -1,
          "timestampSeconds": 1797304377,
          "timestampMs": 1797304377000,
          "generatedTsMs": 1797304377056,
          "schedule": {"id": 1, "alwaysOpen": true}
        },
        {
          "feed_id": "0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917",
          "pair": "SKHY-USD",
          "from": "SKHY",
          "to": "USD",
          "bid": 120.5,
          "mid": 120.75,
          "ask": 121.0,
          "isMarketOpen": true,
          "isDayTradingClosed": false,
          "secondsToToggleIsDayTradingClosed": 11603,
          "timestampSeconds": 1797304377
        }
      ],
      "stale": false,
      "generatedAt": 1797304377999
    }"#;

    let resp: PricesResponse = serde_json::from_str(prices_raw).unwrap();
    assert_eq!(resp.prices().len(), 2);
    assert_eq!(resp.prices()[0].seconds_until_day_trading_toggle(), None);
    assert_eq!(
      resp.prices()[1].seconds_until_day_trading_toggle(),
      Some(11_603)
    );
    let plain_tick: PriceTick = resp.prices()[1].to_price_tick();
    assert_eq!(plain_tick.seconds_until_day_trading_toggle(), Some(11_603));

    let single_raw = r#"{"price":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":45325.621795467625,"mid":45344.90377,"ask":45364.04866453237,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1797304485,"timestampMs":1797304485000,"generatedTsMs":1797304485058,"schedule":{"id":1,"alwaysOpen":true}},"stale":false,"generatedAt":1797304485717}"#;
    let single: SinglePriceResponse = serde_json::from_str(single_raw).unwrap();
    assert_eq!(single.price().pair(), &PairSymbol::from_static("BTC-USD"));

    let legacy_raw = r#"{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.07369061286875,"mid":1.07375,"ask":1.07380938713125,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381,"timestampMs":1797304381000,"generatedTsMs":1797304381068}"#;
    let legacy: LegacyPriceTick = serde_json::from_str(legacy_raw).unwrap();
    assert_eq!(legacy.from().as_str(), "EUR");
    assert_eq!(legacy.seconds_until_day_trading_toggle(), None);
  }

  #[test]
  fn rest_ohlc_and_depth_live_fixtures() {
    let req = OhlcRequest::new(
      PairSymbol::from_static("BTC-USD"),
      TimestampSec::new(1_733_961_600),
      TimestampSec::new(1_734_048_000),
      OhlcResolution::Min60,
    );
    let req_json = serde_json::to_string(&req).unwrap();
    assert!(req_json.contains(r#""fromTimestampSeconds":1733961600"#));
    assert!(req_json.contains(r#""resolution":"60""#));

    let ohlc_raw = r#"{
      "from": "BTC",
      "to": "USD",
      "data": [
        {"from": "BTC", "to": "USD", "open": 101191.11, "high": 101267.5, "low": 100641.24984993119, "close": 100826.35788006276, "time": 1733961600000}
      ],
      "lastRequestTimestamp": null,
      "cutoffTimestamps": []
    }"#;
    let ohlc: OhlcResponse = serde_json::from_str(ohlc_raw).unwrap();
    assert_eq!(ohlc.last_request_timestamp(), None);
    assert_eq!(ohlc.data()[0].time(), TimestampMs::new(1_733_961_600_000));

    let quote_raw = r#"{
      "pair": "BTC-USD",
      "sizeUsd": 10000,
      "mid": 45371.19235,
      "bid": {"price": 45352.001907620885, "impactBps": 4.22965352796425, "availableNotionalUsd": 139388.6285966818},
      "ask": {"price": 45390.38279237911, "impactBps": 4.22965352796425, "availableNotionalUsd": 112585.87076463646},
      "topOfBook": {"bid": 45352.44912523006, "ask": 45390.60430476994},
      "priceTimestampMs": 1797304380000
    }"#;
    let quote: DepthQuote = serde_json::from_str(quote_raw).unwrap();
    assert!(quote.is_ask_executable());
    assert!(quote.is_bid_executable());

    let ladder_raw = r#"{
      "pair": "BTC-USD",
      "mid": 45372.9178,
      "asks": [{"cumSizeUsd": 7500, "cumAvgPrice": 45391.76873126819, "impactBps": 4.15466586285752}],
      "bids": [{"cumSizeUsd": 7500, "cumAvgPrice": 45354.06686873181, "impactBps": 4.15466586285752}],
      "maxNotionalUsd": 150000,
      "availableNotionalUsd": {"bid": 139388.2250500735, "ask": 112584.44791886263},
      "openInterest": {"longUsd": 37415.55208113738, "shortUsd": 10611.774949926496, "capUsd": 150000},
      "topOfBook": {"bid": 45354.151511407494, "ask": 45391.6840885925},
      "priceTimestampMs": 1797304379000
    }"#;
    let ladder: DepthLadder = serde_json::from_str(ladder_raw).unwrap();
    assert_eq!(ladder.asks().len(), 1);
    assert_eq!(ladder.open_interest().cap_usd(), Decimal::from(150_000_u32));
  }

  #[test]
  fn rest_portfolio_trades_limits_orders_fixtures() {
    let trades_raw = r#"{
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
        "openPrice": 77498.43216816566,
        "stopLossPrice": 0,
        "takeProfitPrice": 147247.02111951474,
        "collateral": 49.2,
        "notionalInUsd": 492,
        "notionalInUnits": 0.006348515527803165,
        "leverage": 10,
        "openingFee": 0.8,
        "builder": "0x0000000000000000000000000000000000000000",
        "builderFee": 0,
        "closeInitiated": "0",
        "timestamp": "1787942238",
        "pair": {"id": "0", "from": "BTC", "to": "USD"},
        "markPrice": 78502.04,
        "unrealizedPnl": 6.371419,
        "fundingFee": 13.623657,
        "rolloverFee": 0.052166,
        "netPnl": -7.304404,
        "netPnlPercent": -14.846349,
        "netPnlAfterOpeningFee": -8.104404,
        "netPnlPercentAfterOpeningFee": -16.472365853658538,
        "netValue": 41.895596,
        "liquidationPrice": null
      }]
    }"#;
    let trades: TradesResponse = serde_json::from_str(trades_raw).unwrap();
    assert_eq!(trades.trades()[0].index(), TradeSlotIndex::new(3));
    assert_eq!(trades.trades()[0].liquidation_price(), None);
    assert_eq!(trades.trades()[0].trade_type(), &SubgraphOrderType::Market);

    let limits_raw = r#"{
      "trader": "0x609dfb78434525c766f439d61c205dff48c9a264",
      "chainId": 42161,
      "first": 100,
      "skip": 0,
      "count": 1,
      "limits": [{
        "id": "0x609dfb78434525c766f439d61c205dff48c9a264_2_0",
        "trader": "0x609dfb78434525c766f439d61c205dff48c9a264",
        "isActive": true,
        "isBuy": false,
        "isDayTrade": false,
        "limitType": "STOP",
        "openPrice": 1.16064,
        "stopLossPrice": 0,
        "takeProfitPrice": 0,
        "collateral": 302.77119,
        "notionalInUsd": 1513.85595,
        "notionalInUnits": 1304.3,
        "leverage": 50,
        "orderId": "2189730",
        "initiatedAt": "1788164716",
        "updatedAt": "1788164716",
        "pair": {"id": "2", "from": "EUR", "to": "USD"}
      }]
    }"#;
    let limits: LimitsResponse = serde_json::from_str(limits_raw).unwrap();
    assert_eq!(limits.limits()[0].limit_type(), &RestingLimitType::Stop);
    assert_eq!(
      limits.limits()[0].order_id(),
      Some(StringU64::new(2_189_730))
    );

    let orders_raw = r#"{
      "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
      "chainId": 421614,
      "first": 2,
      "skip": 0,
      "since": 0,
      "count": 2,
      "orders": [
        {
          "id": "159700",
          "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
          "tradeID": "153029",
          "limitID": "",
          "isBuy": true,
          "isPending": false,
          "isCancelled": false,
          "isDayTrade": false,
          "orderType": "Limit",
          "orderAction": "Liquidation",
          "cancelReason": "NONE",
          "price": 72918.39939919261,
          "priceAfterImpact": 72918.39939919261,
          "priceImpactP": 0.011855355977218282,
          "collateral": 98.9,
          "notionalInUsd": 989,
          "notionalInUnits": 0.012615354499126156,
          "leverage": 10,
          "closePercent": 0,
          "profitPercent": -69.877191,
          "totalProfitPercent": -100,
          "amountSentToTrader": 0,
          "fundingFee": 8.854367,
          "rolloverFee": 16.50003,
          "closeFee": 0,
          "liquidationFee": 4.437062,
          "devFee": 0,
          "vaultFee": 0,
          "oracleFee": 0,
          "builder": "0x0000000000000000000000000000000000000000",
          "builderFee": 0,
          "initiatedAt": "1794325459",
          "initiatedTx": "0x7c37a2615f2d038a6d57502f232f1ae50f50314a19be0338ff823cd6a686c71d",
          "initiatedBlock": "327914609",
          "executedAt": "1794325476",
          "executedTx": "0xf3b5d09ccb889a2aacf9bce5d79cb0251b221a07f8ebf0a0dcfdf5cee727e365",
          "executedBlock": "327914667",
          "pair": {"from": "BTC", "id": "0", "to": "USD"}
        },
        {
          "id": "151106",
          "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
          "tradeID": "150888",
          "orderType": "Limit",
          "orderAction": "Liquidation",
          "cancelReason": "",
          "isPending": false,
          "isCancelled": false,
          "isBuy": true,
          "price": 4511.405815742312,
          "builder": "",
          "executedAt": "1787933300",
          "executedTx": "0x7557adb054fb04cbb71833ad344bd7f2e2937ea9ab44b53bce21c885a7af1147",
          "pair": {"id": "5", "from": "XAU", "to": "USD"}
        }
      ]
    }"#;
    let orders: OrdersResponse = serde_json::from_str(orders_raw).unwrap();
    assert_eq!(orders.orders().len(), 2);
    assert_eq!(orders.orders()[0].cancel_reason(), Some(CancelReason::None));
    assert_eq!(orders.orders()[0].limit_id(), Some(""));
    assert_eq!(orders.orders()[0].order_action(), &OrderAction::Liquidation);
    assert_eq!(orders.orders()[1].cancel_reason(), None);
    assert_eq!(orders.orders()[1].builder(), None);
  }

  #[test]
  fn rest_onboard_and_order_intents_in_order_and_out_of_order() {
    let sig65 = EvmSignature65::from_rsv([0x12; 32], [0x34; 32], 27);
    let onboard_raw = std::format!(
      r#"{{
        "chainId": 42161,
        "partner": "0x1111111111111111111111111111111111111111",
        "delegation": {{
          "delegate": "0x5eB3960C3fd3274cD81fE5972e0de01084bDa325",
          "nonce": "0",
          "expiry": "1800000000",
          "signature": "{sig65}"
        }},
        "permit": {{
          "value": "115792089237316195423570985008687907853269984665640564039457584007913129639935",
          "nonce": "0",
          "deadline": "1800000000",
          "signature": "0xabcd"
        }}
      }}"#
    );
    let onboard_req: OnboardRequest = serde_json::from_str(&onboard_raw).unwrap();
    assert!(onboard_req.has_action());
    assert_eq!(onboard_req.permit().unwrap().value(), Uint256::MAX);

    let onboard_resp_raw = r#"{
      "status": "confirmed",
      "userOpHash": "0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7",
      "transactionHash": "0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279",
      "state": {
        "onboarded": true,
        "missing": [],
        "delegate": "0x32C06a3eC2A40DABf6A8f645f29321cB7236DAA3",
        "allowance": "115792089237316195423570985008687907853269984665640564039457584007913129639935"
      }
    }"#;
    let onboard_resp: OnboardResponse = serde_json::from_str(onboard_resp_raw).unwrap();
    assert!(onboard_resp.is_confirmed());
    assert_eq!(onboard_resp.state().unwrap().allowance(), Uint256::MAX);

    // OpenIntent with out-of-order JSON keys (intent BEFORE type!).
    let open_ooo = r#"{
      "intent": {
        "collateral": "50000000",
        "openPrice": "79680280000000000000000",
        "tp": "0",
        "sl": "0",
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "leverage": 1000,
        "pairIndex": 0,
        "buy": true,
        "isDayTrade": false,
        "builder": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "builderFee": 25,
        "slippageP": "100",
        "nonce": "84305382736775539472473887403939913494969546473727073051743279873203688380042",
        "deadline": "1787916350"
      },
      "signature": "0x3045022100abcdef",
      "chainId": 42161,
      "type": "open"
    }"#;
    let open_req: OrderIntentRequest = serde_json::from_str(open_ooo).unwrap();
    assert_eq!(open_req.kind(), OrderIntentKind::Open);
    let open_intent = open_req.intent().try_unwrap_open_ref().unwrap();
    assert_eq!(open_intent.builder_fee(), 25);
    assert_eq!(open_intent.slippage_p(), Uint256::from_u64(100));
    assert!(open_intent.validate_api_bounds().is_ok());

    let open_val = serde_json::to_value(&open_req).unwrap();
    assert_eq!(
      serde_json::from_value::<OrderIntentRequest>(open_val).unwrap(),
      open_req
    );

    // CloseIntent (slippageP is JSON integer uint32, NOT string!).
    let close_raw = r#"{
      "type": "close",
      "chainId": 42161,
      "intent": {
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "pairIndex": 0,
        "index": 1,
        "tradeId": "151066",
        "closePercentage": 10000,
        "marketPrice": "79547890000000000000000",
        "slippageP": 100,
        "nonce": "42",
        "deadline": "1787916350"
      },
      "signature": "0x3045022100abcdef"
    }"#;
    let close_req: OrderIntentRequest = serde_json::from_str(close_raw).unwrap();
    assert_eq!(close_req.kind(), OrderIntentKind::Close);
    let close_intent = close_req.intent().try_unwrap_close_ref().unwrap();
    assert_eq!(close_intent.slippage_p(), 100);
    assert_eq!(close_intent.close_percentage(), Bps4::FULL);
    assert_eq!(close_intent.trade_id(), &TradeId::from_static("151066"));

    // RemoveCollateralIntent with out-of-order keys.
    let rm_ooo = r#"{
      "intent": {
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "pairIndex": 0,
        "index": 1,
        "tradeId": "151066",
        "removeAmount": "2000000",
        "nonce": "99",
        "deadline": "1787916350"
      },
      "chainId": 421614,
      "signature": "0xdeadbeef",
      "type": "removeCollateral"
    }"#;
    let rm_req: OrderIntentRequest = serde_json::from_str(rm_ooo).unwrap();
    assert_eq!(rm_req.kind(), OrderIntentKind::RemoveCollateral);
    assert_eq!(rm_req.signature(), &HexBytes::from_static("0xdeadbeef"));

    let filled_resp: OrderIntentResponse = serde_json::from_str(
      r#"{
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
    )
    .unwrap();
    assert!(filled_resp.is_filled());
    assert_eq!(
      filled_resp.execution().unwrap().fill_price(),
      Some(Decimal::from_str_exact("79680.281023459830864072").unwrap())
    );

    let reverted_resp: OrderIntentResponse = serde_json::from_str(
      r#"{
        "status": "reverted",
        "userOpHash": "0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7",
        "transactionHash": "0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279",
        "reason": "NotDelegate"
      }"#,
    )
    .unwrap();
    assert!(!reverted_resp.is_filled());
    assert_eq!(reverted_resp.reason(), Some("NotDelegate"));
  }

  #[test]
  fn rest_subgraph_and_error_envelopes() {
    #[derive(Debug, PartialEq, Deserialize)]
    struct NonDefaultPayload {
      count: u32,
    }

    let sg_req = SubgraphRequest::new("{ pairs { id } }")
      .with_operation_name(Utf8Bytes::from_static("PairsQuery"));
    let sg_req_json = serde_json::to_string(&sg_req).unwrap();
    assert!(sg_req_json.contains("operationName"));

    // Proves SubgraphResponse<T> does NOT require T: Default when deserializing Option<T>.
    let sg_resp: SubgraphResponse<NonDefaultPayload> =
      serde_json::from_str(r#"{"data":{"count":83}}"#).unwrap();
    assert!(!sg_resp.has_errors());
    assert_eq!(sg_resp.data(), Some(&NonDefaultPayload { count: 83 }));

    let sg_err: SubgraphResponse<NonDefaultPayload> = serde_json::from_str(
      r#"{"errors":[{"message":"syntax error","locations":[{"line":1,"column":3}],"path":["pairs",0]}]}"#,
    )
    .unwrap();
    assert!(sg_err.has_errors());
    assert_eq!(sg_err.data(), None);

    // Framework error with Zod issues & 503 stale flag.
    let fw: BuilderApiErrorBody = serde_json::from_str(
      r#"{"error":"Bad Request","message":"Validation failed","issues":[{"code":"invalid_type","path":["pair"]}],"details":{"hint":"use BTC-USD"}}"#,
    )
    .unwrap();
    assert!(fw.is_framework());
    assert_eq!(fw.error(), "Bad Request");
    assert_eq!(fw.detail(), "Validation failed");
    let fw_inner: &BuilderFrameworkError = fw.try_unwrap_framework_ref().unwrap();
    assert_eq!(fw_inner.issues().unwrap().len(), 1);
    assert!(fw_inner.details().unwrap().is_object());

    let stale_503: BuilderApiErrorBody = serde_json::from_str(
      r#"{"error":"Service Unavailable","message":"Price feed is stale","stale":true}"#,
    )
    .unwrap();
    assert_eq!(
      stale_503.try_unwrap_framework_ref().unwrap().stale(),
      Some(true)
    );

    // OHLC 502 upstream proxy error without "message".
    let upstream: BuilderApiErrorBody =
      serde_json::from_str(r#"{"error":"Failed to reach OHLC upstream."}"#).unwrap();
    assert!(upstream.is_upstream_proxy());
    let up_inner: &BuilderUpstreamError = upstream.try_unwrap_upstream_proxy_ref().unwrap();
    assert_eq!(up_inner.error(), "Failed to reach OHLC upstream.");
    assert_eq!(upstream.detail(), "Failed to reach OHLC upstream.");

    let round_trip: BuilderApiErrorBody =
      serde_json::from_value(serde_json::to_value(&fw).unwrap()).unwrap();
    assert_eq!(round_trip, fw);
    assert_eq!(JsonValue::Null, serde_json::from_str("null").unwrap());
  }

  #[test]
  fn ws_price_stream_in_order_out_of_order_and_from_value() {
    #[cfg(target_has_atomic = "ptr")]
    {
      let sub = WsClientMessage::subscribe(ThinVec::from([PairSymbol::from_static("EUR-USD")]));
      let sub_json = serde_json::to_string(&sub).unwrap();
      assert_eq!(sub_json, r#"{"type":"subscribe","pairs":["EUR-USD"]}"#);
      assert_eq!(
        serde_json::from_str::<WsClientMessage>(&sub_json).unwrap(),
        sub
      );
    }
    #[cfg(not(target_has_atomic = "ptr"))]
    {
      let sub = WsClientMessage::subscribe(ThinVec::empty());
      let sub_json = serde_json::to_string(&sub).unwrap();
      assert_eq!(sub_json, r#"{"type":"subscribe","pairs":[]}"#);
      assert_eq!(
        serde_json::from_str::<WsClientMessage>(&sub_json).unwrap(),
        sub
      );
    }

    // Out-of-order client frame (pairs BEFORE type).
    let unsub_ooo: WsClientMessage =
      serde_json::from_str(r#"{"pairs":["BTC-USD"],"type":"unsubscribe"}"#).unwrap();
    assert!(unsub_ooo.is_unsubscribe());
    assert_eq!(unsub_ooo.pairs().len(), 1);

    // Snapshot with data & seq BEFORE type.
    let snapshot_ooo = r#"{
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
      }],
      "seq": {"BTC-USD": 41},
      "type": "snapshot"
    }"#;
    let snap: WsServerMessage = serde_json::from_str(snapshot_ooo).unwrap();
    assert!(snap.is_snapshot());
    let snap_frame = snap.try_unwrap_snapshot_ref().unwrap();
    assert_eq!(
      snap_frame.seq().get(&PairSymbol::from_static("BTC-USD")),
      Some(&41)
    );
    assert_eq!(snap_frame.data().len(), 1);
    assert_eq!(
      serde_json::from_value::<WsServerMessage>(serde_json::to_value(&snap).unwrap()).unwrap(),
      snap
    );

    // Tick with data & seq BEFORE type.
    let tick_ooo = r#"{
      "data": {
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
        "timestampSeconds": 1710000001
      },
      "seq": 42,
      "type": "tick"
    }"#;
    let tick: WsServerMessage = serde_json::from_str(tick_ooo).unwrap();
    assert!(tick.is_tick());
    assert_eq!(tick.try_unwrap_tick_ref().unwrap().seq(), 42);
    assert_eq!(
      serde_json::from_value::<WsServerMessage>(serde_json::to_value(&tick).unwrap()).unwrap(),
      tick
    );

    // Gap (out-of-order).
    let gap: WsServerMessage = serde_json::from_str(r#"{"dropped":17,"type":"gap"}"#).unwrap();
    assert_eq!(gap.try_unwrap_gap_ref().unwrap().dropped(), 17);

    // Ack with pairCount: null, 0, and 2 (out-of-order).
    let ack_null: WsServerMessage =
      serde_json::from_str(r#"{"pairCount":null,"for":"subscribe","type":"ack"}"#).unwrap();
    assert_eq!(ack_null.try_unwrap_ack_ref().unwrap().pair_count(), None);
    assert_eq!(
      ack_null.try_unwrap_ack_ref().unwrap().action(),
      WsAckFor::Subscribe
    );
    let ack_zero: WsServerMessage =
      serde_json::from_str(r#"{"type":"ack","for":"unsubscribe","pairCount":0}"#).unwrap();
    assert_eq!(ack_zero.try_unwrap_ack_ref().unwrap().pair_count(), Some(0));

    // Error (out-of-order).
    let err_msg: WsServerMessage = serde_json::from_str(
      r#"{"message":"cannot unsubscribe unfiltered stream","code":"no_filter","type":"error"}"#,
    )
    .unwrap();
    assert_eq!(
      err_msg.try_unwrap_error_ref().unwrap().code(),
      &WsErrorCode::NoFilter
    );
  }

  #[cfg(feature = "strict-serde")]
  #[test]
  fn strict_serde_rejects_unknown_fields_and_variants() {
    assert!(
      serde_json::from_str::<ServiceStatus>(
        r#"{"status":"ok","prices":{"pairs":1,"stale":false,"lastTickAt":1},"time":1,"extra":true}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderApiErrorBody>(
        r#"{"error":"Bad Request","message":"oops","extra":1}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsClientMessage>(
        r#"{"type":"subscribe","pairs":["BTC-USD"],"extra":1}"#
      )
      .is_err()
    );
    // Cross-variant field on WS frame (both before and after "type").
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"type":"gap","dropped":5,"seq":1}"#).is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"seq":1,"dropped":5,"type":"gap"}"#).is_err()
    );
    // Unknown field on OrderIntentRequest.
    assert!(
      serde_json::from_str::<OrderIntentRequest>(
        r#"{"type":"removeCollateral","chainId":42161,"signature":"0xab","extra":1,"intent":{"trader":"0x98279066957A9eAF627D33983409A548CF3e2207","pairIndex":0,"index":1,"tradeId":"1","removeAmount":"1","nonce":"1","deadline":"1800000000"}}"#
      )
      .is_err()
    );
    // Unknown open-enum variants rejected under strict-serde.
    assert!(serde_json::from_str::<AssetGroup>(r#""bonds""#).is_err());
    assert!(serde_json::from_str::<OrderAction>(r#""FutureAction""#).is_err());
    assert!(serde_json::from_str::<WsErrorCode>(r#""future_error""#).is_err());
    assert!(serde_json::from_str::<OhlcResolution>(r#""3""#).is_err());
  }

  #[cfg(not(feature = "strict-serde"))]
  #[test]
  fn non_strict_serde_accepts_unknown_fields_and_open_variants() {
    let status: ServiceStatus = serde_json::from_str(
      r#"{"status":"ok","prices":{"pairs":1,"stale":false,"lastTickAt":1},"time":1,"futureField":123}"#,
    )
    .unwrap();
    assert!(status.is_healthy());

    let gap: WsServerMessage =
      serde_json::from_str(r#"{"extra":true,"dropped":5,"type":"gap"}"#).unwrap();
    assert_eq!(gap.try_unwrap_gap_ref().unwrap().dropped(), 5);

    let err: BuilderApiErrorBody =
      serde_json::from_str(r#"{"error":"Bad Request","message":"oops","extra":1}"#).unwrap();
    assert!(err.is_framework());

    let group: AssetGroup = serde_json::from_str(r#""bonds""#).unwrap();
    assert!(group.is_other());
    assert_eq!(group.as_str(), "bonds");

    let ws_err: WsErrorCode = serde_json::from_str(r#""future_error""#).unwrap();
    assert!(ws_err.is_other());
  }

  #[test]
  fn serde_comprehensive_roundtrips_error_paths_and_buffers() {
    use core::fmt;
    use std::{collections::BTreeMap, string::String, vec::Vec};

    use serde::{
      Deserializer, Serialize,
      de::{
        Error as DeError, IgnoredAny, IntoDeserializer, Unexpected, Visitor,
        value::{
          BoolDeserializer, BytesDeserializer, CharDeserializer, Error as DeValErr,
          F64Deserializer, I64Deserializer, I128Deserializer, StrDeserializer, U64Deserializer,
          U128Deserializer,
        },
      },
    };

    use crate::utils::serde::{
      BufferedValue, opt_cancel_reason_or_empty, opt_string_u64_or_empty, opt_timestamp_sec_as_str,
      timestamp_sec_as_str,
    };

    enum SpecialDe {
      None,
      SomeU64(u64),
      SomeI64(i64),
      ByteBuf(Vec<u8>),
      NewtypeU64(u64),
      Unit,
      Reject,
    }

    impl<'de> Deserializer<'de> for SpecialDe {
      type Error = DeValErr;

      fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
          Self::None => visitor.visit_none(),
          Self::SomeU64(v) => visitor.visit_some(U64Deserializer::new(v)),
          Self::SomeI64(v) => visitor.visit_some(I64Deserializer::new(v)),
          Self::ByteBuf(v) => visitor.visit_byte_buf(v),
          Self::NewtypeU64(v) => visitor.visit_newtype_struct(U64Deserializer::new(v)),
          Self::Unit => visitor.visit_unit(),
          Self::Reject => Err(DeValErr::invalid_type(Unexpected::Other("test"), &visitor)),
        }
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
      }
    }

    // open_str_enum_impls! expecting & visit_string (via JSON Unicode escape).
    assert!(serde_json::from_str::<AssetGroup>("123").is_err());
    assert_eq!(
      serde_json::from_str::<AssetGroup>(r#""\u0063rypto""#).unwrap(),
      AssetGroup::Crypto
    );
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<AssetGroup>(r#""\u0062onds""#).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(
      serde_json::from_str::<AssetGroup>(r#""\u0062onds""#)
        .unwrap()
        .is_other()
    );

    // JsonValue serialize & deserialize every variant + error paths.
    let mut obj = BTreeMap::new();
    obj.insert(Utf8Bytes::from_static("n"), JsonValue::Null);
    obj.insert(Utf8Bytes::from_static("b"), JsonValue::Bool(true));
    obj.insert(Utf8Bytes::from_static("i"), JsonValue::I64(-5));
    obj.insert(Utf8Bytes::from_static("u"), JsonValue::U64(7));
    obj.insert(
      Utf8Bytes::from_static("d"),
      JsonValue::Decimal(Decimal::from_str_exact("1.25").unwrap()),
    );
    obj.insert(
      Utf8Bytes::from_static("s"),
      JsonValue::Str(Utf8Bytes::from_static("hi")),
    );
    obj.insert(
      Utf8Bytes::from_static("a"),
      JsonValue::Array(ThinVec::from_slice(&[JsonValue::Bool(false)])),
    );
    let root = JsonValue::Object(obj);
    let encoded_json = serde_json::to_string(&root).unwrap();
    assert!(encoded_json.contains("\"n\":null"));
    assert!(encoded_json.contains("\"b\":true"));
    assert!(encoded_json.contains("\"i\":-5"));
    assert!(encoded_json.contains("\"u\":7"));

    let decoded_json: JsonValue =
      serde_json::from_str(r#"{"a":true,"b":-5,"c":7,"d":1.25,"e":null,"f":"s"}"#).unwrap();
    assert!(decoded_json.is_object());
    assert_eq!(
      JsonValue::deserialize(SpecialDe::None).unwrap(),
      JsonValue::Null
    );
    assert_eq!(
      JsonValue::deserialize(SpecialDe::SomeU64(9)).unwrap(),
      JsonValue::U64(9)
    );
    assert!(JsonValue::deserialize(SpecialDe::Reject).is_err());
    assert!(JsonValue::deserialize(F64Deserializer::<DeValErr>::new(f64::NAN)).is_err());
    assert!(JsonValue::deserialize(F64Deserializer::<DeValErr>::new(1e30_f64)).is_err());
    assert_eq!(
      JsonValue::deserialize(F64Deserializer::<DeValErr>::new(1.25)).unwrap(),
      JsonValue::Decimal(Decimal::from_str_exact("1.25").unwrap())
    );

    // BuilderApiErrorBody UpstreamProxy accessors, serialize, expecting, duplicates, missing message.
    let upstream = BuilderApiErrorBody::UpstreamProxy(BuilderUpstreamError::new("proxy down"));
    assert_eq!(upstream.error(), "proxy down");
    assert_eq!(
      serde_json::to_string(&upstream).unwrap(),
      r#"{"error":"proxy down"}"#
    );
    assert!(serde_json::from_str::<BuilderApiErrorBody>("123").is_err());
    assert!(serde_json::from_str::<BuilderApiErrorBody>(r#"{"error":"a","error":"b"}"#).is_err());
    assert!(
      serde_json::from_str::<BuilderApiErrorBody>(r#"{"error":"a","message":"m1","message":"m2"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderApiErrorBody>(
        r#"{"error":"a","message":"m","issues":[],"issues":[]}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderApiErrorBody>(
        r#"{"error":"a","message":"m","details":null,"details":null}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderApiErrorBody>(
        r#"{"error":"a","message":"m","stale":true,"stale":false}"#
      )
      .is_err()
    );
    assert!(serde_json::from_str::<BuilderApiErrorBody>(r#"{"error":"a","stale":true}"#).is_err());

    // PriceTick negative toggle & LegacyPriceTick positive toggle.
    let neg_tick: PriceTick = serde_json::from_str(
      r#"{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":1,"mid":1,"ask":1,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1}"#,
    )
    .unwrap();
    assert_eq!(neg_tick.seconds_until_day_trading_toggle(), None);

    let pos_legacy: LegacyPriceTick = serde_json::from_str(
      r#"{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","bid":1,"mid":1,"ask":1,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":120,"from":"BTC","to":"USD","timestampSeconds":1}"#,
    )
    .unwrap();
    assert_eq!(pos_legacy.seconds_until_day_trading_toggle(), Some(120));

    // SubgraphResponse::into_parts.
    let sg: SubgraphResponse<u32> = serde_json::from_str(r#"{"data":7}"#).unwrap();
    assert_eq!(sg.into_parts(), (Some(7), None));

    // OrderIntentRequest: in-order open/removeCollateral, out-of-order close, serialize close &
    // removeCollateral, expecting, duplicate fields, missing intent.
    let open_in_order = r#"{
      "type": "open",
      "chainId": 42161,
      "intent": {
        "collateral": "50000000",
        "openPrice": "79680280000000000000000",
        "tp": "0",
        "sl": "0",
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "leverage": 1000,
        "pairIndex": 0,
        "buy": true,
        "isDayTrade": false,
        "builder": "0x0000000000000000000000000000000000000000",
        "builderFee": 0,
        "slippageP": "100",
        "nonce": "42",
        "deadline": "1787916350"
      },
      "signature": "0xabcd"
    }"#;
    assert_eq!(
      serde_json::from_str::<OrderIntentRequest>(open_in_order)
        .unwrap()
        .kind(),
      OrderIntentKind::Open
    );

    let close_ooo = r#"{
      "intent": {
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "pairIndex": 0,
        "index": 1,
        "tradeId": "151066",
        "closePercentage": 10000,
        "marketPrice": "79547890000000000000000",
        "slippageP": 100,
        "nonce": "42",
        "deadline": "1787916350"
      },
      "chainId": 42161,
      "signature": "0xabcd",
      "type": "close"
    }"#;
    let close_req: OrderIntentRequest = serde_json::from_str(close_ooo).unwrap();
    assert_eq!(
      serde_json::from_str::<OrderIntentRequest>(&serde_json::to_string(&close_req).unwrap())
        .unwrap(),
      close_req
    );

    let rm_in_order = r#"{
      "type": "removeCollateral",
      "chainId": 421614,
      "intent": {
        "trader": "0x98279066957A9eAF627D33983409A548CF3e2207",
        "pairIndex": 0,
        "index": 1,
        "tradeId": "151066",
        "removeAmount": "2000000",
        "nonce": "99",
        "deadline": "1787916350"
      },
      "signature": "0xdeadbeef"
    }"#;
    let rm_req: OrderIntentRequest = serde_json::from_str(rm_in_order).unwrap();
    assert_eq!(
      serde_json::from_str::<OrderIntentRequest>(&serde_json::to_string(&rm_req).unwrap()).unwrap(),
      rm_req
    );

    assert!(serde_json::from_str::<OrderIntentRequest>("123").is_err());
    assert!(
      serde_json::from_str::<OrderIntentRequest>(r#"{"type":"open","type":"close"}"#).is_err()
    );
    assert!(
      serde_json::from_str::<OrderIntentRequest>(r#"{"chainId":42161,"chainId":42161}"#).is_err()
    );
    assert!(serde_json::from_str::<OrderIntentRequest>(r#"{"intent":{},"intent":{}}"#).is_err());
    assert!(
      serde_json::from_str::<OrderIntentRequest>(r#"{"signature":"0xab","signature":"0xcd"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<OrderIntentRequest>(
        r#"{"type":"open","chainId":42161,"signature":"0xab"}"#
      )
      .is_err()
    );

    // WS wire_type, serialize Gap/Ack/Error, expecting, duplicates, missing fields, unknown variants.
    let gap_msg: WsServerMessage = serde_json::from_str(r#"{"type":"gap","dropped":3}"#).unwrap();
    let ack_msg: WsServerMessage =
      serde_json::from_str(r#"{"type":"ack","for":"subscribe","pairCount":1}"#).unwrap();
    let err_msg: WsServerMessage =
      serde_json::from_str(r#"{"type":"error","code":"malformed","message":"bad"}"#).unwrap();
    let snap_msg: WsServerMessage =
      serde_json::from_str(r#"{"type":"snapshot","seq":{},"data":[]}"#).unwrap();
    let tick_msg: WsServerMessage = serde_json::from_str(
      r#"{"type":"tick","seq":1,"data":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":1,"mid":1,"ask":1,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1}}"#,
    )
    .unwrap();
    assert_eq!(snap_msg.wire_type(), "snapshot");
    assert_eq!(tick_msg.wire_type(), "tick");
    assert_eq!(gap_msg.wire_type(), "gap");
    assert_eq!(ack_msg.wire_type(), "ack");
    assert_eq!(err_msg.wire_type(), "error");
    assert_eq!(
      serde_json::from_str::<WsServerMessage>(&serde_json::to_string(&gap_msg).unwrap()).unwrap(),
      gap_msg
    );
    assert_eq!(
      serde_json::from_str::<WsServerMessage>(&serde_json::to_string(&ack_msg).unwrap()).unwrap(),
      ack_msg
    );
    assert_eq!(
      serde_json::from_str::<WsServerMessage>(&serde_json::to_string(&err_msg).unwrap()).unwrap(),
      err_msg
    );

    assert!(serde_json::from_str::<WsClientMessage>("123").is_err());
    assert!(
      serde_json::from_str::<WsClientMessage>(r#"{"type":"subscribe","type":"unsubscribe"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsClientMessage>(r#"{"type":"subscribe","pairs":[],"pairs":[]}"#)
        .is_err()
    );
    assert!(serde_json::from_str::<WsClientMessage>(r#"{"type":"ping","pairs":[]}"#).is_err());

    assert!(serde_json::from_str::<WsServerMessage>("123").is_err());
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"type":"gap","type":"ack"}"#).is_err());
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"seq":1,"seq":2,"type":"tick"}"#).is_err());
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"data":[],"data":[],"type":"snapshot"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"dropped":1,"dropped":2,"type":"gap"}"#).is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(
        r#"{"for":"subscribe","for":"unsubscribe","type":"ack"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"pairCount":1,"pairCount":2,"type":"ack"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(
        r#"{"code":"malformed","code":"no_filter","type":"error"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsServerMessage>(r#"{"message":"a","message":"b","type":"error"}"#)
        .is_err()
    );
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"type":"snapshot","data":[]}"#).is_err());
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"type":"snapshot","seq":{}}"#).is_err());
    assert!(
      serde_json::from_str::<WsServerMessage>(
        r#"{"type":"tick","data":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":1,"mid":1,"ask":1,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1}}"#
      )
      .is_err()
    );
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"type":"tick","seq":1}"#).is_err());
    assert!(serde_json::from_str::<WsServerMessage>(r#"{"type":"unknown_frame"}"#).is_err());

    #[cfg(feature = "strict-serde")]
    {
      for bad in [
        r#"{"type":"gap","data":[]}"#,
        r#"{"type":"ack","dropped":1}"#,
        r#"{"type":"gap","for":"subscribe"}"#,
        r#"{"type":"gap","pairCount":1}"#,
        r#"{"type":"gap","code":"malformed"}"#,
        r#"{"type":"gap","message":"hi"}"#,
        r#"{"type":"snapshot","extra":1}"#,
        r#"{"type":"tick","extra":1}"#,
        r#"{"type":"ack","extra":1}"#,
        r#"{"type":"error","extra":1}"#,
        r#"{"type":"bogus","extra":1}"#,
        r#"{"extra":1,"type":"gap","dropped":1}"#,
        r#"{"data":[],"dropped":1,"type":"gap"}"#,
        r#"{"seq":1,"for":"subscribe","type":"ack"}"#,
        r#"{"data":[],"for":"subscribe","type":"ack"}"#,
        r#"{"seq":1,"code":"malformed","message":"x","type":"error"}"#,
        r#"{"data":[],"code":"malformed","message":"x","type":"error"}"#,
      ] {
        assert!(
          serde_json::from_str::<WsServerMessage>(bad).is_err(),
          "expected err for {bad}"
        );
      }
    }

    // utils/serde.rs: TradesResponse & OrdersResponse round-trips + direct helper unit tests.
    let trades_json = r#"{
      "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
      "chainId": 421614,
      "first": 10,
      "skip": 0,
      "count": 1,
      "trades": [{
        "id": "1",
        "tradeID": "1",
        "tradeType": "Market",
        "index": "3",
        "trader": "0x98279066957a9eaf627d33983409a548cf3e2207",
        "isBuy": true,
        "isOpen": true,
        "isDayTrade": false,
        "closeInitiated": "0",
        "timestamp": "1787942238",
        "pair": {"id": "0", "from": "BTC", "to": "USD"}
      }]
    }"#;
    let trades_val: TradesResponse = serde_json::from_str(trades_json).unwrap();
    let trades_rt: TradesResponse =
      serde_json::from_str(&serde_json::to_string(&trades_val).unwrap()).unwrap();
    assert_eq!(trades_rt, trades_val);

    // schedules_map errors: expecting, invalid key, duplicate key.
    assert!(
      serde_json::from_str::<MarketHoursResponse>(
        r#"{"schedules":123,"markets":{},"lastUpdated":"2026-01-01T00:00:00Z"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<MarketHoursResponse>(
        r#"{"schedules":{"abc":{"id":1}},"markets":{},"lastUpdated":"2026-01-01T00:00:00Z"}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<MarketHoursResponse>(
        r#"{"schedules":{"1":{"id":1},"1":{"id":1}},"markets":{},"lastUpdated":"2026-01-01T00:00:00Z"}"#
      )
      .is_err()
    );

    // Direct tests for utils::serde helper modules.
    assert!(timestamp_sec_as_str::deserialize(BoolDeserializer::<DeValErr>::new(true)).is_err());
    assert_eq!(
      timestamp_sec_as_str::deserialize(I64Deserializer::<DeValErr>::new(-5)).unwrap(),
      TimestampSec::new(-5)
    );
    assert_eq!(
      timestamp_sec_as_str::deserialize(U64Deserializer::<DeValErr>::new(100)).unwrap(),
      TimestampSec::new(100)
    );
    assert!(timestamp_sec_as_str::deserialize(U64Deserializer::<DeValErr>::new(u64::MAX)).is_err());
    assert!(
      timestamp_sec_as_str::deserialize(StrDeserializer::<DeValErr>::new("not-a-ts")).is_err()
    );

    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct OptHelpers {
      #[serde(with = "crate::utils::serde::opt_timestamp_sec_as_str")]
      ts: Option<TimestampSec>,
      #[serde(with = "crate::utils::serde::opt_string_u64_or_empty")]
      id: Option<StringU64>,
      #[serde(with = "crate::utils::serde::opt_evm_address_or_empty")]
      addr: Option<EvmAddress>,
      #[serde(with = "crate::utils::serde::opt_tx_hash_or_empty")]
      tx: Option<TxHash>,
      #[serde(with = "crate::utils::serde::opt_cancel_reason_or_empty")]
      reason: Option<CancelReason>,
    }

    let filled_helpers = OptHelpers {
      ts: Some(TimestampSec::new(1_800_000_000)),
      id: Some(StringU64::new(42)),
      addr: Some(EvmAddress::ZERO),
      tx: Some(TxHash::ZERO),
      reason: Some(CancelReason::Slippage),
    };
    let filled_s = serde_json::to_string(&filled_helpers).unwrap();
    assert_eq!(
      serde_json::from_str::<OptHelpers>(&filled_s).unwrap(),
      filled_helpers
    );

    let empty_helpers = OptHelpers {
      ts: None,
      id: None,
      addr: None,
      tx: None,
      reason: None,
    };
    let empty_s = serde_json::to_string(&empty_helpers).unwrap();
    assert_eq!(
      serde_json::from_str::<OptHelpers>(&empty_s).unwrap(),
      empty_helpers
    );
    assert_eq!(
      serde_json::from_str::<OptHelpers>(r#"{"ts":"","id":"","addr":"","tx":"","reason":""}"#)
        .unwrap(),
      empty_helpers
    );

    assert!(opt_string_u64_or_empty::deserialize(BoolDeserializer::<DeValErr>::new(true)).is_err());
    assert_eq!(
      opt_string_u64_or_empty::deserialize(SpecialDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_string_u64_or_empty::deserialize(SpecialDe::Unit).unwrap(),
      None
    );
    assert_eq!(
      opt_string_u64_or_empty::deserialize(SpecialDe::SomeU64(200)).unwrap(),
      Some(StringU64::new(200))
    );
    assert_eq!(
      opt_string_u64_or_empty::deserialize(SpecialDe::SomeI64(200)).unwrap(),
      Some(StringU64::new(200))
    );
    assert!(opt_string_u64_or_empty::deserialize(SpecialDe::SomeI64(-1)).is_err());
    assert!(
      opt_string_u64_or_empty::deserialize(StrDeserializer::<DeValErr>::new("not-u64")).is_err()
    );

    assert!(
      opt_timestamp_sec_as_str::deserialize(BoolDeserializer::<DeValErr>::new(true)).is_err()
    );
    assert_eq!(
      opt_timestamp_sec_as_str::deserialize(SpecialDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_timestamp_sec_as_str::deserialize(SpecialDe::Unit).unwrap(),
      None
    );
    assert_eq!(
      opt_timestamp_sec_as_str::deserialize(SpecialDe::SomeI64(-10)).unwrap(),
      Some(TimestampSec::new(-10))
    );
    assert_eq!(
      opt_timestamp_sec_as_str::deserialize(SpecialDe::SomeU64(200)).unwrap(),
      Some(TimestampSec::new(200))
    );

    assert!(
      opt_cancel_reason_or_empty::deserialize(BoolDeserializer::<DeValErr>::new(true)).is_err()
    );
    assert_eq!(
      opt_cancel_reason_or_empty::deserialize(SpecialDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_cancel_reason_or_empty::deserialize(SpecialDe::Unit).unwrap(),
      None
    );
    assert!(
      opt_cancel_reason_or_empty::deserialize(StrDeserializer::<DeValErr>::new("BAD")).is_err()
    );
    assert_eq!(
      opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeI64(2)).unwrap(),
      Some(CancelReason::MarketClosed)
    );
    assert!(opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeI64(-1)).is_err());
    assert_eq!(
      opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeU64(3)).unwrap(),
      Some(CancelReason::Slippage)
    );
    assert!(opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeU64(300)).is_err());
    #[cfg(feature = "strict-serde")]
    {
      assert!(opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeI64(99)).is_err());
      assert!(opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeU64(99)).is_err());
    }
    #[cfg(not(feature = "strict-serde"))]
    {
      assert_eq!(
        opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeI64(99)).unwrap(),
        Some(CancelReason::Other(99))
      );
      assert_eq!(
        opt_cancel_reason_or_empty::deserialize(SpecialDe::SomeU64(99)).unwrap(),
        Some(CancelReason::Other(99))
      );
    }

    // BufferedValue & BufferedDeserializer exhaustive coverage.
    assert!(BufferedValue::deserialize(SpecialDe::Reject).is_err());
    assert_eq!(
      BufferedValue::deserialize(I128Deserializer::<DeValErr>::new(-123))
        .unwrap()
        .deserialize_into::<i128, DeValErr>()
        .unwrap(),
      -123
    );
    assert_eq!(
      BufferedValue::deserialize(U128Deserializer::<DeValErr>::new(456))
        .unwrap()
        .deserialize_into::<u128, DeValErr>()
        .unwrap(),
      456
    );
    assert_eq!(
      BufferedValue::deserialize(CharDeserializer::<DeValErr>::new('z'))
        .unwrap()
        .deserialize_into::<char, DeValErr>()
        .unwrap(),
      'z'
    );

    #[derive(Debug, PartialEq, Eq)]
    struct RawBytes(Vec<u8>);

    impl<'de> Deserialize<'de> for RawBytes {
      fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RawBytesVisitor;

        impl Visitor<'_> for RawBytesVisitor {
          type Value = RawBytes;

          fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("byte buffer")
          }

          fn visit_byte_buf<E: DeError>(self, v: Vec<u8>) -> Result<Self::Value, E> {
            Ok(RawBytes(v))
          }
        }

        deserializer.deserialize_byte_buf(RawBytesVisitor)
      }
    }

    assert_eq!(
      BufferedValue::deserialize(BytesDeserializer::<DeValErr>::new(b"ab"))
        .unwrap()
        .deserialize_into::<RawBytes, DeValErr>()
        .unwrap(),
      RawBytes(b"ab".to_vec())
    );
    assert_eq!(
      BufferedValue::deserialize(SpecialDe::ByteBuf(b"cd".to_vec()))
        .unwrap()
        .deserialize_into::<RawBytes, DeValErr>()
        .unwrap(),
      RawBytes(b"cd".to_vec())
    );
    assert_eq!(
      BufferedValue::deserialize(SpecialDe::None)
        .unwrap()
        .deserialize_into::<Option<u32>, DeValErr>()
        .unwrap(),
      None
    );
    assert!(
      BufferedValue::deserialize(SpecialDe::Unit)
        .unwrap()
        .deserialize_into::<(), DeValErr>()
        .is_ok()
    );
    assert_eq!(
      BufferedValue::deserialize(SpecialDe::SomeU64(9))
        .unwrap()
        .deserialize_into::<Option<u32>, DeValErr>()
        .unwrap(),
      Some(9)
    );

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    struct NewtypeWrap(u32);

    assert_eq!(
      BufferedValue::deserialize(SpecialDe::NewtypeU64(11))
        .unwrap()
        .deserialize_into::<NewtypeWrap, DeValErr>()
        .unwrap(),
      NewtypeWrap(11)
    );

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    enum SampleEnum {
      Unit,
      Wrapped(u32),
    }

    assert_eq!(
      BufferedValue::Str(String::from("Unit"))
        .deserialize_into::<SampleEnum, DeValErr>()
        .unwrap(),
      SampleEnum::Unit
    );
    assert_eq!(
      BufferedValue::Map(std::vec![(
        BufferedValue::Str(String::from("Wrapped")),
        BufferedValue::U64(7),
      )])
      .deserialize_into::<SampleEnum, DeValErr>()
      .unwrap(),
      SampleEnum::Wrapped(7)
    );
    assert!(
      BufferedValue::U64(9)
        .deserialize_into::<SampleEnum, DeValErr>()
        .is_err()
    );
    assert!(
      BufferedValue::U64(9)
        .deserialize_into::<IgnoredAny, DeValErr>()
        .is_ok()
    );
    let bool_de = <BufferedValue as IntoDeserializer<'_, DeValErr>>::into_deserializer(
      BufferedValue::Bool(true),
    );
    assert!(bool::deserialize(bool_de).unwrap());
  }
}
