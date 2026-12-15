//! Ostium Builder REST API (`/v1/*`) and legacy metadata wire models.

/// Dynamic price-impact quotes and cumulative liquidity ladders (`/v1/depth/*`).
pub mod depth;

/// Trading session calendars and day-trading windows (`/v1/market-hours`).
pub mod market_hours;

/// Historical candlestick requests and responses (`POST /v1/ohlc`).
pub mod ohlc;

/// Gasless EIP-712 onboarding (`POST /v1/onboard`) and order intents (`POST /v1/orders`).
pub mod orders;

/// Listed perpetual pair specifications and live open-interest state (`GET /v1/pairs`).
pub mod pairs;

/// Subgraph-backed open positions, resting limit/stop orders, and fills (`/v1/trades`,
/// `/v1/limits`, `/v1/orders`).
pub mod portfolio;

/// Live price ticks, scheduled REST snapshots, and legacy metadata ticks (`/v1/prices`).
pub mod prices;

/// Builder API health and price-feed status (`GET /v1/status`).
pub mod status;

/// Direct GraphQL subgraph fallback request and response models (`POST /v1/subgraph/gn`).
pub mod subgraph;
