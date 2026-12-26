//! Live Ostium public wire-contract integration tests (`strict-serde` + real REST, Subgraph,
//! Legacy Metadata, and WebSocket endpoints).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! Tier 0 (`tier0_*`) requires zero secrets or accounts and runs against both Arbitrum Sepolia
//! testnet (`builder.stage.bedrock.ostium.io`) and Arbitrum One mainnet
//! (`builder.prod.bedrock.ostium.io`) via `.github/workflows/live-public.yml`.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]
#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "reqwest",
  feature = "tungstenite",
  feature = "tokio-tungstenite",
  feature = "serde"
))]

use std::{
  fmt::Write as _,
  thread,
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use ostiumcurl::{
  HttpClientError, ReqwestHttpClient, TokioTungsteniteWsClient, TungsteniteWsClient,
  UreqHttpClient, WsClientOptions,
  proto::{
    EndpointOptions, OstiumRateLimitHeaders, WsPriceEvent,
    http::{
      market::{
        GetDepthLadder, GetDepthQuote, GetLegacyLatestPrice, GetLegacyLatestPrices, GetMarketHours,
        GetPairPrice, GetPairs, GetPrices, GetStatus, PostOhlc,
      },
      portfolio::{GetLimits, GetOrders, GetTrades, PostSubgraphQuery},
    },
  },
  transport::{HttpClientOptions, http_types::HeaderMap},
  types::{
    AssetGroup, ChainId, Decimal, EvmAddress, JsonValue, OhlcResolution, PairSymbol, TimestampSec,
    Utf8Bytes, WsAckFor,
    rest::{ohlc::OhlcRequest, pairs::ListedPair, subgraph::SubgraphRequest},
  },
};

/// Pacing between Ostium Builder REST requests (`1,050 ms` = ~57 req/min).
///
/// Stays strictly below half of Ostium's documented general REST default limit
/// (`ostiumcurl_proto::network::DEFAULT_REST_RATE_LIMIT_MAX = 120` requests per `60_000 ms`,
/// i.e. 2 req/s -> half is 1 req/s) and well under the live per-route response headers observed on
/// `builder.{prod,stage}.bedrock.ostium.io` (`x-ratelimit-limit: 60` on `/v1/status` and
/// `/v1/pairs`, `100` on other read routes, each per `x-ratelimit-reset: 10` s window).
const REST_PACE: Duration = Duration::from_millis(1_050);

/// Pacing between Ostium WebSocket control frames (`1,050 ms`).
///
/// Stays strictly below half of `ostiumcurl_proto::network::WS_MAX_CLIENT_MESSAGES_PER_MIN`
/// (`120` client control messages per socket per 60 s -> half is 1 msg/s).
const WS_CONTROL_PACE: Duration = Duration::from_millis(1_050);

fn target_chain() -> ChainId {
  match std::env::var("OSTIUMCURL_LIVE_ENV")
    .unwrap_or_else(|_| String::from("testnet"))
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => ChainId::ArbitrumOne,
    "testnet" => ChainId::ArbitrumSepolia,
    other => panic!("unsupported OSTIUMCURL_LIVE_ENV={other:?}; expected `testnet` or `mainnet`"),
  }
}

fn http_options() -> HttpClientOptions {
  HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20))
}

fn live_ureq_client(chain_id: ChainId) -> UreqHttpClient {
  UreqHttpClient::from_options(&EndpointOptions::official(chain_id), &http_options())
    .expect("official Ostium endpoint options are valid")
}

fn live_reqwest_client(chain_id: ChainId) -> ReqwestHttpClient {
  ReqwestHttpClient::from_options(&EndpointOptions::official(chain_id), &http_options())
    .expect("official Ostium endpoint options are valid")
}

fn now_unix_sec() -> i64 {
  i64::try_from(
    SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("system clock after UNIX_EPOCH")
      .as_secs(),
  )
  .expect("unix seconds fit in i64")
}

fn rate_limit_pause(headers: Option<&HeaderMap>) -> Duration {
  let Some(headers) = headers else {
    return REST_PACE;
  };
  let parsed = OstiumRateLimitHeaders::parse(
    headers
      .iter()
      .filter_map(|(k, v)| v.to_str().ok().map(|val| (k.as_str(), val))),
  );
  if let Some(retry) = parsed.retry_after() {
    return REST_PACE.max(retry.min(Duration::from_secs(30)));
  }
  if parsed.ratelimit_remaining() == Some(0) {
    let reset = parsed.ratelimit_reset_secs().unwrap_or(10).min(30);
    return REST_PACE.max(Duration::from_secs(reset.saturating_add(1)));
  }
  REST_PACE
}

fn pace(headers: Option<&HeaderMap>) {
  thread::sleep(rate_limit_pause(headers));
}

async fn pace_async(headers: Option<&HeaderMap>) {
  tokio::time::sleep(rate_limit_pause(headers)).await;
}

