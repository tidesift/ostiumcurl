//! Transport-blind Ostium subgraph-backed portfolio reads (`GET /v1/trades`, `GET /v1/limits`,
//! `GET /v1/orders`) and direct GraphQL fallback (`POST /v1/subgraph/gn`).

use core::marker::PhantomData;

use ostiumcurl_types::{
  ChainId, EvmAddress, OrderAction, TimestampSec, Utf8Bytes,
  rest::{
    portfolio::{LimitsResponse, OrdersResponse, TradesResponse},
    subgraph::{SubgraphRequest, SubgraphResponse},
  },
};
use serde::de::DeserializeOwned;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::{
    market::validate_pagination,
    operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_ostium_json},
  },
  network::EndpointHost,
  rate_limit::RateLimitBucket,
};

fn encode_portfolio_get(path_and_query: Utf8Bytes) -> EncodedRequest {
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

/// Fetches open perpetual positions for a trader wallet (`GET /v1/trades`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetTrades {
  /// Target trader EVM wallet address.
  trader: EvmAddress,
  /// Optional Arbitrum chain override (`42161` or `421614`).
  #[view(option, default(value = None))]
  chain_id: Option<ChainId>,
  /// Optional page size (`1..=1000`, server default `100`).
  #[view(option, default(value = None))]
  first: Option<u32>,
  /// Optional row offset (`0..=5000`, server default `0`).
  #[view(option, default(value = None))]
  skip: Option<u32>,
}

impl HttpOperation for GetTrades {
  type Response = TradesResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_pagination(self.first, self.skip)?;
    let mut query = QueryBuilder::new();
    query.push_display("trader", self.trader);
    if let Some(chain_id) = self.chain_id {
      query.push_u64("chainId", chain_id.as_u64());
    }
    if let Some(first) = self.first {
      query.push_u64("first", u64::from(first));
    }
    if let Some(skip) = self.skip {
      query.push_u64("skip", u64::from(skip));
    }
    Ok(encode_portfolio_get(utf8_from_string(
      query.finish("/v1/trades"),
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

/// Fetches resting limit and stop entry orders for a trader wallet (`GET /v1/limits`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetLimits {
  /// Target trader EVM wallet address.
  trader: EvmAddress,
  /// Optional Arbitrum chain override (`42161` or `421614`).
  #[view(option, default(value = None))]
  chain_id: Option<ChainId>,
  /// Optional page size (`1..=1000`, server default `100`).
  #[view(option, default(value = None))]
  first: Option<u32>,
  /// Optional row offset (`0..=5000`, server default `0`).
  #[view(option, default(value = None))]
  skip: Option<u32>,
}

impl HttpOperation for GetLimits {
  type Response = LimitsResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_pagination(self.first, self.skip)?;
    let mut query = QueryBuilder::new();
    query.push_display("trader", self.trader);
    if let Some(chain_id) = self.chain_id {
      query.push_u64("chainId", chain_id.as_u64());
    }
    if let Some(first) = self.first {
      query.push_u64("first", u64::from(first));
    }
    if let Some(skip) = self.skip {
      query.push_u64("skip", u64::from(skip));
    }
    Ok(encode_portfolio_get(utf8_from_string(
      query.finish("/v1/limits"),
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

/// Fetches settled order fills and cancellations for a trader wallet (`GET /v1/orders`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetOrders {
  /// Target trader EVM wallet address.
  trader: EvmAddress,
  /// Optional Arbitrum chain override (`42161` or `421614`).
  #[view(option, default(value = None))]
  chain_id: Option<ChainId>,
  /// Optional page size (`1..=1000`, server default `100`).
  #[view(option, default(value = None))]
  first: Option<u32>,
  /// Optional row offset (`0..=5000`, server default `0`).
  #[view(option, default(value = None))]
  skip: Option<u32>,
  /// Optional lower timestamp bound in Unix seconds for deep pagination.
  #[view(option, default(value = None))]
  since: Option<TimestampSec>,
  /// Optional order action filter (`Open`, `Close`, `TakeProfit`, `StopLoss`, etc.).
  #[view(option, default(value = None))]
  order_action: Option<OrderAction>,
  /// Optional cancellation status filter.
  #[view(option, default(value = None))]
  is_cancelled: Option<bool>,
}

impl HttpOperation for GetOrders {
  type Response = OrdersResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_pagination(self.first, self.skip)?;
    let mut query = QueryBuilder::new();
    query.push_display("trader", self.trader);
    if let Some(chain_id) = self.chain_id {
      query.push_u64("chainId", chain_id.as_u64());
    }
    if let Some(first) = self.first {
      query.push_u64("first", u64::from(first));
    }
    if let Some(skip) = self.skip {
      query.push_u64("skip", u64::from(skip));
    }
    if let Some(since) = self.since {
      query.push_i64("since", since.as_secs());
    }
    if let Some(ref action) = self.order_action {
      query.push_str("orderAction", action.as_str());
    }
    if let Some(is_cancelled) = self.is_cancelled {
      query.push_bool("isCancelled", is_cancelled);
    }
    Ok(encode_portfolio_get(utf8_from_string(
      query.finish("/v1/orders"),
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

/// Executes a direct GraphQL query against the proxied Ormilabs subgraph
/// (`POST /v1/subgraph/gn[?chainId=...]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PostSubgraphQuery<T> {
  request: SubgraphRequest,
  chain_id: Option<ChainId>,
  _marker: PhantomData<fn() -> T>,
}

impl<T> PostSubgraphQuery<T> {
  /// Creates a new GraphQL subgraph query operation.
  #[inline]
  pub const fn new(request: SubgraphRequest) -> Self {
    Self {
      request,
      chain_id: None,
      _marker: PhantomData,
    }
  }

  /// Targets a specific Arbitrum chain (`42161` or `421614`) via `?chainId=...`.
  #[inline]
  #[must_use]
  pub const fn with_chain_id(mut self, chain_id: ChainId) -> Self {
    self.chain_id = Some(chain_id);
    self
  }

  /// Returns the underlying [`SubgraphRequest`].
  #[inline]
  pub const fn request(&self) -> &SubgraphRequest {
    &self.request
  }

  /// Returns the optional chain override.
  #[inline]
  pub const fn chain_id(&self) -> Option<ChainId> {
    self.chain_id
  }
}

impl<T: DeserializeOwned> HttpOperation for PostSubgraphQuery<T> {
  type Response = SubgraphResponse<T>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.query().trim().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "subgraph GraphQL query must not be empty",
      )));
    }
    let mut query = QueryBuilder::new();
    if let Some(chain_id) = self.chain_id {
      query.push_u64("chainId", chain_id.as_u64());
    }
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::BuilderRest,
      None,
      HttpMethod::Post,
      utf8_from_string(query.finish("/v1/subgraph/gn")),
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
