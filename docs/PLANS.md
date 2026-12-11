# Implementation plans

| ID | Deliverable | Status | Verification |
|---|---|---|---|
| M-001 | Rust/Axum scaffold, PostgreSQL, catalog, cart, durable order and local mock checkout | Implemented. Mock verified on native PostgreSQL | FR-001–FR-003, FR-007, NFR-001 |
| M-002 | Khipu v3 hosted checkout, signed webhook, exact amount matching and DemoBank probe | Implemented and verified with local fixtures | FR-004–FR-006 and provider fixtures |
| M-003 | Structured logs, feature tests, code comments, quickstart, and restart/uninstall verification | Browser and native restart verified. Compose runtime acceptance pending | NFR-002–NFR-004, automated suite, browser smoke test |
| M-004 | Live DemoBank end-to-end check | Pending developer API key, merchant signing secret, and public HTTPS callback | Bank probe, hosted checkout and verified persisted paid state |

## Local startup evidence

Results from December 10, 2026 on Ubuntu with Rust/Cargo 1.100.1, PostgreSQL 18.7, Docker CLI 29.1.3, Compose 2.40.3, and Playwright 1.61.0.

| Check | Commands and observed result |
|---|---|
| Build and lint | `cargo build --locked`, `cargo fmt --check`, and `cargo clippy --locked --all-targets -- -D warnings` passed. `cargo test --locked` passed 2 tests with 2 network/database tests selected separately. |
| Isolated integration | With native PostgreSQL on port 15432 and a fresh `circuito_test` database, `TEST_DATABASE_URL=postgres://circuito:circuito_local@127.0.0.1:15432/circuito_test cargo test --locked -- --ignored` passed both tests. The final run also passed both against the fresh `circuito_test_final` database using the same command with that database name. The provider fixture served the banks and payments endpoints on loopback. |
| Database readiness | `docker compose config --quiet` passed. `docker compose -p taller-clean-verification up -d --wait db` and two `docker compose -p taller-clean-verification down` attempts all encountered a Docker socket permission error. The error persisted outside the sandbox. |
| PostgreSQL fallback and clean build | Created a fresh source snapshot without Git metadata, build output, or a local environment file. Copied `.env.example` to `.env` and changed the database port to 15432. Initialized PostgreSQL with `initdb`, ran it on loopback with `pg_ctl`, and enabled password authentication. `pg_isready -h 127.0.0.1 -p 15432 -U circuito -d circuito` reported accepting connections. The TCP app-role query returned `circuito\|circuito`. `cargo build --locked` built the snapshot. |
| App startup | `cargo run --locked` applied the embedded migration and served `127.0.0.1:3000`. `curl -fsS http://127.0.0.1:3000/health` returned `{"status":"ok"}`. Invalid `PAYMENT_MODE`, a wrong PostgreSQL password, and a second app instance on the same port emitted `invalid_payment_mode`, `database_connection_failed`, and `bind_failed`, respectively. The wrong password was absent from the captured log. |
| Browser smoke and persistence | `SMOKE_RECEIPTS=/tmp/circuito-clean.F9nSma/receipts.txt /tmp/circuito-browser/bin/python tests/browser_smoke.py` passed catalog, quantity, removal, cap, approval, cancellation, and unknown-order assertions. The receipts showed **Pedido pagado** (`62a8f7b5-f604-4734-8852-a7cf37e47fb7`) and **Pago simulado cancelado** (`d8b74990-9f92-4962-8a38-31ec0b43ac4b`). Stopped the app, ran `pg_ctl restart` for the same data directory, restarted the app, and reran the smoke command with `SMOKE_RECHECK=1`. Both receipts retained their state. |
| Default uninstall | Compose shutdown, named-volume retention, and reinstall remain unverified because the Docker daemon is inaccessible. |
| Live DemoBank | Developer key, merchant signing secret, and public HTTPS callback were unavailable. Fixture tests cover the integration locally. |

The [testing guide](TESTING.md) contains the reproducible Compose and browser commands. The native PostgreSQL fallback establishes application and database behavior on this host. Compose quickstart and uninstall acceptance still require Docker daemon access.