fn record_failure(failures: &mut Vec<String>, label: &str, detail: impl std::fmt::Display) {
  let entry = format!("{label}: {detail}");
  eprintln!("FAIL {entry}");
  failures.push(entry);
}

fn check_cond(failures: &mut Vec<String>, label: &str, cond: bool, detail: &str) {
  if !cond {
    record_failure(failures, label, detail);
  }
}

fn finish_live_failures(suite: &str, failures: &[String]) {
  if !failures.is_empty() {
    let mut msg = format!("{suite} recorded {} failure(s):\n", failures.len());
    for (idx, failure) in failures.iter().enumerate() {
      let _ = writeln!(msg, "  {}. {failure}", idx + 1);
    }
    panic!("{msg}");
  }
}

fn run_call<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<T, HttpClientError<E>>,
) -> Option<T> {
  match result {
    Ok(val) => Some(val),
    Err(err) => {
      record_failure(failures, label, format!("{err:?}"));
      None
    }
  }
}

/// Picks up to two distinct 24/7 crypto pairs from live `GET /v1/pairs` rows (falling back to
/// any listed pair if fewer than two crypto pairs are present).
fn pick_two_active_pairs(pairs: &[ListedPair]) -> (Option<PairSymbol>, Option<PairSymbol>) {
  let mut chosen: Vec<PairSymbol> = Vec::new();
  for pair in pairs
    .iter()
    .filter(|p| p.group().name() == &AssetGroup::Crypto)
  {
    let sym = pair.symbol().clone();
    if !chosen.contains(&sym) {
      chosen.push(sym);
      if chosen.len() == 2 {
        break;
      }
    }
  }
  if chosen.len() < 2 {
    for pair in pairs {
      let sym = pair.symbol().clone();
      if !chosen.contains(&sym) {
        chosen.push(sym);
        if chosen.len() == 2 {
          break;
        }
      }
    }
  }
  let first = chosen.first().cloned();
  let second = chosen.get(1).cloned();
  (first, second)
}

fn extract_first_trader(data: Option<&JsonValue>, entity_key: &'static str) -> Option<EvmAddress> {
  let root = data?.try_unwrap_object_ref().ok()?;
  let rows = root
    .get(&Utf8Bytes::from_static(entity_key))?
    .try_unwrap_array_ref()
    .ok()?;
  for row in rows.iter() {
    let Ok(obj) = row.try_unwrap_object_ref() else {
      continue;
    };
    let Some(raw) = obj
      .get(&Utf8Bytes::from_static("trader"))
      .and_then(|v| v.try_unwrap_str_ref().ok())
    else {
      continue;
    };
    if let Ok(addr) = EvmAddress::from_hex(raw.as_str())
      && !addr.is_zero()
    {
      return Some(addr);
    }
  }
  None
}

