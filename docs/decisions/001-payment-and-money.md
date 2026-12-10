# Payment adapters and amount representation

**Status:** Accepted for the design.

Use local mock checkout for deterministic practice, and the Khipu v3 DemoBank adapter to verify actual provider integration when credentials and HTTPS are available. Both share the backend's order model. The mock has its own customer-facing completion route.

Store CLP as integer pesos. Use checked integer arithmetic for unit-price multiplication and totals. Parse exact provider amounts at the boundary using an exact decimal representation, such as `rust_decimal`. This keeps the amount comparison exact across JSON and PostgreSQL and rejects fractional pesos during confirmation.
