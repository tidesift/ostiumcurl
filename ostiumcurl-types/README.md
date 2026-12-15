<div align="center">

<h1>ostiumcurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for Ostium.**

Typed models for Ostium's REST and WebSocket APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`ostiumcurl-types` holds the pure Layer 0 wire data models for Ostium: strongly-typed identifiers, closed and open enumerations, lossless base-10 decimals, Builder REST/WS models (prices, market hours, pairs, dynamic depth/quotes, OHLC, trades, limits, BuilderFee intents), and on-chain parameter models.

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`ostiumcurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fostiumcurl-7C2D12?style=flat-square&logo=github&logoColor=FB923C&labelColor=1B120D
[crates-badge]: https://img.shields.io/crates/v/ostiumcurl-types?style=flat-square&logo=rust&logoColor=FB923C&label=crates.io&labelColor=1B120D&color=EA580C
[docs-badge]: https://img.shields.io/docsrs/ostiumcurl-types?style=flat-square&logo=docsdotrs&logoColor=FB923C&label=docs.rs&labelColor=1B120D&color=C2410C
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/ostiumcurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=FB923C&label=ci&labelColor=1B120D
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/ostiumcurl?style=flat-square&logo=codecov&logoColor=F97316&label=coverage&labelColor=1B120D
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3F271B?style=flat-square&labelColor=1B120D

[github-url]: https://github.com/tidesift/ostiumcurl
[crates-url]: https://crates.io/crates/ostiumcurl-types
[docs-url]: https://docs.rs/ostiumcurl-types
[ci-url]: https://github.com/tidesift/ostiumcurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/ostiumcurl