#[test]
#[ignore = "live network test against Ostium public REST, Subgraph, and Legacy Metadata APIs"]
fn tier0_sync_public_rest_strict_serde() {
  let chain_id = target_chain();
  let client = live_ureq_client(chain_id);
  let mut failures = Vec::new();

  // 1. GET /v1/status
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetStatus (GET /v1/status)",
    client.execute(&GetStatus::new()),
  ) {
    let h = resp.headers().clone();
    let status = resp.into_body();
    check_cond(
      &mut failures,
      "GetStatus (GET /v1/status)",
      status.prices().pairs() > 0 && status.time().as_millis() > 0,
      "expected non-zero cached pairs and server time",
    );
    Some(h)
  } else {
    None
  };
  pace(hdrs.as_ref());

  // 2. GET /v1/pairs
  let mut primary_pair = None;
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetPairs (GET /v1/pairs)",
    client.execute(&GetPairs::new().with_chain_id(chain_id).with_first(1_000)),
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetPairs (GET /v1/pairs)",
      body.chain_id() == chain_id && !body.pairs().is_empty(),
      "expected matching chainId and non-empty pairs",
    );
    let (first, _) = pick_two_active_pairs(body.pairs());
    primary_pair = first;
    Some(h)
  } else {
    None
  };
  pace(hdrs.as_ref());

  // 3. GET /v1/market-hours
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetMarketHours (GET /v1/market-hours)",
    client.execute(&GetMarketHours::new()),
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetMarketHours (GET /v1/market-hours)",
      !body.schedules().is_empty() && !body.markets().is_empty(),
      "expected non-empty schedules and markets maps",
    );
    if let Some(ref pair) = primary_pair {
      check_cond(
        &mut failures,
        "GetMarketHours (GET /v1/market-hours)",
        body.schedule_for_pair(pair).is_some(),
        "expected schedule mapping for discovered pair",
      );
    }
    Some(h)
  } else {
    None
  };
  pace(hdrs.as_ref());

  // 4. GET /v1/prices
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetPrices (GET /v1/prices)",
    client.execute(&GetPrices::new()),
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetPrices (GET /v1/prices)",
      !body.prices().is_empty() && body.generated_at().as_millis() > 0,
      "expected non-empty prices snapshot",
    );
    if primary_pair.is_none() {
      primary_pair = body.prices().first().map(|p| p.pair().clone());
    }
    Some(h)
  } else {
    None
  };
  pace(hdrs.as_ref());

  if let Some(ref pair) = primary_pair {
    // 5. GET /v1/prices/{pair}
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetPairPrice (GET /v1/prices/{pair})",
      client.execute(&GetPairPrice::new(pair.clone())),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetPairPrice (GET /v1/prices/{pair})",
        body.price().pair() == pair
          && body.price().bid().is_positive()
          && body.price().ask().is_positive(),
        "expected matching pair with positive bid/ask",
      );
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());

    // 6. POST /v1/ohlc
    let now = now_unix_sec();
    let ohlc_req = OhlcRequest::new(
      pair.clone(),
      TimestampSec::new(now - 86_400),
      TimestampSec::new(now),
      OhlcResolution::Min60,
    );
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "PostOhlc (POST /v1/ohlc)",
      client.execute(&PostOhlc::new(ohlc_req)),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "PostOhlc (POST /v1/ohlc)",
        !body.data().is_empty(),
        "expected non-empty 24h OHLC candle series for 24/7 pair",
      );
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());

    // 7. GET /v1/depth/{pair}/quote
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetDepthQuote (GET /v1/depth/{pair}/quote)",
      client.execute(&GetDepthQuote::new(pair.clone(), Decimal::from(1_000_u32))),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetDepthQuote (GET /v1/depth/{pair}/quote)",
        body.pair() == pair && body.mid().is_positive(),
        "expected matching pair with positive mid price",
      );
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());

    // 8. GET /v1/depth/{pair}
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetDepthLadder (GET /v1/depth/{pair})",
      client.execute(&GetDepthLadder::new(pair.clone()).with_steps(10)),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetDepthLadder (GET /v1/depth/{pair})",
        body.pair() == pair && !body.asks().is_empty() && !body.bids().is_empty(),
        "expected matching pair with non-empty asks and bids ladders",
      );
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  } else {
    for op in [
      "GetPairPrice (GET /v1/prices/{pair})",
      "PostOhlc (POST /v1/ohlc)",
      "GetDepthQuote (GET /v1/depth/{pair}/quote)",
      "GetDepthLadder (GET /v1/depth/{pair})",
    ] {
      record_failure(&mut failures, op, "skipped: no pair discovered");
    }
  }

  // 9. GET /PricePublish/latest-prices (legacy metadata host)
  let legacy_asset = if let Some(resp) = run_call(
    &mut failures,
    "GetLegacyLatestPrices (GET /PricePublish/latest-prices)",
    client.execute(&GetLegacyLatestPrices::new()),
  ) {
    let ticks = resp.into_body();
    check_cond(
      &mut failures,
      "GetLegacyLatestPrices (GET /PricePublish/latest-prices)",
      !ticks.is_empty(),
      "expected non-empty legacy price tick list",
    );
    ticks
      .iter()
      .find(|t| t.is_market_open())
      .or_else(|| ticks.first())
      .map(|t| format!("{}{}", t.from().as_str(), t.to().as_str()))
  } else {
    None
  };
  pace(None);

  // 10. GET /PricePublish/latest-price?asset=... (legacy metadata host)
  if let Some(asset) = legacy_asset {
    if let Some(resp) = run_call(
      &mut failures,
      "GetLegacyLatestPrice (GET /PricePublish/latest-price)",
      client.execute(&GetLegacyLatestPrice::new(asset)),
    ) {
      let tick = resp.into_body();
      check_cond(
        &mut failures,
        "GetLegacyLatestPrice (GET /PricePublish/latest-price)",
        tick.mid().is_positive(),
        "expected positive legacy mid price",
      );
    }
    pace(None);
  } else {
    record_failure(
      &mut failures,
      "GetLegacyLatestPrice (GET /PricePublish/latest-price)",
      "skipped: GetLegacyLatestPrices yielded no asset",
    );
  }

  // 11. POST /v1/subgraph/gn — dynamically discover active trader addresses on `chain_id`.
  let mut trade_trader = None;
  let mut limit_trader = None;
  let mut order_trader = None;
  let mut cancelled_trader = None;

  let sg_queries: [(&str, &str, &str); 4] = [
    (
      "trades",
      "PostSubgraphQuery (trades)",
      "{ trades(first: 5, where: { isOpen: true }) { id trader } }",
    ),
    (
      "limits",
      "PostSubgraphQuery (limits)",
      "{ limits(first: 5, where: { isActive: true }) { id trader } }",
    ),
    (
      "orders",
      "PostSubgraphQuery (orders)",
      "{ orders(first: 5, where: { isPending: false }) { id trader } }",
    ),
    (
      "orders",
      "PostSubgraphQuery (cancelled orders)",
      "{ orders(first: 5, where: { isCancelled: true }) { id trader } }",
    ),
  ];

  for (idx, (entity, label, query)) in sg_queries.iter().enumerate() {
    let op =
      PostSubgraphQuery::<JsonValue>::new(SubgraphRequest::new(*query)).with_chain_id(chain_id);
    let hdrs = if let Some(resp) = run_call(&mut failures, label, client.execute(&op)) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        label,
        !body.has_errors() && body.data().is_some(),
        "expected error-free subgraph data payload",
      );
      let trader = extract_first_trader(body.data(), entity);
      match idx {
        0 => trade_trader = trader,
        1 => limit_trader = trader,
        2 => order_trader = trader,
        3 => cancelled_trader = trader,
        _ => {}
      }
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  }

  let fallback_trader = trade_trader.or(limit_trader).or(order_trader);

  // 12. GET /v1/trades
  if let Some(trader) = trade_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetTrades (GET /v1/trades)",
      client.execute(
        &GetTrades::new(trader)
          .with_chain_id(chain_id)
          .with_first(10),
      ),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetTrades (GET /v1/trades)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      if trade_trader.is_some() {
        check_cond(
          &mut failures,
          "GetTrades (GET /v1/trades)",
          !body.trades().is_empty(),
          "expected non-empty open trades for subgraph-discovered trader",
        );
      }
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  } else {
    record_failure(
      &mut failures,
      "GetTrades (GET /v1/trades)",
      "skipped: subgraph yielded no trader address",
    );
  }

  // 13. GET /v1/limits
  if let Some(trader) = limit_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetLimits (GET /v1/limits)",
      client.execute(
        &GetLimits::new(trader)
          .with_chain_id(chain_id)
          .with_first(10),
      ),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetLimits (GET /v1/limits)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      if limit_trader.is_some() {
        check_cond(
          &mut failures,
          "GetLimits (GET /v1/limits)",
          !body.limits().is_empty(),
          "expected non-empty active limits for subgraph-discovered trader",
        );
      }
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  } else {
    record_failure(
      &mut failures,
      "GetLimits (GET /v1/limits)",
      "skipped: subgraph yielded no trader address",
    );
  }

  // 14. GET /v1/orders (recent fills + cancelled orders)
  if let Some(trader) = order_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetOrders (GET /v1/orders)",
      client.execute(
        &GetOrders::new(trader)
          .with_chain_id(chain_id)
          .with_first(25),
      ),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetOrders (GET /v1/orders)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      if order_trader.is_some() {
        check_cond(
          &mut failures,
          "GetOrders (GET /v1/orders)",
          !body.orders().is_empty(),
          "expected non-empty settled orders for subgraph-discovered trader",
        );
      }
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  } else {
    record_failure(
      &mut failures,
      "GetOrders (GET /v1/orders)",
      "skipped: subgraph yielded no trader address",
    );
  }

  if let Some(trader) = cancelled_trader {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetOrders (GET /v1/orders?isCancelled=true)",
      client.execute(
        &GetOrders::new(trader)
          .with_chain_id(chain_id)
          .with_first(25)
          .with_is_cancelled(true),
      ),
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetOrders (GET /v1/orders?isCancelled=true)",
        body.is_cancelled() == Some(true) && !body.orders().is_empty(),
        "expected echoed isCancelled=true and non-empty cancelled orders",
      );
      Some(h)
    } else {
      None
    };
    pace(hdrs.as_ref());
  }

  finish_live_failures(
    &format!("tier0_sync_public_rest_strict_serde ({chain_id})"),
    &failures,
  );
}

