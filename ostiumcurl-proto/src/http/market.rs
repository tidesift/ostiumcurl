//! Transport-blind Ostium public Market Data, Liquidity, Market Hours, Status, and Legacy
//! Metadata REST operations.

use ostiumcurl_types::{
  ChainId, Decimal, PairSymbol, ThinVec, Utf8Bytes,
  rest::{
    depth::{DepthLadder, DepthQuote},
    market_hours::MarketHoursResponse,
    ohlc::{OhlcRequest, OhlcResponse},
    pairs::PairsResponse,
    prices::{LegacyPriceTick, PricesResponse, SinglePriceResponse},
    status::ServiceStatus,
  },
};
use tidecurl_utils::{
  EncodedBody, HttpMethod, JsonCodec, QueryBuilder, http::encode_path_segment, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_ostium_json},
  network::{EndpointHost, MAX_PAGE_FIRST, MAX_PAGE_SKIP, MIN_PAGE_FIRST},
  rate_limit::RateLimitBucket,
};

fn encode_builder_get(path_and_query: Utf8Bytes) -> EncodedRequest {
  EncodedRequest::new(
    EndpointHost::BuilderRest,
    None,
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    RateLimitBucket::GeneralRest,
    1,
    true,
  )
}

pub(crate) fn validate_pagination(
  first: Option<u32>,
  skip: Option<u32>,
) -> Result<(), EncodeError> {
  if let Some(f) = first
    && !(MIN_PAGE_FIRST..=MAX_PAGE_FIRST).contains(&f)
  {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "pagination `first` must be in 1..=1000",
    )));
  }
  if let Some(s) = skip
    && s > MAX_PAGE_SKIP
  {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "pagination `skip` must be in 0..=5000",
    )));
  }
  Ok(())
}

/// Checks Builder API and price-feed health (`GET /v1/status`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetStatus;

