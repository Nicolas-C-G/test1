# Agent instructions

Taller Circuito is a Spanish-language guest checkout demo. The approved stack is Rust/Axum, PostgreSQL in Docker Compose, and plain HTML, CSS, and JavaScript on Ubuntu.

## Workflow

1. Read [requirements](docs/REQUIREMENTS.md), [plans](docs/PLANS.md), and the relevant feature specifications before editing.
2. Implement the milestones in order. Update the specs when implementation details change and explain any effect on an acceptance criterion. Raise a scope change before implementing it.
3. Test every feature against its acceptance criteria. Record actual commands and results, including blockers. Keep the documentation consistent with verified behavior.
4. Add concise comments at non-obvious logic, including exact money conversion, payment state transitions, retry handling, and raw-body signature verification. Explain the assumptions the code relies on.
5. Obtain separate user approval before committing, pushing, or deploying.

## Engineering rules

- Calculate CLP totals on the server with checked integer arithmetic and enforce the inclusive CLP 5,000 cap before creating an order or contacting a payment provider. Parse provider decimal amounts exactly and never round fractional pesos into a match.
- Keep provider calls and secrets on the server. Preserve the signing bytes and use constant-time signature comparison.
- Persist the guest order and guard paid transitions against duplicates and concurrency.
- Log structured events and safe diagnostic context. Exclude credentials, signing material, raw payment payloads, and payer data.

## Commands and definition of done

Run `cargo build --locked`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` after the crate and lockfile exist. Provide exact commands for the isolated PostgreSQL integration suite and local browser smoke test. Verify the README quickstart and default uninstall. Mark the live DemoBank milestone pending until the developer credentials and HTTPS callback are available and the test passes. Use the [documentation index](docs/README.md) to find security and testing requirements.