#[tokio::test(flavor = "current_thread")]
#[ignore = "live network test against Ostium public REST, Subgraph, and Legacy Metadata APIs (async reqwest)"]
async fn tier0_async_public_rest_strict_serde() {
  let chain_id = target_chain();
  let client = live_reqwest_client(chain_id);
  let mut failures = Vec::new();

  // 1. GET /v1/status
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetStatus (async GET /v1/status)",
    client.execute(&GetStatus::new()).await,
  ) {
    let h = resp.headers().clone();
    let status = resp.into_body();
    check_cond(
      &mut failures,
      "GetStatus (async GET /v1/status)",
      status.prices().pairs() > 0 && status.time().as_millis() > 0,
      "expected non-zero cached pairs and server time",
    );
    Some(h)
  } else {
    None
  };
  pace_async(hdrs.as_ref()).await;

  // 2. GET /v1/pairs
  let mut primary_pair = None;
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetPairs (async GET /v1/pairs)",
    client
      .execute(&GetPairs::new().with_chain_id(chain_id).with_first(1_000))
      .await,
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetPairs (async GET /v1/pairs)",
      body.chain_id() == chain_id && !body.pairs().is_empty(),
      "expected matching chainId and non-empty pairs",
    );
    let (first, _) = pick_two_active_pairs(body.pairs());
    primary_pair = first;
    Some(h)
  } else {
    None
  };
  pace_async(hdrs.as_ref()).await;

  // 3. GET /v1/market-hours
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetMarketHours (async GET /v1/market-hours)",
    client.execute(&GetMarketHours::new()).await,
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetMarketHours (async GET /v1/market-hours)",
      !body.schedules().is_empty() && !body.markets().is_empty(),
      "expected non-empty schedules and markets maps",
    );
    Some(h)
  } else {
    None
  };
  pace_async(hdrs.as_ref()).await;

  // 4. GET /v1/prices
  let hdrs = if let Some(resp) = run_call(
    &mut failures,
    "GetPrices (async GET /v1/prices)",
    client.execute(&GetPrices::new()).await,
  ) {
    let h = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      &mut failures,
      "GetPrices (async GET /v1/prices)",
      !body.prices().is_empty() && body.generated_at().as_millis() > 0,
      "expected non-empty prices snapshot",
    );
    if primary_pair.is_none() {
      primary_pair = body.prices().first().map(|p| p.pair().clone());
    }
    Some(h)
  } else {
    None
  };
  pace_async(hdrs.as_ref()).await;

  if let Some(ref pair) = primary_pair {
    // 5. GET /v1/prices/{pair}
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetPairPrice (async GET /v1/prices/{pair})",
      client.execute(&GetPairPrice::new(pair.clone())).await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetPairPrice (async GET /v1/prices/{pair})",
        body.price().pair() == pair && body.price().mid().is_positive(),
        "expected matching pair with positive mid",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;

    // 6. POST /v1/ohlc
    let now = now_unix_sec();
    let ohlc_req = OhlcRequest::new(
      pair.clone(),
      TimestampSec::new(now - 86_400),
      TimestampSec::new(now),
      OhlcResolution::Min60,
    );
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "PostOhlc (async POST /v1/ohlc)",
      client.execute(&PostOhlc::new(ohlc_req)).await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "PostOhlc (async POST /v1/ohlc)",
        !body.data().is_empty(),
        "expected non-empty OHLC candle series",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;

    // 7. GET /v1/depth/{pair}/quote
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetDepthQuote (async GET /v1/depth/{pair}/quote)",
      client
        .execute(&GetDepthQuote::new(pair.clone(), Decimal::from(1_000_u32)))
        .await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetDepthQuote (async GET /v1/depth/{pair}/quote)",
        body.pair() == pair && body.mid().is_positive(),
        "expected matching pair with positive mid",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;

    // 8. GET /v1/depth/{pair}
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetDepthLadder (async GET /v1/depth/{pair})",
      client
        .execute(&GetDepthLadder::new(pair.clone()).with_steps(10))
        .await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetDepthLadder (async GET /v1/depth/{pair})",
        body.pair() == pair && !body.asks().is_empty() && !body.bids().is_empty(),
        "expected non-empty depth ladder",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;
  } else {
    for op in [
      "GetPairPrice (async GET /v1/prices/{pair})",
      "PostOhlc (async POST /v1/ohlc)",
      "GetDepthQuote (async GET /v1/depth/{pair}/quote)",
      "GetDepthLadder (async GET /v1/depth/{pair})",
    ] {
      record_failure(&mut failures, op, "skipped: no pair discovered");
    }
  }

  // 9. GET /PricePublish/latest-prices
  let legacy_asset = if let Some(resp) = run_call(
    &mut failures,
    "GetLegacyLatestPrices (async GET /PricePublish/latest-prices)",
    client.execute(&GetLegacyLatestPrices::new()).await,
  ) {
    let ticks = resp.into_body();
    check_cond(
      &mut failures,
      "GetLegacyLatestPrices (async GET /PricePublish/latest-prices)",
      !ticks.is_empty(),
      "expected non-empty legacy price list",
    );
    ticks
      .iter()
      .find(|t| t.is_market_open())
      .or_else(|| ticks.first())
      .map(|t| format!("{}{}", t.from().as_str(), t.to().as_str()))
  } else {
    None
  };
  pace_async(None).await;

  // 10. GET /PricePublish/latest-price?asset=...
  if let Some(asset) = legacy_asset {
    if let Some(resp) = run_call(
      &mut failures,
      "GetLegacyLatestPrice (async GET /PricePublish/latest-price)",
      client.execute(&GetLegacyLatestPrice::new(asset)).await,
    ) {
      check_cond(
        &mut failures,
        "GetLegacyLatestPrice (async GET /PricePublish/latest-price)",
        resp.into_body().mid().is_positive(),
        "expected positive legacy mid price",
      );
    }
    pace_async(None).await;
  } else {
    record_failure(
      &mut failures,
      "GetLegacyLatestPrice (async GET /PricePublish/latest-price)",
      "skipped: GetLegacyLatestPrices yielded no asset",
    );
  }

  // 11. POST /v1/subgraph/gn
  let mut trade_trader = None;
  let mut limit_trader = None;
  let mut order_trader = None;

  for (idx, (entity, label, query)) in [
    (
      "trades",
      "PostSubgraphQuery (async trades)",
      "{ trades(first: 5, where: { isOpen: true }) { id trader } }",
    ),
    (
      "limits",
      "PostSubgraphQuery (async limits)",
      "{ limits(first: 5, where: { isActive: true }) { id trader } }",
    ),
    (
      "orders",
      "PostSubgraphQuery (async orders)",
      "{ orders(first: 5, where: { isPending: false }) { id trader } }",
    ),
  ]
  .iter()
  .enumerate()
  {
    let op =
      PostSubgraphQuery::<JsonValue>::new(SubgraphRequest::new(*query)).with_chain_id(chain_id);
    let hdrs = if let Some(resp) = run_call(&mut failures, label, client.execute(&op).await) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        label,
        !body.has_errors() && body.data().is_some(),
        "expected error-free subgraph data payload",
      );
      let trader = extract_first_trader(body.data(), entity);
      match idx {
        0 => trade_trader = trader,
        1 => limit_trader = trader,
        2 => order_trader = trader,
        _ => {}
      }
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;
  }

  let fallback_trader = trade_trader.or(limit_trader).or(order_trader);

  // 12. GET /v1/trades
  if let Some(trader) = trade_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetTrades (async GET /v1/trades)",
      client
        .execute(
          &GetTrades::new(trader)
            .with_chain_id(chain_id)
            .with_first(10),
        )
        .await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetTrades (async GET /v1/trades)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;
  } else {
    record_failure(
      &mut failures,
      "GetTrades (async GET /v1/trades)",
      "skipped: subgraph yielded no trader address",
    );
  }

  // 13. GET /v1/limits
  if let Some(trader) = limit_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetLimits (async GET /v1/limits)",
      client
        .execute(
          &GetLimits::new(trader)
            .with_chain_id(chain_id)
            .with_first(10),
        )
        .await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetLimits (async GET /v1/limits)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;
  } else {
    record_failure(
      &mut failures,
      "GetLimits (async GET /v1/limits)",
      "skipped: subgraph yielded no trader address",
    );
  }

  // 14. GET /v1/orders
  if let Some(trader) = order_trader.or(fallback_trader) {
    let hdrs = if let Some(resp) = run_call(
      &mut failures,
      "GetOrders (async GET /v1/orders)",
      client
        .execute(
          &GetOrders::new(trader)
            .with_chain_id(chain_id)
            .with_first(25),
        )
        .await,
    ) {
      let h = resp.headers().clone();
      let body = resp.into_body();
      check_cond(
        &mut failures,
        "GetOrders (async GET /v1/orders)",
        body.trader() == trader && body.chain_id() == chain_id,
        "expected matching trader and chainId",
      );
      Some(h)
    } else {
      None
    };
    pace_async(hdrs.as_ref()).await;
  } else {
    record_failure(
      &mut failures,
      "GetOrders (async GET /v1/orders)",
      "skipped: subgraph yielded no trader address",
    );
  }

  finish_live_failures(
    &format!("tier0_async_public_rest_strict_serde ({chain_id})"),
    &failures,
  );
}

