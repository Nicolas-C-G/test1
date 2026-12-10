# Taller Circuito

Taller Circuito is a specification for a Spanish-language electronics demo shop with a guest cart, CLP prices, and a one-time payment flow capped at CLP 5,000 per checkout. The shop will support both a local simulation and Khipu Instant Payments v3 with DemoBank. This branch contains the specification and starter template. The implementation milestones are pending.

## Technology and prerequisites

Build on Ubuntu with stable Rust, Axum, PostgreSQL in Docker Compose, and plain HTML, CSS, and JavaScript. Use a current Chromium-compatible browser for the checkout smoke test.

Mock mode requires no payment credentials. For DemoBank payment testing, obtain a developer collection account API key, the merchant webhook signing secret, and a public HTTPS callback URL. Use test credentials throughout this project.

## Local quickstart and operations

The implementation must complete this section with commands verified from a clean checkout: check tool versions, configure the app from an ignored local environment file, start PostgreSQL, verify readiness and app-role authentication, run migrations, start the app, and exercise a successful mock checkout. Document the URL, health response, expected smoke-test result, and the credential probe command.

Document how to follow application and Compose logs. Cover missing settings, a busy port, and a ready database that rejects the application role. Provide exact stop and uninstall commands that preserve the database volume by default, and verify restart with retained data. See [testing](docs/TESTING.md) for the acceptance gates.

## Project references

- [Agent instructions](AGENTS.md)
- [Documentation index](docs/README.md)
- [Khipu Instant Payments v3](https://docs.khipu.com/es/apis/v3/instant-payments/openapi)

The repository uses the license in [LICENSE](LICENSE).
