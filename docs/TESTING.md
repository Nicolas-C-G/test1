# Testing strategy

| Coverage | Required checks |
|---|---|
| FR-001, FR-002 | Browser catalog and cart behavior, server rejection of invalid lines, authoritative totals, and persistence. Verify a CLP 5,000 cart is allowed and an over-limit cart is blocked with a clear message. Direct API calls above the cap create no order or provider request in either mode |
| FR-003, FR-007 | Browser approval and cancellation, repeated completion, pending and unknown status display, and restart persistence |
| FR-004 | Fixture asserts v3 headers, request fields, bank selection, allowed checkout redirect, provider identifiers, timeout handling, and duplicate attempt behavior |
| FR-005 | Signed raw-body fixtures, bad signatures, modified bodies, wrong payment/order IDs, amount or currency mismatch, unconfirmed provider status, duplicate and concurrent events, and navigation-only return |
| FR-006 | Simulated success with and without DemoBank, rejected key, transport failure, and proof that the probe sends no writes |
| NFR-001 | Integer overflow, total cap boundaries (CLP 5,000 and CLP 5,001), exact provider parsing, range errors, and fractional comparison regressions |
| NFR-002 | Structured fields in representative startup, provider and checkout events. Captured logs exclude credentials and payer data |
| NFR-003, NFR-004 | Clean quickstart, app-role database connection, case mapping, restart/uninstall, and source comment review |

Run `cargo build --locked`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` once code exists. During implementation, document exact commands to launch the integration database and run the browser suite. Use synthetic data and a disposable PostgreSQL database separate from app data. Support deterministic provider fixtures so automated tests never depend on Khipu credentials.

For local smoke testing, start from a clean checkout using the README. Verify readiness and the app connection, add a product, complete mock approval, then complete a separate canceled order. Restart and verify preserved order state. Check that an invalid startup setting produces a useful credential-free diagnostic. Run the default uninstall twice and reinstall using the retained database volume.

For external verification, run the credential probe, complete a DemoBank transfer via hosted checkout, and record evidence that a valid HTTPS webhook drove the order to paid. Record Compose and DemoBank results separately if either environment is unavailable.

## Reproduce the local suites

Run the four Cargo checks above. Then use a fresh, disposable Compose project and database for the network and persistence tests. Use a unique project name for each run so the database starts empty.

```sh
test_project="taller-test-$(date +%s)"
POSTGRES_PORT=15432 docker compose -p "$test_project" up -d --wait db
POSTGRES_PORT=15432 docker compose -p "$test_project" exec -T db createdb -U circuito circuito_test
TEST_DATABASE_URL=postgres://circuito:circuito_local@127.0.0.1:15432/circuito_test \
  cargo test --locked -- --ignored
POSTGRES_PORT=15432 docker compose -p "$test_project" down -v
```

The `-v` applies to the disposable test project. The suite uses loopback HTTP Khipu fixtures. It checks accepted credentials, unavailable DemoBank, rejected credentials, transport failure, provider request shape, exact money, raw-body signatures, correlation, navigation, duplicate processing, timeout and structured log redaction.

With the mock quickstart running, install Playwright in an isolated environment and run Chromium.

```sh
python3 -m venv /tmp/taller-browser
/tmp/taller-browser/bin/pip install playwright==1.61.0
/tmp/taller-browser/bin/python -m playwright install chromium
SMOKE_RECEIPTS=/tmp/taller-receipts.txt /tmp/taller-browser/bin/python tests/browser_smoke.py
```

Stop the application, run `docker compose down` twice, verify the named volume remains with `docker volume ls`, and follow the README reinstall commands. Recheck both receipts using:

```sh
SMOKE_RECHECK=1 SMOKE_RECEIPTS=/tmp/taller-receipts.txt \
  /tmp/taller-browser/bin/python tests/browser_smoke.py
```

| Requirement | Evidence |
|---|---|
| FR-001–FR-003 | Chromium smoke and `checkout_and_webhook` server cart and terminal transition assertions |
| FR-004 | `checkout_and_webhook` request fixture, concurrent replay, and timeout |
| FR-005 | `exact_money_raw_signature_and_host_allowlist` and concurrent, mismatched, pending, and failed verification cases in `checkout_and_webhook` |
| FR-006 | `probe_is_read_only` fixture records only banks requests |
| FR-007 | Chromium receipts and restart check, and pending/unconfirmed/paid API results in `checkout_and_webhook` |
| NFR-001 | `checked_integer_boundaries` and `exact_money_raw_signature_and_host_allowlist` |
| NFR-002 | `checkout_and_webhook` captures logs and checks fields and redaction. Startup logs are checked during the quickstart |
| NFR-003–NFR-004 | Quickstart evidence in [plans](PLANS.md), Cargo checks, and review of money, retry, signature, and transition comments |