#[test]
#[ignore = "live network test against Ostium public WebSocket /v1/prices/stream (sync tungstenite)"]
fn tier0_sync_public_ws_strict_serde() {
  let chain_id = target_chain();
  let http = live_ureq_client(chain_id);
  let pairs_resp = http
    .execute(&GetPairs::new().with_chain_id(chain_id).with_first(1_000))
    .expect("GET /v1/pairs failed during WS pair discovery")
    .into_body();
  let (Some(primary_pair), Some(secondary_pair)) = pick_two_active_pairs(pairs_resp.pairs()) else {
    panic!("expected at least two listed pairs from GET /v1/pairs");
  };

  let mut failures = Vec::new();

  // Connection A: unfiltered all-pairs stream -> Connected, Snapshot, Tick.
  match TungsteniteWsClient::connect_default(&WsClientOptions::official(chain_id)) {
    Ok(mut ws) => {
      let mut saw_connected = false;
      let mut saw_snapshot = false;
      let mut saw_tick = false;
      let deadline = Instant::now() + Duration::from_secs(20);
      while Instant::now() < deadline && !(saw_connected && saw_snapshot && saw_tick) {
        match ws.next_event(Some(Duration::from_secs(5))) {
          Ok(Some(WsPriceEvent::Connected)) => saw_connected = true,
          Ok(Some(WsPriceEvent::Snapshot(snap))) => {
            check_cond(
              &mut failures,
              "sync WS unfiltered snapshot",
              !snap.data().is_empty() && !ws.price_cache().is_empty(),
              "expected non-empty unfiltered snapshot and price cache",
            );
            saw_snapshot = true;
          }
          Ok(Some(WsPriceEvent::Tick(tick))) => {
            check_cond(
              &mut failures,
              "sync WS unfiltered tick",
              tick.data().mid().is_positive(),
              "expected positive mid price on tick",
            );
            saw_tick = true;
          }
          Ok(Some(_)) | Ok(None) => {}
          Err(err) => {
            record_failure(
              &mut failures,
              "sync WS unfiltered stream",
              format!("{err:?}"),
            );
            break;
          }
        }
      }
      check_cond(
        &mut failures,
        "sync WS unfiltered stream",
        saw_connected && saw_snapshot && saw_tick,
        "did not observe Connected + Snapshot + Tick before deadline",
      );
      let _ = ws.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "sync WS unfiltered connect",
      format!("{err:?}"),
    ),
  }

  // Connection B: filtered stream -> Snapshot(1), dynamic subscribe(2) + Ack + Tick,
  // dynamic unsubscribe(1) + Ack.
  let filtered_opts = WsClientOptions::official(chain_id).with_pair(primary_pair.clone());
  match TungsteniteWsClient::connect_default(&filtered_opts) {
    Ok(mut ws) => {
      let mut saw_snapshot = false;
      let deadline = Instant::now() + Duration::from_secs(15);
      while Instant::now() < deadline && !saw_snapshot {
        match ws.next_event(Some(Duration::from_secs(5))) {
          Ok(Some(WsPriceEvent::Connected)) => {}
          Ok(Some(WsPriceEvent::Snapshot(snap))) => {
            check_cond(
              &mut failures,
              "sync WS filtered snapshot",
              snap.data().len() == 1 && snap.data()[0].pair() == &primary_pair,
              "expected single-pair filtered snapshot matching primary_pair",
            );
            saw_snapshot = true;
          }
          Ok(Some(_)) | Ok(None) => {}
          Err(err) => {
            record_failure(
              &mut failures,
              "sync WS filtered snapshot",
              format!("{err:?}"),
            );
            break;
          }
        }
      }

      if saw_snapshot {
        if let Err(err) = ws.subscribe(core::slice::from_ref(&secondary_pair)) {
          record_failure(&mut failures, "sync WS subscribe", format!("{err:?}"));
        } else {
          let mut saw_sub_ack = false;
          let mut saw_tick = false;
          let sub_deadline = Instant::now() + Duration::from_secs(20);
          while Instant::now() < sub_deadline && !(saw_sub_ack && saw_tick) {
            match ws.next_event(Some(Duration::from_secs(5))) {
              Ok(Some(WsPriceEvent::Ack(ack))) if ack.action() == WsAckFor::Subscribe => {
                check_cond(
                  &mut failures,
                  "sync WS subscribe ack",
                  ack.pair_count() == Some(2),
                  "expected pairCount == Some(2) after subscribing second pair",
                );
                saw_sub_ack = true;
              }
              Ok(Some(WsPriceEvent::Tick(tick))) => {
                check_cond(
                  &mut failures,
                  "sync WS filtered tick",
                  tick.data().mid().is_positive(),
                  "expected positive mid on tick",
                );
                saw_tick = true;
              }
              Ok(Some(_)) | Ok(None) => {}
              Err(err) => {
                record_failure(&mut failures, "sync WS subscribe loop", format!("{err:?}"));
                break;
              }
            }
          }
          check_cond(
            &mut failures,
            "sync WS subscribe + tick",
            saw_sub_ack && saw_tick,
            "did not observe subscribe Ack and live Tick before deadline",
          );
        }

        thread::sleep(WS_CONTROL_PACE);

        if let Err(err) = ws.unsubscribe(core::slice::from_ref(&secondary_pair)) {
          record_failure(&mut failures, "sync WS unsubscribe", format!("{err:?}"));
        } else {
          let mut saw_unsub_ack = false;
          let unsub_deadline = Instant::now() + Duration::from_secs(15);
          while Instant::now() < unsub_deadline && !saw_unsub_ack {
            match ws.next_event(Some(Duration::from_secs(5))) {
              Ok(Some(WsPriceEvent::Ack(ack))) if ack.action() == WsAckFor::Unsubscribe => {
                check_cond(
                  &mut failures,
                  "sync WS unsubscribe ack",
                  ack.pair_count() == Some(1),
                  "expected pairCount == Some(1) after unsubscribing second pair",
                );
                saw_unsub_ack = true;
              }
              Ok(Some(_)) | Ok(None) => {}
              Err(err) => {
                record_failure(
                  &mut failures,
                  "sync WS unsubscribe loop",
                  format!("{err:?}"),
                );
                break;
              }
            }
          }
          check_cond(
            &mut failures,
            "sync WS unsubscribe ack",
            saw_unsub_ack,
            "did not observe unsubscribe Ack before deadline",
          );
        }
        check_cond(
          &mut failures,
          "sync WS price_cache",
          ws.price_cache().get(&primary_pair).is_some(),
          "expected primary_pair cached in PriceCache",
        );
      } else {
        record_failure(
          &mut failures,
          "sync WS filtered snapshot",
          "did not observe initial filtered Snapshot before deadline",
        );
      }
      let _ = ws.close();
    }
    Err(err) => record_failure(
      &mut failures,
      "sync WS filtered connect",
      format!("{err:?}"),
    ),
  }

  finish_live_failures(
    &format!("tier0_sync_public_ws_strict_serde ({chain_id})"),
    &failures,
  );
}

