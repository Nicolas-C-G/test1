# Local operations, logs and verification

Covers NFR-002 through NFR-004.

Use Docker Compose for PostgreSQL, persist orders across restarts, and document run commands from the repository root on Ubuntu. Keep bind addresses loopback by default. Document how to configure a public HTTPS origin for a development webhook and provide a credential-free environment example.

Emit structured application events to standard output using a Rust logging library such as `tracing`. Include timestamp, level, operation, outcome, and order or provider payment ID where applicable. Log categories for config/database startup failure, provider timeout or rejection, webhook rejection, ignored duplicate, and successful transition. Record no raw credentials or customer records. Document how to view application and dependency logs and reproduce a representative error.

Map every feature to automated tests or explicit manual verification as described in [Testing](../TESTING.md). Leave comments near the payment, retry, security, and money logic so a maintainer can follow the decisions. Verify default shutdown retains the database volume.

The app applies embedded migrations during startup and serves a PostgreSQL readiness check at `/health`. The README documents quickstart and shutdown commands. The testing guide documents the isolated PostgreSQL and Chromium suites. See the implementation plan for observed results.
