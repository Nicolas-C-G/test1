# Khipu DemoBank integration

Covers FR-004 through FR-006, the Khipu behavior of FR-007, and NFR-001.

1. The read-only probe calls `GET https://payment-api.khipu.com/v3/banks` with `x-api-key`. Check the available banks for DemoBank and use the returned ID. Print a clear result without printing the key.
2. In Khipu mode, after the server validates the CLP 5,000 checkout cap, create a payment through `POST /v3/payments` with the order total, `CLP`, subject, `transaction_id`, DemoBank `bank_id`, return and cancel URLs, public HTTPS `notify_url`, and `notify_api_version` set to `3.0`. Store `payment_id` and the validated `payment_url` before redirecting.
3. Treat a transport timeout during creation as uncertain and leave the attempt reference available. Retrying the same attempt must not send another create request. Document how to investigate an uncertain attempt with its order reference before attempting a new payment.
4. Verify webhook signatures over the original body with the merchant secret. Use a signed event to trigger `GET /v3/payments/{id}` and compare the provider state and order attributes. Transition to paid only for a confirmed standard payment with a matching order, amount, and currency. Use a conditional database update for duplicate/concurrent delivery. A verification service failure leaves the order unchanged and returns a retriable response.
5. The return page reads the order state. It can show the payment as pending while Khipu verifies it.

[Khipu v3 reference](https://docs.khipu.com/es/apis/v3/instant-payments/openapi) · [Webhook signature and payload](https://docs.khipu.com/es/payment-solutions/instant-payments/payment-webhook) · [DemoBank test cases](https://docs.khipu.com/es/payment-solutions/instant-payments/khipu-client-test-cases)

The unique checkout attempt reserves the order before provider I/O. The same attempt can retrieve its saved result even when creation is unconfirmed. An early webhook for an unconfirmed order receives a retriable response. A locally stored provider payment ID is required for confirmation. The webhook verifies the literal `timestamp.raw-body` sequence with a Base64 HMAC signature. Delayed signed deliveries are accepted so Khipu can retry. Provider confirmation and the conditional update protect the payment state. Verified standard payments use Khipu's `done` and `normal` fields.