#[tokio::test(flavor = "current_thread")]
#[ignore = "live network test against Ostium public WebSocket /v1/prices/stream (async tokio-tungstenite)"]
async fn tier0_async_public_ws_strict_serde() {
  let chain_id = target_chain();
  let http = live_reqwest_client(chain_id);
  let pairs_resp = http
    .execute(&GetPairs::new().with_chain_id(chain_id).with_first(1_000))
    .await
    .expect("async GET /v1/pairs failed during WS pair discovery")
    .into_body();
  let (Some(primary_pair), Some(secondary_pair)) = pick_two_active_pairs(pairs_resp.pairs()) else {
    panic!("expected at least two listed pairs from async GET /v1/pairs");
  };

  let mut failures = Vec::new();
  let filtered_opts = WsClientOptions::official(chain_id).with_pair(primary_pair.clone());
  match TokioTungsteniteWsClient::connect_default(&filtered_opts).await {
    Ok(mut ws) => {
      let mut saw_snapshot = false;
      let deadline = Instant::now() + Duration::from_secs(15);
      while Instant::now() < deadline && !saw_snapshot {
        match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
          Ok(Ok(WsPriceEvent::Connected)) => {}
          Ok(Ok(WsPriceEvent::Snapshot(snap))) => {
            check_cond(
              &mut failures,
              "async WS filtered snapshot",
              snap.data().len() == 1 && snap.data()[0].pair() == &primary_pair,
              "expected single-pair filtered snapshot matching primary_pair",
            );
            saw_snapshot = true;
          }
          Ok(Ok(_)) | Err(_) => {}
          Ok(Err(err)) => {
            record_failure(
              &mut failures,
              "async WS filtered snapshot",
              format!("{err:?}"),
            );
            break;
          }
        }
      }

      if saw_snapshot {
        if let Err(err) = ws.subscribe(core::slice::from_ref(&secondary_pair)).await {
          record_failure(&mut failures, "async WS subscribe", format!("{err:?}"));
        } else {
          let mut saw_sub_ack = false;
          let mut saw_tick = false;
          let sub_deadline = Instant::now() + Duration::from_secs(20);
          while Instant::now() < sub_deadline && !(saw_sub_ack && saw_tick) {
            match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
              Ok(Ok(WsPriceEvent::Ack(ack))) if ack.action() == WsAckFor::Subscribe => {
                check_cond(
                  &mut failures,
                  "async WS subscribe ack",
                  ack.pair_count() == Some(2),
                  "expected pairCount == Some(2) after subscribing second pair",
                );
                saw_sub_ack = true;
              }
              Ok(Ok(WsPriceEvent::Tick(tick))) => {
                check_cond(
                  &mut failures,
                  "async WS filtered tick",
                  tick.data().mid().is_positive(),
                  "expected positive mid on tick",
                );
                saw_tick = true;
              }
              Ok(Ok(_)) | Err(_) => {}
              Ok(Err(err)) => {
                record_failure(&mut failures, "async WS subscribe loop", format!("{err:?}"));
                break;
              }
            }
          }
          check_cond(
            &mut failures,
            "async WS subscribe + tick",
            saw_sub_ack && saw_tick,
            "did not observe subscribe Ack and live Tick before deadline",
          );
        }

        tokio::time::sleep(WS_CONTROL_PACE).await;

        if let Err(err) = ws.unsubscribe(core::slice::from_ref(&secondary_pair)).await {
          record_failure(&mut failures, "async WS unsubscribe", format!("{err:?}"));
        } else {
          let mut saw_unsub_ack = false;
          let unsub_deadline = Instant::now() + Duration::from_secs(15);
          while Instant::now() < unsub_deadline && !saw_unsub_ack {
            match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
              Ok(Ok(WsPriceEvent::Ack(ack))) if ack.action() == WsAckFor::Unsubscribe => {
                check_cond(
                  &mut failures,
                  "async WS unsubscribe ack",
                  ack.pair_count() == Some(1),
                  "expected pairCount == Some(1) after unsubscribing second pair",
                );
                saw_unsub_ack = true;
              }
              Ok(Ok(_)) | Err(_) => {}
              Ok(Err(err)) => {
                record_failure(
                  &mut failures,
                  "async WS unsubscribe loop",
                  format!("{err:?}"),
                );
                break;
              }
            }
          }
          check_cond(
            &mut failures,
            "async WS unsubscribe ack",
            saw_unsub_ack,
            "did not observe unsubscribe Ack before deadline",
          );
        }
        check_cond(
          &mut failures,
          "async WS price_cache",
          ws.price_cache().get(&primary_pair).is_some(),
          "expected primary_pair cached in PriceCache",
        );
      } else {
        record_failure(
          &mut failures,
          "async WS filtered snapshot",
          "did not observe initial filtered Snapshot before deadline",
        );
      }
      let _ = ws.close().await;
    }
    Err(err) => record_failure(
      &mut failures,
      "async WS filtered connect",
      format!("{err:?}"),
    ),
  }

  finish_live_failures(
    &format!("tier0_async_public_ws_strict_serde ({chain_id})"),
    &failures,
  );
}
