# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Changed

- **Breaking (`ostiumcurl`):** `SyncHttpClient::execute`, `SyncHttpClient::execute_with_codec`, `AsyncHttpClient::execute`, and `AsyncHttpClient::execute_with_codec` now return `Result<http::Response<Op::Response>, HttpClientError<T::Error>>` (call `.into_body()` for the decoded value), preserving HTTP status, version, and response headers on success.
- **Breaking (`ostiumcurl`):** `HttpClientError::Decode` now wraps `FailedResponse<DecodeError>` instead of bare `DecodeError`, preserving the full raw HTTP response (status, headers including `Retry-After` and `x-request-id`, and raw body bytes) on decode failures; bare `DecodeError` no longer converts directly into `HttpClientError`. Re-export `FailedResponse` from `ostiumcurl` and `ostiumcurl::http`.

### Added

- Initialize the three-crate `ostiumcurl` workspace (`ostiumcurl-types`, `ostiumcurl-proto`, `ostiumcurl`) and CI workflows.
- Implement Layer 0 `ostiumcurl-types` (`no_std` with independent `alloc` and `std` feature tiers, `serde` and `strict-serde` codecs, native `packvec` `ThinVec<T>` and `Utf8Bytes`, lossless `Decimal`, precision-scaled Solidity types `Uint256`/`Price18`/`UsdcAmount6`/`Leverage2`/`Bps4`, EVM hex primitives, closed and open enums including `AssetGroup` and `CancelReason`, Builder REST/subgraph/legacy models, WebSocket `/v1/prices/stream` frames with out-of-order key buffering, and Arbitrum contract ABI parameter structs).
- Implement Layer 1A `ostiumcurl-proto` on `tidecurl-utils` (`no_std` core + independent `alloc`/`std` tiers, `#![forbid(unsafe_code)]`) providing Arbitrum One/Sepolia endpoint validation with write host-pinning, per-bucket rate-limit accounting, zero-crypto EIP-712 signing seams (`OstiumDelegation`, ERC-2612 `Permit`, `OpenIntent`, `CloseIntent`, `RemoveCollateralIntent`), transport-blind Builder REST, Subgraph, and Legacy Metadata `HttpOperation`s, and the `/v1/prices/stream` `WsPriceSession` + `PriceCache` state machine with dynamic-subscribe first-tick sequence seeding and gap recovery.
- Implement Layer 2 HTTP and WebSocket clients in `ostiumcurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`):
  - `ostiumcurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, and `HttpClientError<E>` with host-pinned write validation, `Content-Type` propagation, and `x-request-id` correlation on structured API errors.
  - `ostiumcurl::ws`: `SyncWsClient<T>`, `AsyncWsClient<T>`, `TungsteniteWsClient`, `TokioTungsteniteWsClient`, `WsClientOptions`, and `WsClientError<E>` driving `WsPriceSession` + `PriceCache` over `/v1/prices/stream` with `?pairs=` filtering, dynamic subscribe/unsubscribe, automatic RFC 6455 Ping/Pong replies, and monotonic heartbeat timers.
