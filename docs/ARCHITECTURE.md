# Architecture

- **Browser** serves the Spanish storefront, maintains the cart and an attempt identifier, and opens local mock or hosted Khipu checkout. It renders order status fetched from the backend.
- **Axum application** owns product prices, checkout orchestration, provider selection, webhook handling, and structured logs.
- **PostgreSQL** stores the order reference, immutable line and price snapshot, total and currency, payment mode, attempt identifier, provider payment ID and current state. Unique attempt and provider identifiers plus conditional writes protect against duplicate processing.
- **Payment adapters** expose mock simulation and the Khipu v3 HTTP integration. Keep provider I/O outside database transactions. Apply bounded request timeouts. A creation timeout can mean Khipu received the request. Record uncertainty and prevent a second provider creation for the same attempt.
- **Credential probe** calls the Khipu banks endpoint independently of checkout and the database.

Use integer CLP prices and quantities, with checked multiplication and addition. Preserve provider strings and JSON numbers as exact decimal text. The parser accepts integer pesos and decimal literals with an all-zero fractional part, then checks the whole part against the signed 32-bit integer range. Enforce the inclusive CLP 5,000 limit on the server after pricing and before saving an order or starting payment. Reject fractions of a peso during matching and report parsing or range failures as verification errors.

See [checkout](specs/001-storefront-and-checkout.md), [Khipu integration](specs/002-khipu-demobank.md), and [operations](specs/003-local-operations.md).
