//! Sanitized offline regression fixtures captured from live Ostium Mainnet and Testnet wire
//! responses, decoded through `ostiumcurl-proto` operations and `WsPriceSession` under both
//! `serde` and `strict-serde`.

#![cfg(all(feature = "std", feature = "serde"))]

use ostiumcurl::{
  proto::{
    HttpOperation, SerdeJson, WsPriceEvent, WsPriceSession, WsPriceSessionConfig,
    http::portfolio::{GetLimits, GetOrders},
  },
  types::{
    CancelReason, ChainId, EvmAddress, OrderAction, PairSymbol, RestingLimitType, StringU64,
    SubgraphOrderType, WsAckFor,
  },
};

fn placeholder_trader() -> EvmAddress {
  EvmAddress::from_hex("0x1111111111111111111111111111111111111111").unwrap()
}

#[test]
fn live_fixture_limits_empty_and_populated_order_id() {
  let codec = SerdeJson;
  let op = GetLimits::new(placeholder_trader()).with_chain_id(ChainId::ArbitrumOne);
  let body = br#"{
    "trader": "0x1111111111111111111111111111111111111111",
    "chainId": 42161,
    "first": 10,
    "skip": 0,
    "count": 2,
    "limits": [
      {
        "id": "0x1111111111111111111111111111111111111111_7_1",
        "trader": "0x1111111111111111111111111111111111111111",
        "isActive": true,
        "isBuy": false,
        "isDayTrade": false,
        "limitType": "LIMIT",
        "openPrice": 109,
        "stopLossPrice": 0,
        "takeProfitPrice": 0,
        "collateral": 20,
        "notionalInUsd": 400,
        "notionalInUnits": 0,
        "leverage": 20,
        "orderId": "",
        "uniqueId": "445734408_2",
        "block": "445734408",
        "executionStarted": "0",
        "initiatedAt": "1774499982",
        "updatedAt": "0",
        "pair": {"from": "CL", "id": "7", "to": "USD"}
      },
      {
        "id": "0x1111111111111111111111111111111111111111_2_0",
        "trader": "0x1111111111111111111111111111111111111111",
        "isActive": true,
        "isBuy": true,
        "isDayTrade": true,
        "limitType": "STOP",
        "openPrice": 1.16064,
        "stopLossPrice": 0,
        "takeProfitPrice": 0,
        "collateral": 50,
        "notionalInUsd": 500,
        "notionalInUnits": 430.79,
        "leverage": 10,
        "orderId": "2237949",
        "uniqueId": "445734500_1",
        "block": "445734500",
        "executionStarted": "0",
        "initiatedAt": "1774500000",
        "updatedAt": "1774500010",
        "pair": {"from": "EUR", "id": "2", "to": "USD"}
      }
    ]
  }"#;

  let decoded = op.decode(200, body, &codec).unwrap();
  assert_eq!(decoded.limits().len(), 2);
  assert_eq!(decoded.limits()[0].limit_type(), &RestingLimitType::Limit);
  assert_eq!(decoded.limits()[0].order_id(), None);
  assert_eq!(decoded.limits()[1].limit_type(), &RestingLimitType::Stop);
  assert_eq!(
    decoded.limits()[1].order_id(),
    Some(StringU64::new(2_237_949))
  );
}

