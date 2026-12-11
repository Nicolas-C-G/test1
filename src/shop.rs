use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::khipu;

const MAX_TOTAL: i32 = 5000;

#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    pub provider: Option<khipu::Config>,
}

#[derive(Serialize)]
struct Product {
    id: &'static str,
    name: &'static str,
    price: i32,
}

const CATALOG: [Product; 3] = [
    Product {
        id: "esp32",
        name: "Placa ESP32",
        price: 3500,
    },
    Product {
        id: "motor",
        name: "Motor 28BYJ-48 con controlador",
        price: 2500,
    },
    Product {
        id: "dupont",
        name: "Juego de cables Dupont",
        price: 1500,
    },
];

#[derive(Deserialize)]
struct Checkout {
    attempt: String,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    quantity: i32,
}

#[derive(sqlx::FromRow)]
pub struct Order {
    pub id: String,
    lines: Value,
    pub total: i32,
    mode: String,
    pub status: String,
    pub payment_id: Option<String>,
    payment_url: Option<String>,
}

const ORDER_FIELDS: &str = "id::text AS id, lines, total, mode, status, payment_id, payment_url";

impl Order {
    fn guest(&self) -> Value {
        json!({
            "id": self.id, "total": self.total, "mode": self.mode, "status": self.status,
            "payment_url": if self.status == "pending" { self.payment_url.as_deref() } else { None }
        })
    }
}

pub fn router(app: App) -> Router {
    let router = Router::new()
        .route("/", get(page))
        .route("/pedido/{id}", get(page))
        .route("/mock/{id}", get(page))
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../static/app.js"),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../static/style.css"),
                )
            }),
        )
        .route("/health", get(health))
        .route("/api/catalog", get(|| async { Json(CATALOG) }))
        .route("/api/orders", post(checkout))
        .route("/api/orders/{id}", get(status));
    let router = if app.provider.is_some() {
        router.route("/webhooks/khipu", post(khipu::webhook))
    } else {
        router.route("/api/mock/{id}", post(complete_mock))
    };
    router
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                let headers = response.headers_mut();
                headers.insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("no-store"),
                );
                headers.insert(
                    header::REFERRER_POLICY,
                    header::HeaderValue::from_static("no-referrer"),
                );
                response
            },
        ))
        .with_state(app)
}

async fn page() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn health(State(app): State<App>) -> Result<Json<Value>, Error> {
    sqlx::query("SELECT 1").execute(&app.db).await?;
    Ok(Json(json!({"status": "ok"})))
}

pub struct Error(pub StatusCode, pub &'static str);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

impl From<sqlx::Error> for Error {
    fn from(_: sqlx::Error) -> Self {
        tracing::error!(operation = "database", outcome = "query_failed");
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "Base de datos no disponible.",
        )
    }
}

pub fn reference(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, byte)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

// Accumulate trusted integer pesos and reject a total that cannot be represented.
fn add_line(total: i32, price: i32, quantity: i32) -> Option<i32> {
    total.checked_add(price.checked_mul(quantity)?)
}

fn within_limit(total: i32) -> bool {
    (1..=MAX_TOTAL).contains(&total)
}

fn price(lines: Vec<Line>) -> Result<(Value, i32), Error> {
    let invalid = || Error(StatusCode::BAD_REQUEST, "Carrito inválido.");
    if lines.is_empty() || lines.len() > CATALOG.len() {
        return Err(invalid());
    }
    let mut snapshot = Vec::new();
    let mut lines = lines;
    lines.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    if lines.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(invalid());
    }
    let mut total = 0;
    for line in lines {
        let item = CATALOG
            .iter()
            .find(|item| item.id == line.id)
            .ok_or_else(invalid)?;
        if !(1..=10).contains(&line.quantity) {
            return Err(invalid());
        }
        total = add_line(total, item.price, line.quantity).ok_or_else(invalid)?;
        snapshot.push(json!({"id": item.id, "quantity": line.quantity, "price": item.price}));
    }
    if !within_limit(total) {
        return Err(Error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "El máximo por pedido es $5.000.",
        ));
    }
    Ok((json!(snapshot), total))
}

async fn checkout(
    State(app): State<App>,
    input: Result<Json<Checkout>, JsonRejection>,
) -> Result<Json<Value>, Error> {
    let result = checkout_order(&app, input).await;
    if let Err(error) = &result {
        tracing::info!(
            operation = "checkout",
            outcome = "rejected",
            status = error.0.as_u16()
        );
    }
    result
}

