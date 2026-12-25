#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  str::FromStr,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use ostiumcurl::transport::HttpClientOptions;
use ostiumcurl::{
  FailedResponse,
  http::{AsyncHttpClient, HttpClientError, SyncHttpClient, build_raw_request},
  proto::{
    AuthRequirement, DecodeError, DefaultJsonCodec, EncodeError, EncodedBody, EncodedRequest,
    EndpointHost, EndpointOptions, Endpoints, HttpMethod, JsonCodec, RateLimitBucket, WsPriceEvent,
    WsPriceSessionConfig, WsProtocolError,
    http::{
      market::{
        GetDepthLadder, GetDepthQuote, GetLegacyLatestPrice, GetLegacyLatestPrices, GetMarketHours,
        GetPairPrice, GetPairs, GetPrices, GetStatus, PostOhlc,
      },
      orders::{PostOnboard, PostOrderIntent},
      portfolio::{GetLimits, GetOrders, GetTrades, PostSubgraphQuery},
    },
    ws::HeartbeatConfig,
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version, header::CONTENT_TYPE},
  },
  types::{
    ChainId, Decimal, EvmAddress, EvmSignature65, HexBytes, JsonValue, Leverage2, OhlcResolution,
    OrderAction, PairId, PairSymbol, Price18, TimestampSec, Uint256, UsdcAmount6, Utf8Bytes,
    WsAckFor, WsErrorCode,
    rest::{
      ohlc::OhlcRequest,
      orders::{DelegationPayload, OnboardRequest, OpenIntent, OrderIntentRequest, PermitPayload},
      prices::PricesResponse,
      subgraph::SubgraphRequest,
    },
  },
  ws::{AsyncWsClient, SyncWsClient, WsClientOptions},
};

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockErr(&'static str);

impl fmt::Display for MockErr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

impl std::error::Error for MockErr {}

#[derive(Debug)]
struct MockHttp {
  requests: Mutex<Vec<RawHttpRequest>>,
  responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
}

impl MockHttp {
  fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
    Self {
      requests: Mutex::new(Vec::new()),
      responses: Mutex::new(responses.into()),
    }
  }
}

impl SyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.requests.lock().unwrap().push(request);
    self
      .responses
      .lock()
      .unwrap()
      .pop_front()
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
  }
}

fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    HeaderMap::new(),
    body.to_vec(),
  )
}

fn raw_response_with_req_id(status: u16, req_id: &'static str, body: &[u8]) -> RawHttpResponse {
  let mut headers = HeaderMap::new();
  headers.insert(
    HeaderName::from_static("x-request-id"),
    HeaderValue::from_static(req_id),
  );
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    headers,
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  seen_timeouts: Vec<Option<Duration>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      seen_timeouts: Vec::new(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.seen_timeouts.push(timeout);
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
    self.closed = true;
    Ok(())
  }
}

impl AsyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { res })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  seen_header: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      seen_header: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      seen_header: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
    *self.seen_header.lock().unwrap() = options
      .default_headers()
      .get("x-client")
      .and_then(|v| v.to_str().ok())
      .map(str::to_owned);
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

fn sample_trader() -> EvmAddress {
  EvmAddress::from_hex("0x98279066957A9eAF627D33983409A548CF3e2207").unwrap()
}

