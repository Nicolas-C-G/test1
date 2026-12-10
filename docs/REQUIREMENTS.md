# Requirements

## Objective and users

A guest shopper can buy sample electronics through a simulated or DemoBank checkout. An operator can run the shop locally, determine whether an API key can access DemoBank, and use logs to diagnose payment attempts. The software is an interview rehearsal.

The release covers one-time checkout. Customer accounts, inventory, shipping, refunds, recurring payments, split payments, production merchant onboarding, and the payment support assistant are outside this release.

## Functional requirements

| ID | Requirement | Acceptance criteria |
|---|---|---|
| FR-001 | Display a Spanish storefront with three electronics products in CLP. | ESP32 board ($3.500), 28BYJ-48 motor with driver ($2.500), and Dupont wire set ($1.500) appear with names and prices. |
| FR-002 | Manage a guest cart and create a priced order. | Add, change, and remove quantities. Reject empty, unknown, repeated, or invalid lines server-side. Calculate and persist totals from catalog prices even when the browser supplies a different price. A total of CLP 5,000 can proceed. A total above CLP 5,000 is rejected before order creation or provider contact in either mode. |
| FR-003 | Complete a local mock checkout. | Approval produces paid and cancellation produces canceled. Repeated completion leaves the first terminal result intact. The mock works without API credentials. |
| FR-004 | Create a Khipu v3 test checkout. | The backend sends the CLP total and order reference, selects the DemoBank ID supplied by Khipu, stores the payment ID, and redirects to the provider's hosted checkout URL. An ambiguous creation result stays visible and a retry of the same attempt creates no duplicate. |
| FR-005 | Confirm and reconcile a Khipu order. | A valid notification plus matching provider-confirmed state, payment ID, order reference, exact amount and currency produces paid. Invalid or mismatched events and browser redirects cannot mark an order paid. Duplicates and concurrent handling produce one transition. |
| FR-006 | Check developer credential access. | A standalone read-only probe distinguishes rejected credentials, accepted credentials without DemoBank, and DemoBank availability. It creates no order or payment. |
| FR-007 | Show order status to the guest. | The return screen distinguishes pending verification, paid, canceled mock checkout, and unconfirmed creation. A Khipu cancel return can show browser abandonment while preserving the known provider state. Persisted status survives an app restart. |

## Non-functional requirements

| ID | Requirement | Acceptance criteria |
|---|---|---|
| NFR-001 | Exact money | Use integer pesos with checked operations. Provider values such as `8990.0000` match 8990 CLP, while `8990.0001` and mismatched currencies fail. No monetary logic uses binary floating point. |
| NFR-002 | Structured logs | Emit categorical startup, checkout, provider, and transition results with safe order/payment references when available. Tests confirm that secrets, raw webhooks, and payer data are absent. |
| NFR-003 | Reproducible checks | Every functional and non-functional requirement has acceptance coverage. Automated checks use local fixtures and an isolated database. A verified clean Ubuntu mock quickstart gates local completion. |
| NFR-004 | Maintainable source | Comments explain exact money conversion, the payment state rules, trust boundaries and retry decisions. Code review verifies that comments reflect current behavior. |

## Local acceptance and external verification

Local completion requires verified mock approval and cancellation, the tests in [Testing](TESTING.md), and operational documentation. Live DemoBank acceptance additionally requires a developer API key, merchant signing secret, publicly reachable HTTPS callback, and a successful payment observed through the webhook. Record this result separately.