async fn checkout_order(
    app: &App,
    input: Result<Json<Checkout>, JsonRejection>,
) -> Result<Json<Value>, Error> {
    let Json(input) = input.map_err(|_| Error(StatusCode::BAD_REQUEST, "Solicitud inválida."))?;
    if !reference(&input.attempt) {
        return Err(Error(StatusCode::BAD_REQUEST, "Identificador inválido."));
    }
    let (lines, total) = price(input.lines)?;
    let (mode, initial) = if app.provider.is_some() {
        ("khipu", "unconfirmed")
    } else {
        ("mock", "pending")
    };

    // Only the insertion winner may create a provider payment. Committing first
    // preserves that reservation even if the process stops during the request.
    let fresh = sqlx::query_as::<_, Order>(&format!(
        "INSERT INTO orders (attempt, lines, total, mode, status)
         VALUES ($1::uuid, $2, $3, $4, $5) ON CONFLICT (attempt) DO NOTHING RETURNING {ORDER_FIELDS}"
    )).bind(&input.attempt).bind(&lines).bind(total).bind(mode).bind(initial)
        .fetch_optional(&app.db).await?;
    let Some(mut order) = fresh else {
        let existing = sqlx::query_as::<_, Order>(&format!(
            "SELECT {ORDER_FIELDS} FROM orders WHERE attempt=$1::uuid"
        ))
        .bind(&input.attempt)
        .fetch_one(&app.db)
        .await?;
        if existing.lines != lines || existing.mode != mode {
            return Err(Error(
                StatusCode::CONFLICT,
                "Este intento corresponde a otro carrito o modo de pago.",
            ));
        }
        tracing::info!(operation = "checkout", outcome = "replayed", order_id = %existing.id);
        return Ok(Json(existing.guest()));
    };
    if let Some(provider) = &app.provider {
        match provider.create(&order).await {
            Ok(payment) => {
                order = sqlx::query_as::<_, Order>(&format!(
                    "UPDATE orders SET status='pending', payment_id=$2, payment_url=$3
                     WHERE id=$1::uuid AND status='unconfirmed' RETURNING {ORDER_FIELDS}"
                ))
                .bind(&order.id)
                .bind(&payment.payment_id)
                .bind(&payment.payment_url)
                .fetch_one(&app.db)
                .await?;
                tracing::info!(operation = "provider_create", outcome = "accepted", order_id = %order.id, payment_id = ?order.payment_id);
            }
            Err(outcome) => {
                tracing::warn!(operation = "provider_create", outcome, order_id = %order.id)
            }
        }
    }
    tracing::info!(operation = "checkout", outcome = %order.status, order_id = %order.id, mode);
    Ok(Json(order.guest()))
}

pub async fn find(db: &PgPool, id: &str) -> Result<Option<Order>, Error> {
    if !reference(id) {
        return Ok(None);
    }
    Ok(sqlx::query_as::<_, Order>(&format!(
        "SELECT {ORDER_FIELDS} FROM orders WHERE id=$1::uuid"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?)
}

async fn status(State(app): State<App>, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    Ok(Json(
        find(&app.db, &id)
            .await?
            .ok_or(Error(StatusCode::NOT_FOUND, "Pedido no encontrado."))?
            .guest(),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Approve,
    Cancel,
}

async fn complete_mock(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(decision): Json<Decision>,
) -> Result<Json<Value>, Error> {
    let order = find(&app.db, &id)
        .await?
        .filter(|order| order.mode == "mock")
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Pedido simulado no encontrado.",
        ))?;
    let next = match decision {
        Decision::Approve => "paid",
        Decision::Cancel => "canceled",
    };
    // The first terminal decision wins, including across concurrent submissions.
    let updated = sqlx::query_as::<_, Order>(&format!(
        "UPDATE orders SET status=$2 WHERE id=$1::uuid AND mode='mock' AND status='pending' RETURNING {ORDER_FIELDS}"
    )).bind(&order.id).bind(next).fetch_optional(&app.db).await?;
    if let Some(updated) = updated {
        tracing::info!(operation = "mock_completion", outcome = next, order_id = %order.id);
        return Ok(Json(updated.guest()));
    }
    tracing::info!(operation = "mock_completion", outcome = "duplicate", order_id = %order.id);
    status(State(app), Path(id)).await
}

pub fn signature_header(headers: &HeaderMap) -> Option<&str> {
    headers.get("x-khipu-signature")?.to_str().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_integer_boundaries() {
        assert_eq!(add_line(0, i32::MAX, 2), None);
        assert_eq!(add_line(i32::MAX, 1, 1), None);
        assert_eq!(add_line(3500, 1500, 1), Some(5000));
        assert!(within_limit(5000));
        assert!(!within_limit(5001));
    }
}