#[test]
fn http_clients_all_operations_hosts_headers_and_error_paths() {
  let trader = sample_trader();
  let sig65 = EvmSignature65::from_rsv([0x12; 32], [0x34; 32], 27);
  let mainnet = Endpoints::mainnet();

  // Direct build_raw_request: empty body vs JSON body + host pinning error.
  let pinned = EncodedRequest::new(
    EndpointHost::BuilderRest,
    Some(ChainId::ArbitrumOne),
    HttpMethod::Post,
    Utf8Bytes::from_static("/v1/onboard"),
    EncodedBody::Json(b"{}".to_vec()),
    AuthRequirement::Eip712Signed,
    RateLimitBucket::Onboard,
    1,
    false,
  );
  let raw_pinned = build_raw_request(&mainnet, pinned.clone()).unwrap();
  assert_eq!(
    raw_pinned.url(),
    "https://builder.prod.bedrock.ostium.io/v1/onboard"
  );
  assert_eq!(
    raw_pinned.headers().get(CONTENT_TYPE).unwrap(),
    "application/json"
  );
  assert!(matches!(
    build_raw_request(&Endpoints::testnet(), pinned),
    Err(EncodeError::HostChainMismatch {
      expected: ChainId::ArbitrumSepolia,
      actual: ChainId::ArbitrumOne,
    })
  ));

  let bad_opts = EndpointOptions::official(ChainId::ArbitrumOne).with_builder_rest_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  let status_json = br#"{"status":"ok","prices":{"pairs":89,"stale":false,"lastTickAt":1797304371163},"time":1797304371569}"#;
  let pairs_json = br#"{"chainId":42161,"first":100,"skip":0,"count":1,"pairs":[{"id":"0","from":"BTC","to":"USD","symbol":"BTC-USD","feed":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","group":{"id":"0","name":"crypto"},"maxLeverage":100,"minLeverage":1,"lastTradePrice":45259.59,"longOIInUnits":0.82,"shortOIInUnits":0.23,"maxOIInUsd":150000,"volumeInUsd":8498561822.72,"totalOpenTrades":"92","totalOpenLimitOrders":"-8835","usageFeeP":"0","utilizationThresholdP":"0","curRollover":"1304325159","lastFundingRate":"-125000","lastFundingTime":"1797303815","lastRolloverTime":"1797303815"}]}"#;
  let hours_json = br#"{"schedules":{"1":{"id":1,"alwaysOpen":true}},"markets":{"BTCUSD":1},"lastUpdated":"2026-12-15T03:12:25.006Z"}"#;
  let prices_json = br#"{"prices":[{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":45357.25,"mid":45376.42,"ask":45395.45,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1797304377,"schedule":{"id":1,"alwaysOpen":true}}],"stale":false,"generatedAt":1797304377999}"#;
  let single_price_json = br#"{"price":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":45325.6,"mid":45344.9,"ask":45364.0,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1797304485},"stale":false,"generatedAt":1797304485717}"#;
  let ohlc_json = br#"{"from":"BTC","to":"USD","data":[{"from":"BTC","to":"USD","open":101191.11,"high":101267.5,"low":100641.25,"close":100826.36,"time":1733961600000}],"lastRequestTimestamp":null,"cutoffTimestamps":[]}"#;
  let quote_json = br#"{"pair":"BTC-USD","sizeUsd":10000,"mid":45371.19,"bid":{"price":45352.0,"impactBps":4.23,"availableNotionalUsd":139388.6},"ask":{"price":45390.38,"impactBps":4.23,"availableNotionalUsd":112585.87},"topOfBook":{"bid":45352.45,"ask":45390.6},"priceTimestampMs":1797304380000}"#;
  let ladder_json = br#"{"pair":"BTC-USD","mid":45372.92,"asks":[{"cumSizeUsd":7500,"cumAvgPrice":45391.77,"impactBps":4.15}],"bids":[{"cumSizeUsd":7500,"cumAvgPrice":45354.07,"impactBps":4.15}],"maxNotionalUsd":150000,"availableNotionalUsd":{"bid":139388.23,"ask":112584.45},"openInterest":{"longUsd":37415.55,"shortUsd":10611.77,"capUsd":150000},"topOfBook":{"bid":45354.15,"ask":45391.68},"priceTimestampMs":1797304379000}"#;
  let legacy_all_json = br#"[{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.0736,"mid":1.07375,"ask":1.0738,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381}]"#;
  let legacy_one_json = br#"{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.0736,"mid":1.07375,"ask":1.0738,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381}"#;
  let trades_json = br#"{"trader":"0x98279066957a9eaf627d33983409a548cf3e2207","chainId":42161,"first":100,"skip":0,"count":0,"trades":[]}"#;
  let limits_json = br#"{"trader":"0x98279066957a9eaf627d33983409a548cf3e2207","chainId":42161,"first":100,"skip":0,"count":0,"limits":[]}"#;
  let orders_json = br#"{"trader":"0x98279066957a9eaf627d33983409a548cf3e2207","chainId":42161,"first":10,"skip":0,"since":0,"count":0,"orders":[]}"#;
  let subgraph_json = br#"{"data":{"count":83}}"#;
  let onboard_json = br#"{"status":"confirmed","userOpHash":"0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7","transactionHash":"0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279","state":{"onboarded":true,"missing":[],"delegate":"0x5eB3960C3fd3274cD81fE5972e0de01084bDa325","allowance":"1000000"}}"#;
  let intent_json = br#"{"status":"filled","userOpHash":"0x8c8b184c3208dd11c0275a0cd5a62d0ef0fb4578d1f9b36569b2d346048af4f7","transactionHash":"0x9cae473bf1c8d54da1d32138e7bbe1d2ca05213c98fe70945b402634aac13279","execution":{"tradeId":"150885","tradeIndex":0,"fillPrice":"79680.28","collateral":"98.9","tradeNotional":"0.0124"}}"#;

  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(ChainId::ArbitrumOne),
    MockHttp::new(vec![
      Ok(raw_response(200, status_json)),
      Ok(raw_response(200, pairs_json)),
      Ok(raw_response(200, hours_json)),
      Ok(raw_response(200, prices_json)),
      Ok(raw_response(200, single_price_json)),
      Ok(raw_response(200, ohlc_json)),
      Ok(raw_response(200, quote_json)),
      Ok(raw_response(200, ladder_json)),
      Ok(raw_response(200, legacy_all_json)),
      Ok(raw_response(200, legacy_one_json)),
      Ok(raw_response(200, trades_json)),
      Ok(raw_response(200, limits_json)),
      Ok(raw_response(200, orders_json)),
      Ok(raw_response(200, subgraph_json)),
      Ok(raw_response(200, onboard_json)),
      Ok(raw_response(200, intent_json)),
      Ok(raw_response_with_req_id(
        503,
        "req-stale-1",
        br#"{"error":"Service Unavailable","message":"Price feed is stale","stale":true}"#,
      )),
      Ok(raw_response(
        502,
        br#"{"error":"Failed to reach OHLC upstream."}"#,
      )),
      Ok(raw_response(502, b"Bad Gateway")),
      Ok(raw_response(200, b"not-json")),
    ]),
  )
  .unwrap();
  assert_eq!(sync_client.endpoints().chain_id(), ChainId::ArbitrumOne);
  let _ = sync_client.transport_mut();

  let status_resp = sync_client
    .execute_with_codec(&GetStatus, &DefaultJsonCodec::default())
    .unwrap();
  assert_eq!(status_resp.status(), StatusCode::OK);
  assert!(status_resp.into_body().is_healthy());
  assert_eq!(
    sync_client
      .execute(&GetPairs::new().with_chain_id(ChainId::ArbitrumOne))
      .unwrap()
      .into_body()
      .pairs()
      .len(),
    1
  );
  assert!(
    sync_client
      .execute(&GetMarketHours)
      .unwrap()
      .into_body()
      .schedule_for_pair(&PairSymbol::from_static("BTC-USD"))
      .unwrap()
      .is_always_open()
  );
  assert_eq!(
    sync_client
      .execute(&GetPrices)
      .unwrap()
      .into_body()
      .prices()
      .len(),
    1
  );
  assert_eq!(
    sync_client
      .execute(&GetPairPrice::new(PairSymbol::from_static("BTC-USD")))
      .unwrap()
      .into_body()
      .price()
      .pair(),
    &PairSymbol::from_static("BTC-USD")
  );
  let ohlc_op = PostOhlc::new(OhlcRequest::new(
    PairSymbol::from_static("BTC-USD"),
    TimestampSec::new(1_733_961_600),
    TimestampSec::new(1_734_048_000),
    OhlcResolution::Min60,
  ));
  assert_eq!(
    sync_client
      .execute(&ohlc_op)
      .unwrap()
      .into_body()
      .data()
      .len(),
    1
  );
  assert!(
    sync_client
      .execute(&GetDepthQuote::new(
        PairSymbol::from_static("BTC-USD"),
        Decimal::from(10_000_u32),
      ))
      .unwrap()
      .into_body()
      .is_ask_executable()
  );
  assert_eq!(
    sync_client
      .execute(&GetDepthLadder::new(PairSymbol::from_static("BTC-USD")).with_steps(20))
      .unwrap()
      .into_body()
      .asks()
      .len(),
    1
  );
  assert_eq!(
    sync_client
      .execute(&GetLegacyLatestPrices)
      .unwrap()
      .into_body()
      .len(),
    1
  );
  assert_eq!(
    sync_client
      .execute(&GetLegacyLatestPrice::new("EURUSD"))
      .unwrap()
      .into_body()
      .to()
      .as_str(),
    "USD"
  );
  assert!(
    sync_client
      .execute(&GetTrades::new(trader).with_chain_id(ChainId::ArbitrumOne))
      .unwrap()
      .into_body()
      .trades()
      .is_empty()
  );
  assert!(
    sync_client
      .execute(&GetLimits::new(trader))
      .unwrap()
      .into_body()
      .limits()
      .is_empty()
  );
  assert!(
    sync_client
      .execute(
        &GetOrders::new(trader)
          .with_first(10)
          .with_order_action(OrderAction::Open)
      )
      .unwrap()
      .into_body()
      .orders()
      .is_empty()
  );
  assert!(
    sync_client
      .execute(
        &PostSubgraphQuery::<JsonValue>::new(SubgraphRequest::new("{ pairs { id } }"))
          .with_chain_id(ChainId::ArbitrumOne)
      )
      .unwrap()
      .into_body()
      .data()
      .is_some()
  );

  let onboard_op = PostOnboard::new(
    OnboardRequest::new(ChainId::ArbitrumOne, trader)
      .with_delegation(DelegationPayload::new(
        ChainId::ArbitrumOne.atomic_trading_contract(),
        Uint256::ZERO,
        TimestampSec::new(1_800_000_000),
        sig65,
      ))
      .with_permit(PermitPayload::new(
        Uint256::MAX,
        Uint256::ZERO,
        TimestampSec::new(1_800_000_000),
        HexBytes::from_static("0xabcd"),
      )),
  );
  assert!(
    sync_client
      .execute(&onboard_op)
      .unwrap()
      .into_body()
      .is_confirmed()
  );

  let open_intent = OpenIntent::new(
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
  let open_op = PostOrderIntent::new(OrderIntentRequest::open(
    ChainId::ArbitrumOne,
    open_intent,
    HexBytes::from(sig65),
  ));
  assert!(
    sync_client
      .execute(&open_op)
      .unwrap()
      .into_body()
      .is_filled()
  );

  // Error path 1: 503 stale Framework API error with x-request-id enrichment.
  let stale_err = sync_client.execute(&GetPrices).unwrap_err();
  assert!(!stale_err.to_string().is_empty());
  let stale_failed: FailedResponse<DecodeError> = match stale_err {
    HttpClientError::Decode(failed) => failed,
    other => panic!("expected stale Decode error, got {other:?}"),
  };
  assert_eq!(stale_failed.response().status_code(), 503);
  assert_eq!(
    stale_failed
      .response()
      .headers()
      .get("x-request-id")
      .unwrap(),
    "req-stale-1"
  );
  match stale_failed.error() {
    DecodeError::Api(api) => {
      assert!(api.is_stale_prices());
      assert_eq!(api.request_id(), Some("req-stale-1"));
    }
    other => panic!("expected stale Api error, got {other:?}"),
  }

  // Error path 2: 502 OHLC UpstreamProxy error without x-request-id.
  match sync_client.execute(&ohlc_op).unwrap_err() {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 502);
      match failed.error() {
        DecodeError::Api(api) => {
          assert!(api.body().is_upstream_proxy());
          assert_eq!(api.request_id(), None);
        }
        other => panic!("expected UpstreamProxy error, got {other:?}"),
      }
    }
    other => panic!("expected Decode error, got {other:?}"),
  }

  // Error path 3: Unstructured non-2xx HTTP status.
  match sync_client.execute(&GetStatus).unwrap_err() {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 502);
      assert_eq!(failed.response().body(), b"Bad Gateway");
      assert!(failed.error().is_http_status());
    }
    other => panic!("expected HttpStatus Decode error, got {other:?}"),
  }

  // Error path 4: Malformed 200 JSON.
  match sync_client.execute(&GetStatus).unwrap_err() {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 200);
      assert_eq!(failed.response().body(), b"not-json");
      assert!(failed.error().is_json());
    }
    other => panic!("expected Json Decode error, got {other:?}"),
  }

  // Error path 5: Encode validation failure before transport.
  assert!(
    sync_client
      .execute(&GetPairs::new().with_first(0))
      .unwrap_err()
      .is_encode()
  );

  // Error path 6: Host-pinning mismatch fails before transport.
  let sepolia_order = PostOrderIntent::new(OrderIntentRequest::open(
    ChainId::ArbitrumSepolia,
    open_intent,
    HexBytes::from(sig65),
  ));
  assert!(sync_client.execute(&sepolia_order).unwrap_err().is_encode());

  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 20);

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::official(
    ChainId::ArbitrumSepolia,
    MockHttp::new(vec![
      Ok(raw_response(200, status_json)),
      Ok(raw_response_with_req_id(
        403,
        "req-auth-9",
        br#"{"error":"Forbidden","message":"Partner not allowlisted"}"#,
      )),
      Err(MockErr("timeout")),
    ]),
  );
  assert_eq!(
    async_client.endpoints().chain_id(),
    ChainId::ArbitrumSepolia
  );
  let _ = async_client.transport_mut();

  let async_status_resp =
    block_on(async_client.execute_with_codec(&GetStatus, &DefaultJsonCodec::default())).unwrap();
  assert_eq!(async_status_resp.status(), StatusCode::OK);
  assert!(async_status_resp.into_body().is_healthy());
  match block_on(async_client.execute(&GetStatus)).unwrap_err() {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 403);
      assert_eq!(
        failed.response().headers().get("x-request-id").unwrap(),
        "req-auth-9"
      );
      match failed.error() {
        DecodeError::Api(api) => {
          assert!(api.is_auth_error());
          assert_eq!(api.request_id(), Some("req-auth-9"));
        }
        other => panic!("expected 403 Api error, got {other:?}"),
      }
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
  assert!(
    block_on(async_client.execute(&GetStatus))
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_client.execute(&open_op))
      .unwrap_err()
      .is_encode()
  );
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 3);

  #[cfg(feature = "ureq")]
  {
    let u = ostiumcurl::UreqHttpClient::testnet();
    assert_eq!(u.endpoints().chain_id(), ChainId::ArbitrumSepolia);
    let u_err =
      ostiumcurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_err.is_endpoint_config());
    let u_opt_err = ostiumcurl::UreqHttpClient::from_options(
      &EndpointOptions::default(),
      &HttpClientOptions::new().with_connect_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(u_opt_err.is_options());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = ostiumcurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.endpoints().chain_id(), ChainId::ArbitrumOne);
    let r_err = ostiumcurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new())
      .unwrap_err();
    assert!(r_err.is_endpoint_config());
    let r_opt_err = ostiumcurl::ReqwestHttpClient::from_options(
      &EndpointOptions::default(),
      &HttpClientOptions::new().with_connect_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(r_opt_err.is_options());
  }
}

