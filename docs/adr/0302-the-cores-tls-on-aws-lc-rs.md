# ADR-0302: The core's TLS on aws-lc-rs

- **Status:** **Decided** 2026-12-13 by the author ("switch to aws-lc, finish and verify all updates before pushing"), the course `TODO.md` recommended the same day.
- **Date:** 2026-12-13
- **Supersedes in part:** ADR-0213, the TLS provider its note of 2026-10-17 names (rustls's *ring*, as the evaluator client had it); ADR-0175 decision 1, *ring* among the crates the evaluator client brings
- **Relates to:** Dependabot's #132 (ureq 3.6.0) and #135 (rustls 0.23.49); ADR-0215 (the PostgreSQL client); `operate.md`, A store on PostgreSQL

## Context

The core is a TLS client twice, and a TLS server nowhere: the store reaches PostgreSQL through `tokio-postgres-rustls` (`db.rs`, `tls()`), and the service asks an evaluator's `https://` endpoint through ureq (ADR-0175 decision 1). Both go through rustls with the platform's trust store. ADR-0213's build put the PostgreSQL client on rustls's *ring* provider "as the evaluator client has it", since ureq's `rustls` feature then brought *ring*.

rustls 0.23.48 deprecated `rustls::crypto::ring::default_provider()`, "no support for post-quantum algorithms" (its release notes). The core builds with every warning an error, so `tls()` no longer compiled, and #135 failed `check-all` on CI. ureq 3.6.0 moved its `rustls` feature to aws-lc-rs "for hybrid post-quantum (PQC) key exchange" (its changelog), and #132 failed the same way, rustls having moved with it.

## Decision

1. **Both TLS clients use rustls's aws-lc-rs provider.** `tls()` builds its configuration on `rustls::crypto::aws_lc_rs::default_provider()`. The workspace's rustls takes the `aws_lc_rs` feature in place of `ring`, and ureq is required at 3.6.0 or later, whose `rustls` feature brings aws-lc-rs. *ring* leaves the build.
2. **Nothing else about either connection changes.** Both verify the server's certificate and host against the platform's trust store, and take TLS 1.2 and 1.3. The store takes `sslmode` `disable`, `prefer` and `require` as before.

## Alternatives rejected

- **Keep *ring*,** its deprecation allowed at the one call and ureq on `rustls-no-provider` given *ring*. The build stays as it was, on a provider its maintainers deprecated, with no post-quantum key exchange; the allowance would also hide any later deprecation at that call.
- **Hold rustls 0.23.46 and ureq 3.5.2.** No known fix to a client is missed today: 0.23.47's security fix is to a TLS 1.3 server's early data. But every later rustls release meets the same deprecation, and ureq 3.6.0's deadline during CONNECT and TCP fallback is skipped.
- **Each client on its own provider,** the store on *ring* and the evaluator client on aws-lc-rs, which #132 alone would give. The binary carries two cryptographic libraries, and the store's call is still deprecated.

## Consequences

- **What the build costs,** measured 2026-12-13 on this repository's gate machine, one clean `cargo build --release -p objectflow-service` each, with another program using about 1.6 of its 14 cores throughout:

  | | *ring* | aws-lc-rs |
  |---|---|---|
  | Wall time | 56.8 s | 59.3 s |
  | CPU time (user) | 253 s | 279 s |
  | The provider's build script | 4.4 s | 12.5 s |
  | The service's binary | 23,609,880 bytes | 25,839,720 bytes |

  An incremental build compiles the C library only once, as it did *ring*.
- **The crates.** The service's build adds `aws-lc-rs`, `aws-lc-sys`, `cmake`, `dunce` and `jobserver`, and drops `ring` and the `getrandom` 0.2 it brought: 140 packages where it had 137, by `cargo tree` for x86_64 Linux. `aws-lc-sys` builds AWS-LC's C and assembly from source with the C compiler alone on x86_64 Linux, so the `cmake` program is not run. `ring` stays in `Cargo.lock`, named by `rustls-webpki`'s weak feature `ring?/alloc`, and is not built.
- **What a connection offers.** Both clients offer X25519MLKEM768, a hybrid post-quantum key exchange, before X25519 and the NIST curves, rustls's default order. A server without it negotiates a classical group, as before.
- **How it was verified.** The service built from this change was run against PostgreSQL 16.8 with `ssl=on` and an evaluator served over HTTPS, both with a certificate from a throwaway authority given by `SSL_CERT_FILE`. The store connected over TLS 1.3 (`pg_stat_ssl`), and the evaluator's call was answered over TLS 1.3. With the authority not trusted, the store refused to start ("error performing TLS handshake"), and the evaluator's call was unknown ("invalid peer certificate: UnknownIssuer"). The *ring* build gave the same results. Both servers ran OpenSSL 3.0, which has no ML-KEM, so the post-quantum exchange itself was not exercised.
- **The docs.** The workspace manifest's comments and `tls()`'s comment name aws-lc-rs; `CHANGELOG.md` says it for the next release. `operate.md` names no provider and is unchanged.