#[test]
fn live_fixture_orders_timeout_and_top_up_collateral() {
  let codec = SerdeJson;
  let op = GetOrders::new(placeholder_trader()).with_chain_id(ChainId::ArbitrumOne);
  let body = br#"{
    "trader": "0x1111111111111111111111111111111111111111",
    "chainId": 42161,
    "since": 0,
    "first": 20,
    "skip": 0,
    "count": 2,
    "orders": [
      {
        "id": "1",
        "trader": "0x1111111111111111111111111111111111111111",
        "tradeID": "1",
        "limitID": "",
        "isBuy": false,
        "isPending": false,
        "isCancelled": true,
        "isDayTrade": false,
        "orderType": "Market",
        "orderAction": "Open",
        "cancelReason": "TIMEOUT",
        "price": 1.11668,
        "priceAfterImpact": 0,
        "priceImpactP": 0,
        "collateral": 8,
        "notionalInUsd": 1600,
        "notionalInUnits": 0,
        "leverage": 200,
        "closePercent": 0,
        "profitPercent": 0,
        "totalProfitPercent": 0,
        "amountSentToTrader": 0,
        "fundingFee": 0,
        "rolloverFee": 0,
        "closeFee": 0,
        "liquidationFee": 0,
        "devFee": 0,
        "vaultFee": 0,
        "oracleFee": 0,
        "builder": "0x0000000000000000000000000000000000000000",
        "builderFee": 0,
        "initiatedAt": "1724754096",
        "initiatedTx": "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "initiatedBlock": "247218292",
        "executedAt": "1724754510",
        "executedTx": "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "executedBlock": "247219944",
        "pair": {"from": "EUR", "id": "2", "to": "USD"}
      },
      {
        "id": "topup-0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc-1",
        "trader": "0x1111111111111111111111111111111111111111",
        "tradeID": "2192721",
        "limitID": "",
        "isBuy": false,
        "isPending": false,
        "isCancelled": false,
        "isDayTrade": false,
        "orderType": "TOP_UP_COLLATERAL",
        "orderAction": "TopUpCollateral",
        "cancelReason": "NONE",
        "price": 0,
        "priceAfterImpact": 0,
        "priceImpactP": 0,
        "collateral": 43.523761,
        "notionalInUsd": 0,
        "notionalInUnits": 0,
        "leverage": 19.83,
        "closePercent": 0,
        "profitPercent": 0,
        "totalProfitPercent": 0,
        "amountSentToTrader": 0,
        "fundingFee": 0,
        "rolloverFee": 0,
        "closeFee": 0,
        "liquidationFee": 0,
        "devFee": 0,
        "vaultFee": 0,
        "oracleFee": 0,
        "builder": "0x0000000000000000000000000000000000000000",
        "builderFee": 0,
        "initiatedAt": "1788834265",
        "initiatedTx": "0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        "initiatedBlock": "502877350",
        "executedAt": "1788834265",
        "executedTx": "0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        "executedBlock": "502877350",
        "pair": {"from": "USD", "id": "4", "to": "JPY"}
      }
    ]
  }"#;

  let decoded = op.decode(200, body, &codec).unwrap();
  assert_eq!(decoded.orders().len(), 2);

  let timed_out = &decoded.orders()[0];
  assert!(timed_out.is_cancelled());
  assert_eq!(timed_out.cancel_reason(), Some(CancelReason::Timeout));
  assert_eq!(CancelReason::Timeout.as_u8(), None);

  let top_up = &decoded.orders()[1];
  assert_eq!(top_up.order_type(), &SubgraphOrderType::TopUpCollateral);
  assert_eq!(top_up.order_action(), &OrderAction::TopUpCollateral);
  assert_eq!(top_up.cancel_reason(), Some(CancelReason::None));
}

#[test]
fn live_fixture_ws_snapshot_ack_and_tick_frames() {
  let codec = SerdeJson;
  let btc = PairSymbol::from_static("BTC-USD");
  let eth = PairSymbol::from_static("ETH-USD");
  let mut session =
    WsPriceSession::filtered(WsPriceSessionConfig::default(), core::slice::from_ref(&btc));
  session.on_connected(0);
  assert_eq!(session.poll_event(), Some(WsPriceEvent::Connected));

  session
    .on_text_frame(
      10,
      r#"{"type":"snapshot","seq":{"BTC-USD":546103},"data":[{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":49360.22950085,"mid":49380.604,"ask":49400.97849915,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1798216640,"timestampMs":1798216640000,"generatedTsMs":1798216640055}]}"#,
      &codec,
    )
    .unwrap();
  assert!(matches!(
    session.poll_event(),
    Some(WsPriceEvent::Snapshot(_))
  ));

  assert!(
    session
      .subscribe(core::slice::from_ref(&eth), &codec)
      .unwrap()
  );
  session
    .on_text_frame(
      20,
      r#"{"type":"ack","for":"subscribe","pairCount":2}"#,
      &codec,
    )
    .unwrap();
  let Some(WsPriceEvent::Ack(ack)) = session.poll_event() else {
    panic!("expected subscribe Ack");
  };
  assert_eq!(ack.action(), WsAckFor::Subscribe);
  assert_eq!(ack.pair_count(), Some(2));

  session
    .on_text_frame(
      30,
      r#"{"type":"tick","seq":546104,"data":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":49360.69348937575,"mid":49381.06818,"ask":49401.442870624254,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1798216641,"timestampMs":1798216641000,"generatedTsMs":1798216641061}}"#,
      &codec,
    )
    .unwrap();
  assert!(matches!(session.poll_event(), Some(WsPriceEvent::Tick(_))));
  assert!(!session.resync_needed());
  assert_eq!(session.price_cache().last_sequence(&btc), Some(546_104));
}
