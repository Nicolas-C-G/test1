# Taller Circuito

Taller Circuito is a Spanish-language electronics shop demo with a guest cart and a CLP 5,000 checkout limit. It supports local simulated payments and Khipu Instant Payments v3 with DemoBank.

## Ubuntu quickstart

Use stable Rust, a C compiler, CMake, Docker with the Compose plugin, and curl. Check the tools and run these commands from the repository root.

```sh
rustc --version
cargo --version
cmake --version
docker --version
docker compose version
cp -n .env.example .env
docker compose up -d --wait db
docker compose ps
docker compose exec -T db sh -c 'PGPASSWORD="$POSTGRES_PASSWORD" psql -h 127.0.0.1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atc "SELECT current_user, current_database()"'
cargo build --locked
cargo run --locked
```

The database check returns `circuito|circuito`. The application runs migrations during startup. From a second terminal, run `curl -fsS http://127.0.0.1:3000/health` and expect `{"status":"ok"}`. Open [the storefront](http://127.0.0.1:3000/), add a component, choose **Ir a pagar**, and approve the simulated payment. The receipt should show **Pedido pagado**. Change the cart or open a new private window for a separate attempt, then cancel and check for **Pago simulado cancelado**. Save both receipt URLs to check them after restarting.

## DemoBank

Use a developer collection account and test credentials. Set `KHIPU_API_KEY` in the ignored `.env` and run `cargo run --locked -- probe`. The JSON outcome is `demobank_available`, `demobank_unavailable`, `credentials_rejected`, or a configuration or service error. The probe only reads the banks endpoint and starts independently of PostgreSQL.

To enable checkout, set `PAYMENT_MODE=khipu`, `KHIPU_WEBHOOK_SECRET` to the merchant signing secret, and `PUBLIC_ORIGIN` to your public HTTPS origin, for example `https://shop.example.test`. Point an HTTPS development reverse proxy or tunnel at `127.0.0.1:3000`. Preserve the webhook header and request body and forward `POST /webhooks/khipu` as well as the storefront and receipt routes. Use the public storefront for a DemoBank payment and verify a webhook-driven paid receipt.

For an unconfirmed creation, capture the order reference from the receipt and look for that transaction reference in the developer account or with Khipu support before opening a new attempt. Reopening the same attempt is safe and preserves its reference. A timeout or interrupted database update can leave a provider payment without a locally stored ID, so investigate the provider record before replacing the attempt.

## Logs and shutdown

Application events are JSON on stdout. Run `cargo run --locked | tee taller-circuito.log` to save them. Run `docker compose logs -f db` for database logs.

- Run `PAYMENT_MODE=invalid cargo run --locked` to reproduce `invalid_payment_mode`.
- A busy port emits `bind_failed`. Stop the conflicting process or set `BIND_ADDR=127.0.0.1:3001`.
- A healthy database with incorrect application credentials emits `database_connection_failed`. Check `DATABASE_URL` in `.env` and rerun the TCP role check. If using a retained volume, use the credentials that initialized it.
- A PostgreSQL port conflict can be resolved by setting `POSTGRES_PORT` in `.env` and updating the matching port in `DATABASE_URL`.

Stop the app with Ctrl+C. Run `docker compose stop db` to pause the database, or `docker compose down` for the default uninstall, which retains the named data volume and works on repeated runs. To reinstall, rerun `docker compose up -d --wait db` and `cargo run --locked` and revisit saved receipts.

See [testing](docs/TESTING.md) for the isolated suite and Chromium commands, and [plans](docs/PLANS.md) for observed results.

## Project references

- [Agent instructions](AGENTS.md)
- [Documentation index](docs/README.md)
- [Khipu Instant Payments v3](https://docs.khipu.com/es/apis/v3/instant-payments/openapi)

The repository uses the license in [LICENSE](LICENSE).
