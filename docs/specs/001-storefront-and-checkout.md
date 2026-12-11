# Storefront and guest checkout

Covers FR-001, FR-002, FR-003, FR-007 and NFR-001.

Show three named products with CLP prices and a cart with quantity and removal controls. Use a quantity range of 1–10 per distinct product for this demo. The backend accepts product IDs, quantities and a stable checkout attempt identifier, validates them, and persists a server-priced order before handing off to a provider. Display the CLP 5,000 maximum in the cart. Disable checkout and show a message when the cart exceeds that total. Independently enforce the inclusive cap on the server using the trusted catalog total. Reject any over-limit attempt before persisting an order or contacting either payment provider. The same attempt can be replayed with the same cart. Reuse with different contents or a different provider mode is a conflict.

Mock mode opens a local checkout screen with approval and cancellation controls. Only a pending mock order can transition to paid or canceled. Preserve completed states under repeat submissions. Show the saved order status on return and allow the guest to revisit it using the opaque order reference. In live mode, a cancel return records no authoritative payment outcome.

The browser stores the cart and checkout attempt in session storage. `POST /api/orders` takes an attempt UUID and lines with product IDs and quantities. The server saves a canonical price snapshot and returns the guest order reference. Guest pages use `/pedido/{id}` and retrieve status from `GET /api/orders/{id}`. Mock controls submit to `POST /api/mock/{id}` where mock mode is enabled.