#[test]
fn ws_clients_options_frames_cache_recovery_timeouts_and_errors() {
  let btc = PairSymbol::from_static("BTC-USD");
  let eur = PairSymbol::from_static("EUR-USD");

  let no_ping_cfg = WsPriceSessionConfig::new().with_heartbeat(
    HeartbeatConfig::new()
      .with_ping_interval_ms(0)
      .with_pong_timeout_ms(0),
  );
  let custom_connect = WsConnectOptions::new("wss://ignored.example")
    .try_with_header("x-client", "ostiumcurl-test")
    .unwrap();
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official(ChainId::ArbitrumSepolia))
    .with_connect_options(custom_connect.clone())
    .with_session_config(no_ping_cfg)
    .with_pairs([btc.clone(), btc.clone()])
    .with_pair(eur.clone());
  assert_eq!(opts.endpoints().chain_id(), ChainId::ArbitrumSepolia);
  assert_eq!(opts.connect_options(), &custom_connect);
  assert_eq!(opts.session_config(), no_ping_cfg);
  assert_eq!(opts.pairs().len(), 3);
  assert!(!opts.is_unfiltered());

  let (resolved_ep, resolved_conn, resolved_sess) = opts.resolve().unwrap();
  assert_eq!(resolved_ep.chain_id(), ChainId::ArbitrumSepolia);
  assert_eq!(
    resolved_conn.ws_url(),
    "wss://builder.stage.bedrock.ostium.io/v1/prices/stream?pairs=BTC-USD,EUR-USD"
  );
  assert_eq!(resolved_sess.filtered_pairs().unwrap().len(), 2);

  let unfilt_opts = opts.clone().unfiltered();
  assert!(unfilt_opts.is_unfiltered());
  let (_, unfilt_conn, unfilt_sess) = unfilt_opts.resolve().unwrap();
  assert!(unfilt_sess.is_unfiltered());
  assert_eq!(
    unfilt_conn.ws_url(),
    "wss://builder.stage.bedrock.ostium.io/v1/prices/stream"
  );

  // Connect validation & transport errors.
  let bad_ep_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(ChainId::ArbitrumOne).with_builder_ws_url("https://not-ws.example"),
  );
  let bad_conn_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new("wss://example.com").with_connect_timeout(Duration::ZERO),
  );

  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_ep_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_conn_opts)
      .unwrap_err()
      .is_options()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::failing(), &opts)
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_ep_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_conn_opts
    ))
    .unwrap_err()
    .is_options()
  );
  assert!(
    block_on(AsyncWsClient::connect(&MockWsConnector::failing(), &opts))
      .unwrap_err()
      .is_transport()
  );

  // Unfiltered unsubscribe rejected with WsProtocolError::UnsubscribeRequiresFilter.
  let mut unfilt_sync = SyncWsClient::connect(&MockWsConnector::new(vec![]), &unfilt_opts).unwrap();
  assert!(!unfilt_sync.subscribe(core::slice::from_ref(&btc)).unwrap());
  let unsub_err = unfilt_sync
    .unsubscribe(core::slice::from_ref(&btc))
    .unwrap_err();
  assert!(unsub_err.is_protocol());
  assert!(matches!(
    unsub_err,
    ostiumcurl::WsClientError::Protocol(WsProtocolError::UnsubscribeRequiresFilter)
  ));

  let snapshot_json = r#"{"type":"snapshot","seq":{"BTC-USD":41},"data":[{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":97421.5,"mid":97422,"ask":97422.5,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1710000000}]}"#;
  let gap_tick_json = r#"{"type":"tick","seq":45,"data":{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":97430.0,"mid":97430.5,"ask":97431.0,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1710000003}}"#;
  let dropped_json = r#"{"type":"gap","dropped":12}"#;
  let ack_json = r#"{"type":"ack","for":"unsubscribe","pairCount":1}"#;
  let server_err_json = r#"{"type":"error","code":"rate_limited","message":"too fast"}"#;
  let rest_snap: PricesResponse = DefaultJsonCodec::default()
    .decode_slice(br#"{"prices":[{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":97440.0,"mid":97440.5,"ask":97441.0,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1710000005,"schedule":{"id":1,"alwaysOpen":true}}],"stale":false,"generatedAt":1710000005500}"#)
    .unwrap();

  // SyncWsClient complete frame & method coverage.
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),                                          // (Some, None) timeout -> Ok(None)
    Ok(None),                                          // (None, None) timeout -> Ok(None)
    Ok(Some(WsFrame::Text("   ".to_owned()))),         // whitespace skipped
    Ok(Some(WsFrame::Pong(vec![1]))),                  // Pong updates activity, loops
    Ok(Some(WsFrame::Ping(vec![2, 3]))),               // Ping -> Pong queued & sent, loops
    Ok(Some(WsFrame::Text(snapshot_json.to_owned()))), // Snapshot
    Ok(Some(WsFrame::Binary(gap_tick_json.as_bytes().to_vec()))), // Binary valid UTF-8 -> SequenceGap + Tick
    Ok(Some(WsFrame::Text(dropped_json.to_owned()))),             // DroppedTicks
    Ok(Some(WsFrame::Text(ack_json.to_owned()))),                 // Ack
    Ok(Some(WsFrame::Text(server_err_json.to_owned()))),          // ServerError -> Protocol
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))),                  // Invalid UTF-8 -> Protocol
    Err(MockErr("sync read boom")),                               // Transport error
    Ok(Some(WsFrame::Close)),                                     // Close -> Closed
  ]);
  let mut sync_ws = SyncWsClient::connect(&sync_conn, &opts).unwrap();
  assert_eq!(
    sync_conn.seen_url.lock().unwrap().as_deref(),
    Some("wss://builder.stage.bedrock.ostium.io/v1/prices/stream?pairs=BTC-USD,EUR-USD")
  );
  assert_eq!(
    sync_conn.seen_header.lock().unwrap().as_deref(),
    Some("ostiumcurl-test")
  );
  assert_eq!(sync_ws.endpoints().chain_id(), ChainId::ArbitrumSepolia);
  assert_eq!(sync_ws.next_timeout_delay(), None);
  assert!(sync_ws.session().is_connected());
  let _ = sync_ws.session_mut();

  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsPriceEvent::Connected)
  );
  assert!(
    sync_ws
      .unsubscribe_with_codec(core::slice::from_ref(&eur), &DefaultJsonCodec::default())
      .unwrap()
  );
  assert!(
    sync_ws
      .subscribe_with_codec(core::slice::from_ref(&eur), &DefaultJsonCodec::default())
      .unwrap()
  );

  // (Some, None) and (None, None) read timeouts.
  assert!(
    sync_ws
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  assert!(sync_ws.next_event(None).unwrap().is_none());
  assert_eq!(
    sync_ws.transport().seen_timeouts,
    vec![Some(Duration::from_millis(5)), None]
  );

  // Snapshot after skipped whitespace, Pong, and Ping (which replies Pong).
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_snapshot());
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );

  // Binary gap tick emits SequenceGap followed by buffered Tick.
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_sequence_gap());
  assert!(sync_ws.resync_needed());
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_tick());

  // DroppedTicks + REST recovery clears resync_needed.
  assert_eq!(
    sync_ws.next_event(None).unwrap(),
    Some(WsPriceEvent::DroppedTicks { dropped: 12 })
  );
  sync_ws.apply_rest_snapshot(&rest_snap);
  assert!(!sync_ws.resync_needed());
  assert_eq!(
    sync_ws.price_cache().get(&btc).unwrap().mid(),
    Decimal::from_str_exact("97440.5").unwrap()
  );

  // Ack, ServerError, invalid UTF-8 Binary, transport read error, Close.
  assert!(matches!(
    sync_ws.next_event(None).unwrap(),
    Some(WsPriceEvent::Ack(ack)) if ack.action() == WsAckFor::Unsubscribe
  ));
  let srv_err = sync_ws.next_event(None).unwrap_err();
  assert!(matches!(
    srv_err,
    ostiumcurl::WsClientError::Protocol(WsProtocolError::ServerError(ref f))
      if f.code() == &WsErrorCode::RateLimited
  ));
  assert!(sync_ws.next_event(None).unwrap_err().is_protocol());
  assert!(sync_ws.next_event(None).unwrap_err().is_transport());
  assert!(sync_ws.next_event(None).unwrap_err().is_closed());
  assert_eq!(sync_ws.next_timeout_delay(), None);

  // Send failure & close failure paths, plus (Some, Some) and (None, Some) timeout arms.
  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let timed_opts = WsClientOptions::mainnet().with_pair(btc.clone());
  let mut timed_ws = SyncWsClient::connect(&timed_conn, &timed_opts).unwrap();
  assert!(timed_ws.next_timeout_delay().is_some());
  assert_eq!(
    timed_ws.next_event(None).unwrap(),
    Some(WsPriceEvent::Connected)
  );
  assert!(
    timed_ws
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(timed_ws.next_event(None).unwrap().is_none());
  assert_eq!(timed_ws.transport().seen_timeouts.len(), 2);
  assert!(timed_ws.transport().seen_timeouts[0].is_some_and(|d| d <= Duration::from_secs(20)));
  assert!(timed_ws.transport().seen_timeouts[1].is_some_and(|d| d <= Duration::from_secs(20)));
  timed_ws.transport_mut().fail_send = true;
  assert!(
    timed_ws
      .subscribe(core::slice::from_ref(&eur))
      .unwrap_err()
      .is_transport()
  );
  timed_ws.transport_mut().fail_close = true;
  assert!(timed_ws.close().unwrap_err().is_transport());
  let _ = timed_ws.into_transport();

  // Heartbeat idle Ping and HeartbeatTimeout (sync).
  let hb_opts = WsClientOptions::mainnet().with_session_config(
    WsPriceSessionConfig::new().with_heartbeat(
      HeartbeatConfig::new()
        .with_ping_interval_ms(1)
        .with_pong_timeout_ms(15),
    ),
  );
  let mut hb_sync =
    SyncWsClient::connect(&MockWsConnector::new(vec![Ok(None), Ok(None)]), &hb_opts).unwrap();
  assert_eq!(
    hb_sync.next_event(None).unwrap(),
    Some(WsPriceEvent::Connected)
  );
  std::thread::sleep(Duration::from_millis(25));
  assert!(
    hb_sync
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  assert!(
    hb_sync
      .transport()
      .sent
      .contains(&WsFrame::Ping(Vec::new())),
    "expected idle Ping to be sent"
  );
  assert!(hb_sync.next_timeout_delay().is_some());
  std::thread::sleep(Duration::from_millis(30));
  let timeout_err = hb_sync
    .next_event(Some(Duration::from_millis(5)))
    .unwrap_err();
  assert!(timeout_err.is_heartbeat_timeout());
  assert!(!timeout_err.to_string().is_empty());
  assert!(!hb_sync.session().is_connected());

  // AsyncWsClient complete frame, method, recovery & heartbeat coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Text(snapshot_json.to_owned()))),
    Ok(Some(WsFrame::Binary(gap_tick_json.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
    Ok(None), // EOF -> Closed
  ]);
  let mut async_ws = block_on(AsyncWsClient::connect(&async_conn, &timed_opts)).unwrap();
  assert_eq!(async_ws.endpoints().chain_id(), ChainId::ArbitrumOne);
  assert!(async_ws.next_timeout_delay().is_some());
  assert!(async_ws.session().is_connected());
  let _ = async_ws.session_mut();
  let _ = async_ws.transport_mut();

  assert_eq!(
    block_on(async_ws.next_event()).unwrap(),
    WsPriceEvent::Connected
  );
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), 0);
  assert!(block_on(async_ws.subscribe(core::slice::from_ref(&eur))).unwrap());
  assert!(block_on(async_ws.unsubscribe(core::slice::from_ref(&eur))).unwrap());

  assert!(block_on(async_ws.next_event()).unwrap().is_snapshot());
  assert!(async_ws.transport().sent.contains(&WsFrame::Pong(vec![7])));
  assert!(block_on(async_ws.next_event()).unwrap().is_sequence_gap());
  assert!(async_ws.resync_needed());
  assert!(block_on(async_ws.next_event()).unwrap().is_tick());
  async_ws.apply_rest_snapshot(&rest_snap);
  assert!(!async_ws.resync_needed());
  assert_eq!(async_ws.price_cache().len(), 1);

  assert!(block_on(async_ws.next_event()).unwrap_err().is_protocol());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_transport());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_closed());
  block_on(async_ws.close()).unwrap();
  assert!(async_ws.into_transport().closed);

  // Heartbeat idle Ping and HeartbeatTimeout (async).
  let mut hb_async = block_on(AsyncWsClient::connect(
    &MockWsConnector::new(vec![]),
    &hb_opts,
  ))
  .unwrap();
  std::thread::sleep(Duration::from_millis(25));
  assert_eq!(block_on(hb_async.tick_timeout()).unwrap(), 1);
  assert!(
    hb_async
      .transport()
      .sent
      .contains(&WsFrame::Ping(Vec::new()))
  );
  assert!(hb_async.next_timeout_delay().is_some());
  std::thread::sleep(Duration::from_millis(30));
  assert!(
    block_on(hb_async.tick_timeout())
      .unwrap_err()
      .is_heartbeat_timeout()
  );
  hb_async.transport_mut().fail_close = true;
  assert!(block_on(hb_async.close()).unwrap_err().is_transport());

  #[cfg(feature = "tungstenite")]
  {
    assert!(
      ostiumcurl::TungsteniteWsClient::connect_default(&bad_ep_opts)
        .unwrap_err()
        .is_endpoint_config()
    );
    assert!(
      ostiumcurl::TungsteniteWsClient::connect_default(&bad_conn_opts)
        .unwrap_err()
        .is_options()
    );
  }
  #[cfg(feature = "tokio-tungstenite")]
  {
    assert!(
      block_on(ostiumcurl::TokioTungsteniteWsClient::connect_default(
        &bad_ep_opts
      ))
      .unwrap_err()
      .is_endpoint_config()
    );
    assert!(
      block_on(ostiumcurl::TokioTungsteniteWsClient::connect_default(
        &bad_conn_opts
      ))
      .unwrap_err()
      .is_options()
    );
  }
}
