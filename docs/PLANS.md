# Implementation plans

| ID | Deliverable | Status | Verification |
|---|---|---|---|
| M-001 | Rust/Axum scaffold, PostgreSQL, catalog, cart, durable order and local mock checkout | Planned | FR-001–FR-003, FR-007, NFR-001 |
| M-002 | Khipu v3 hosted checkout, signed webhook, exact amount matching and DemoBank probe | Planned | FR-004–FR-006 and provider fixtures |
| M-003 | Structured logs, feature tests, code comments, quickstart, and restart/uninstall verification | Planned | NFR-002–NFR-004, automated suite, browser smoke test |
| M-004 | Live DemoBank end-to-end check | Awaiting credentials and public HTTPS | Bank probe, hosted checkout and verified persisted paid state |

## Local startup evidence

| Check | Expected evidence | Result |
|---|---|---|
| Build and lint | Cargo command outputs | Pending implementation |
| Database readiness | Compose health and connection as configured app role | Pending implementation |
| App startup | Commands, observed URL and health result | Pending implementation |
| Smoke and uninstall | Browser receipts, status after restart, default volume retention | Pending implementation |

Implement milestones in order and record dates, commands, observed results and unresolved issues after each. Prior exploratory code is outside this branch and supplies no acceptance evidence for this implementation.
