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