impl HttpOperation for GetStatus {
  type Response = ServiceStatus;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_builder_get(Utf8Bytes::from_static("/v1/status")))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Lists perpetual trading pairs and live open interest (`GET /v1/pairs`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPairs {
  /// Optional Arbitrum chain override (`42161` or `421614`; read endpoints serve either chain).
  #[view(option, default(value = None))]
  chain_id: Option<ChainId>,
  /// Optional page size (`1..=1000`, server default `100`).
  #[view(option, default(value = None))]
  first: Option<u32>,
  /// Optional row offset (`0..=5000`, server default `0`).
  #[view(option, default(value = None))]
  skip: Option<u32>,
}

impl HttpOperation for GetPairs {
  type Response = PairsResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_pagination(self.first, self.skip)?;
    let mut query = QueryBuilder::new();
    if let Some(chain_id) = self.chain_id {
      query.push_u64("chainId", chain_id.as_u64());
    }
    if let Some(first) = self.first {
      query.push_u64("first", u64::from(first));
    }
    if let Some(skip) = self.skip {
      query.push_u64("skip", u64::from(skip));
    }
    Ok(encode_builder_get(utf8_from_string(
      query.finish("/v1/pairs"),
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Fetches all IANA-timezone market-hours schedules and pair mappings (`GET /v1/market-hours`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetMarketHours;

impl HttpOperation for GetMarketHours {
  type Response = MarketHoursResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_builder_get(Utf8Bytes::from_static(
      "/v1/market-hours",
    )))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Fetches the latest scheduled price snapshot across all markets (`GET /v1/prices`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetPrices;

impl HttpOperation for GetPrices {
  type Response = PricesResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_builder_get(Utf8Bytes::from_static("/v1/prices")))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Fetches the latest scheduled price snapshot for a single pair (`GET /v1/prices/{pair}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPairPrice {
  /// Hyphenated pair symbol (`BASE-QUOTE`, e.g. `BTC-USD`).
  pair: PairSymbol,
}

impl HttpOperation for GetPairPrice {
  type Response = SinglePriceResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.pair.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "pair symbol must not be empty",
      )));
    }
    let path = encode_path_segment("/v1/prices/", self.pair.as_str());
    Ok(encode_builder_get(utf8_from_string(path)))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Queries historical OHLC candlesticks (`POST /v1/ohlc`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostOhlc {
  /// Candlestick request body (bounds in Unix seconds; returned candles are in Unix milliseconds).
  request: OhlcRequest,
}

impl From<OhlcRequest> for PostOhlc {
  #[inline]
  fn from(request: OhlcRequest) -> Self {
    Self { request }
  }
}

impl HttpOperation for PostOhlc {
  type Response = OhlcResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.pair().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "ohlc pair symbol must not be empty",
      )));
    }
    if self.request.from_timestamp_seconds() > self.request.to_timestamp_seconds() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "ohlc fromTimestampSeconds must be <= toTimestampSeconds",
      )));
    }
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::BuilderRest,
      None,
      HttpMethod::Post,
      Utf8Bytes::from_static("/v1/ohlc"),
      EncodedBody::Json(bytes),
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Quotes dynamic price impact for a specific USD notional size (`GET /v1/depth/{pair}/quote`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetDepthQuote {
  /// Hyphenated pair symbol (`BASE-QUOTE`, e.g. `BTC-USD`).
  pair: PairSymbol,
  /// Requested notional trade size in USD (strictly positive).
  size_usd: Decimal,
}

impl HttpOperation for GetDepthQuote {
  type Response = DepthQuote;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.pair.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "depth quote pair symbol must not be empty",
      )));
    }
    if !self.size_usd.is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "depth quote sizeUsd must be strictly positive",
      )));
    }
    let mut path = encode_path_segment("/v1/depth/", self.pair.as_str());
    path.push_str("/quote");
    let mut query = QueryBuilder::new();
    query.push_display("sizeUsd", self.size_usd);
    Ok(encode_builder_get(utf8_from_string(query.finish(&path))))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Fetches the synthetic cumulative price-impact liquidity ladder (`GET /v1/depth/{pair}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetDepthLadder {
  /// Hyphenated pair symbol (`BASE-QUOTE`, e.g. `BTC-USD`).
  pair: PairSymbol,
  /// Optional number of ladder steps to request.
  #[view(option, default(value = None))]
  steps: Option<u32>,
}

impl HttpOperation for GetDepthLadder {
  type Response = DepthLadder;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.pair.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "depth ladder pair symbol must not be empty",
      )));
    }
    if self.steps == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "depth ladder steps must be greater than zero",
      )));
    }
    let path = encode_path_segment("/v1/depth/", self.pair.as_str());
    let mut query = QueryBuilder::new();
    if let Some(steps) = self.steps {
      query.push_u64("steps", u64::from(steps));
    }
    Ok(encode_builder_get(utf8_from_string(query.finish(&path))))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Legacy read-only adapter fetching all latest prices from `metadata-backend.ostium.io`
/// (`GET /PricePublish/latest-prices`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetLegacyLatestPrices;

impl HttpOperation for GetLegacyLatestPrices {
  type Response = ThinVec<LegacyPriceTick>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::LegacyMetadata,
      None,
      HttpMethod::Get,
      Utf8Bytes::from_static("/PricePublish/latest-prices"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}

/// Legacy read-only adapter fetching a single asset price from `metadata-backend.ostium.io`
/// (`GET /PricePublish/latest-price?asset=...`, e.g. `EURUSD`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct GetLegacyLatestPrice {
  /// Unhyphenated asset key (for example, `"EURUSD"`).
  #[view(new(into), get(const = false))]
  asset: Utf8Bytes,
}

impl HttpOperation for GetLegacyLatestPrice {
  type Response = LegacyPriceTick;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.asset.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "legacy price asset must not be empty",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("asset", self.asset.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::LegacyMetadata,
      None,
      HttpMethod::Get,
      utf8_from_string(query.finish("/PricePublish/latest-price")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      RateLimitBucket::GeneralRest,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_ostium_json(status, body, codec)
  }
}
