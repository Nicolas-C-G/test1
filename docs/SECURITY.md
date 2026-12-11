# Security

- Store the test API key and merchant signing secret in the backend environment. Publish example variables without populated credentials. Return safe customer messages for provider failures and keep secrets out of logs.
- Calculate totals using trusted catalog prices. Validate quantities, order references, body sizes, and redirects. Reject totals above CLP 5,000 on the server in both payment modes. Accept hosted redirect URLs only for documented HTTPS Khipu hosts.
- Keep the mock completion routes isolated to mock mode. Require DemoBank to be available on the configured key before creating any Khipu payment. Use test accounts only.
- Verify `x-khipu-signature` using the original request bytes and the merchant secret with HMAC-SHA256. Compare signatures in constant time. Document any freshness policy and its implications for legitimate retries. Use conditional writes to protect the paid transition from replay and concurrent updates.
- Treat customer returns as navigation. Obtain payment state from the verified provider flow and compare provider payment ID, transaction ID, currency, and exact amount before writing paid.
- Use unguessable guest order references and return only status and checkout metadata needed by that guest. Logs exclude raw provider requests, responses and webhook bodies and avoid recording payer identity or bank account data.

Signed notifications have no freshness cutoff so delayed Khipu retries remain eligible. Signature checking authenticates the literal millisecond timestamp, dot, and body. Matching already-paid orders acknowledge duplicate delivery without a lookup. Pending orders still require an authenticated provider lookup and a conditional paid update.
