use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport"))]
mod http_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
  };
  use std::{collections::VecDeque, sync::Mutex};

  use ostiumcurl_proto::{
    AuthRequirement, EncodeError, EncodedBody, EncodedRequest, EndpointHost, EndpointOptions,
    Endpoints, HttpMethod, RateLimitBucket,
  };
  use ostiumcurl_types::{ChainId, Utf8Bytes};
  use tidecurl_transport::{
    AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
    http_types::{HeaderMap, StatusCode, Version, header::CONTENT_TYPE},
  };

  use crate::http::{AsyncHttpClient, SyncHttpClient, build_raw_request};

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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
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

  #[test]
  fn build_raw_request_enforces_host_pinning_and_content_type() {
    let mainnet = Endpoints::mainnet();
    let testnet = Endpoints::testnet();

    let get_req = EncodedRequest::new(
      EndpointHost::BuilderRest,
      None,
      HttpMethod::Get,
      Utf8Bytes::from_static("/v1/status"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    );
    let raw_get = build_raw_request(&mainnet, get_req).unwrap();
    assert_eq!(raw_get.method(), HttpMethod::Get);
    assert_eq!(
      raw_get.url(),
      "https://builder.prod.bedrock.ostium.io/v1/status"
    );
    assert!(!raw_get.headers().contains_key(CONTENT_TYPE));

    let post_req = EncodedRequest::new(
      EndpointHost::BuilderRest,
      Some(ChainId::ArbitrumOne),
      HttpMethod::Post,
      Utf8Bytes::from_static("/v1/orders"),
      EncodedBody::Json(b"{}".to_vec()),
      AuthRequirement::Eip712Signed,
      RateLimitBucket::GeneralRest,
      1,
      false,
    );
    let raw_post = build_raw_request(&mainnet, post_req.clone()).unwrap();
    assert_eq!(raw_post.method(), HttpMethod::Post);
    assert_eq!(
      raw_post
        .headers()
        .get(CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap(),
      "application/json"
    );

    let mismatch = build_raw_request(&testnet, post_req).unwrap_err();
    assert_eq!(
      mismatch,
      EncodeError::HostChainMismatch {
        expected: ChainId::ArbitrumSepolia,
        actual: ChainId::ArbitrumOne,
      }
    );
  }

  #[test]
  fn sync_and_async_send_encoded_dispatch_and_propagate_errors() {
    let sync_client = SyncHttpClient::official(
      ChainId::ArbitrumOne,
      MockHttp::new(vec![
        Ok(raw_response(200, b"ok")),
        Err(MockErr("sync failure")),
      ]),
    );
    let legacy_req = EncodedRequest::new(
      EndpointHost::LegacyMetadata,
      None,
      HttpMethod::Get,
      Utf8Bytes::from_static("/PricePublish/latest-prices"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    );
    let resp = sync_client.send_encoded(legacy_req.clone()).unwrap();
    assert_eq!(resp.status_code(), 200);
    assert_eq!(resp.body(), b"ok");
    assert!(
      sync_client
        .send_encoded(legacy_req)
        .unwrap_err()
        .is_transport()
    );

    let reqs = sync_client.transport().take_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(
      reqs[0].url(),
      "https://metadata-backend.ostium.io/PricePublish/latest-prices"
    );

    let custom = EndpointOptions::official(ChainId::ArbitrumSepolia)
      .with_builder_rest_url("https://stage.ostium.example");
    let async_client = AsyncHttpClient::from_endpoint_options(
      &custom,
      MockHttp::new(vec![Ok(raw_response(200, b"{}"))]),
    )
    .unwrap();
    let get_req = EncodedRequest::new(
      EndpointHost::BuilderRest,
      None,
      HttpMethod::Get,
      Utf8Bytes::from_static("/v1/status"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    );
    let async_resp = block_on(async_client.send_encoded(get_req)).unwrap();
    assert_eq!(async_resp.status_code(), 200);
    let async_reqs = async_client.transport().take_requests();
    assert_eq!(
      async_reqs[0].url(),
      "https://stage.ostium.example/v1/status"
    );
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    use core::time::Duration;
    use tidecurl_transport::HttpClientOptions;

    let main = crate::UreqHttpClient::mainnet();
    assert_eq!(main.endpoints().chain_id(), ChainId::ArbitrumOne);
    let stage = crate::UreqHttpClient::testnet();
    assert_eq!(stage.endpoints().chain_id(), ChainId::ArbitrumSepolia);

    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(ChainId::ArbitrumSepolia),
      &HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().chain_id(), ChainId::ArbitrumSepolia);

    let zero_timeout = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(ChainId::ArbitrumOne),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(zero_timeout.is_options());
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    use core::time::Duration;
    use tidecurl_transport::HttpClientOptions;

    let stage = crate::ReqwestHttpClient::testnet();
    assert_eq!(stage.endpoints().chain_id(), ChainId::ArbitrumSepolia);
    let main = crate::ReqwestHttpClient::mainnet();
    assert_eq!(main.endpoints().chain_id(), ChainId::ArbitrumOne);

    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(ChainId::ArbitrumOne),
      &HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().chain_id(), ChainId::ArbitrumOne);

    let zero_timeout = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(ChainId::ArbitrumOne),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(zero_timeout.is_options());
  }
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod serde_transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use ostiumcurl_proto::{
    DecodeError, EndpointOptions, Endpoints, HttpMethod, WsPriceEvent,
    http::market::{GetLegacyLatestPrice, GetStatus},
  };
  use ostiumcurl_types::{ChainId, PairSymbol, WsAckFor};
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version},
  };

  use crate::{
    http::{AsyncHttpClient, HttpClientError, SyncHttpClient},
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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  fn raw_response_with_headers(status: u16, headers: HeaderMap, body: &[u8]) -> RawHttpResponse {
    RawHttpResponse::new(
      StatusCode::from_u16(status).unwrap(),
      Version::HTTP_11,
      headers,
      body.to_vec(),
    )
  }

  #[test]
  fn sync_and_async_http_execute_and_enrich_request_id() {
    let status_body =
      br#"{"status":"ok","prices":{"pairs":89,"stale":false,"lastTickAt":1797304371163},"time":1797304371569}"#;
    let mut err_headers = HeaderMap::new();
    err_headers.insert(
      HeaderName::from_static("x-request-id"),
      HeaderValue::from_static("req-ostium-7"),
    );
    let err_body = br#"{"error":"Too Many Requests","message":"Rate limit exceeded"}"#;

    let mock = MockHttp::new(vec![
      Ok(raw_response_with_headers(
        200,
        HeaderMap::new(),
        status_body,
      )),
      Ok(raw_response_with_headers(429, err_headers, err_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(ChainId::ArbitrumOne, mock);

    let status = client.execute(&GetStatus).unwrap();
    assert!(status.is_healthy());
    assert_eq!(status.prices().pairs(), 89);

    let rl_err = client.execute(&GetStatus).unwrap_err();
    assert!(rl_err.is_decode());
    match rl_err {
      HttpClientError::Decode(DecodeError::Api(api)) => {
        assert!(api.is_rate_limit());
        assert_eq!(api.request_id(), Some("req-ostium-7"));
      }
      other => panic!("expected Api error with request id, got {other:?}"),
    }

    let transport_err = client.execute(&GetStatus).unwrap_err();
    assert!(transport_err.is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0].method(), HttpMethod::Get);
    assert_eq!(
      reqs[0].url(),
      "https://builder.prod.bedrock.ostium.io/v1/status"
    );

    let legacy_body = br#"{"feed_id":"0x0730076c3c0f5da594eb635c5d5a22116233bdb2a9c2977279cc348b8b8ce917","bid":1.0736,"mid":1.07375,"ask":1.0738,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"from":"EUR","to":"USD","timestampSeconds":1797304381}"#;
    let async_client = AsyncHttpClient::from_endpoint_options(
      &EndpointOptions::official(ChainId::ArbitrumSepolia)
        .with_legacy_metadata_url("https://meta.ostium.example"),
      MockHttp::new(vec![Ok(raw_response_with_headers(
        200,
        HeaderMap::new(),
        legacy_body,
      ))]),
    )
    .unwrap();
    let tick = block_on(async_client.execute(&GetLegacyLatestPrice::new("EURUSD"))).unwrap();
    assert_eq!(tick.from().as_str(), "EUR");
    let async_reqs = async_client.transport().take_requests();
    assert_eq!(
      async_reqs[0].url(),
      "https://meta.ostium.example/PricePublish/latest-price?asset=EURUSD"
    );
  }

  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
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
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
      *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
      let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
      Ok(MockWs::new(frames))
    }
  }

  impl AsyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect<'a>(
      &'a self,
      options: &'a ResolvedWsConnectOptions,
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_ws_clients_connect_subscribe_receive_and_reply_pings() {
    let btc = PairSymbol::from_static("BTC-USD");
    let eur = PairSymbol::from_static("EUR-USD");
    let snapshot_json = r#"{"type":"snapshot","seq":{"BTC-USD":41},"data":[{"feed_id":"0x7404e3d104ea7841c3d9e6fd20adfe99b4ad586bc08d8f3bd3afef894cf184de","pair":"BTC-USD","from":"BTC","to":"USD","bid":97421.5,"mid":97422,"ask":97422.5,"isMarketOpen":true,"isDayTradingClosed":false,"secondsToToggleIsDayTradingClosed":-1,"timestampSeconds":1710000000}]}"#;
    let ack_json = r#"{"type":"ack","for":"subscribe","pairCount":2}"#;

    let options = WsClientOptions::mainnet().with_pair(btc.clone());
    let sync_conn = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(snapshot_json.to_owned())),
      Some(WsFrame::Text(ack_json.to_owned())),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsClient::connect(&sync_conn, &options).unwrap();
    assert_eq!(
      sync_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://builder.prod.bedrock.ostium.io/v1/prices/stream?pairs=BTC-USD")
    );
    assert_eq!(client.endpoints(), &Endpoints::mainnet());
    assert!(client.subscribe(core::slice::from_ref(&eur)).unwrap());

    assert_eq!(
      client.next_event(Some(Duration::from_millis(50))).unwrap(),
      Some(WsPriceEvent::Connected)
    );
    let snap_ev = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(snap_ev.is_snapshot());
    assert_eq!(client.price_cache().len(), 1);
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));

    let ack_ev = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ack_ev, WsPriceEvent::Ack(ack) if ack.action() == WsAckFor::Subscribe));
    assert!(client.next_event(None).unwrap_err().is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(snapshot_json.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsClient::connect(
      &async_conn,
      &WsClientOptions::testnet(),
    ))
    .unwrap();
    assert_eq!(
      async_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://builder.stage.bedrock.ostium.io/v1/prices/stream")
    );
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsPriceEvent::Connected
    );
    assert!(block_on(async_client.next_event()).unwrap().is_snapshot());
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
    block_on(async_client.close()).unwrap();
    assert!(async_client.transport().closed);
  }
}
