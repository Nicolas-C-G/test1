use std::{env, time::Duration};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use reqwest::{Method, Url};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::shop::{self, App, Error, Order};

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: String,
    key: String,
}

#[derive(Clone)]
pub struct Config {
    client: Client,
    origin: String,
    secret: String,
}

#[derive(Deserialize)]
struct Banks {
    banks: Vec<Bank>,
}

#[derive(Deserialize)]
struct Bank {
    name: String,
    bank_id: String,
}

#[derive(Deserialize)]
pub struct Payment {
    pub payment_id: String,
    pub payment_url: String,
}

#[derive(Deserialize)]
struct Attributes {
    payment_id: String,
    transaction_id: String,
    amount: Value,
    currency: String,
}

#[derive(Deserialize)]
struct Verification {
    #[serde(flatten)]
    attributes: Attributes,
    status: String,
    status_detail: String,
}

impl Client {
    pub fn production(key: String) -> Option<Self> {
        Self::new(key, "https://payment-api.khipu.com".into())
    }

    fn new(key: String, base: String) -> Option<Self> {
        if key.trim().is_empty() {
            return None;
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .ok()?;
        Some(Self { http, key, base })
    }

    async fn request<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, &'static str> {
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base))
            .header("x-api-key", &self.key);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(transport_error)?;
        match response.status() {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err("credentials_rejected"),
            status if status.is_success() => response.json().await.map_err(transport_error),
            _ => Err("provider_rejected"),
        }
    }

    pub async fn bank(&self) -> Result<String, &'static str> {
        let response: Banks = self.request(Method::GET, "/v3/banks", None).await?;
        response
            .banks
            .into_iter()
            .find(|bank| {
                bank.name.eq_ignore_ascii_case("DemoBank") && !bank.bank_id.trim().is_empty()
            })
            .map(|bank| bank.bank_id)
            .ok_or("demobank_unavailable")
    }
}

fn transport_error(error: reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "provider_timeout"
    } else if error.is_decode() {
        "invalid_provider_response"
    } else {
        "provider_transport_error"
    }
}

impl Config {
    pub fn from_env() -> Option<Self> {
        let client = Client::production(env::var("KHIPU_API_KEY").ok()?)?;
        let secret = env::var("KHIPU_WEBHOOK_SECRET").ok()?;
        let url = Url::parse(&env::var("PUBLIC_ORIGIN").ok()?).ok()?;
        if secret.trim().is_empty()
            || !https_url(&url)
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        Some(Self {
            client,
            secret,
            origin: url.origin().ascii_serialization(),
        })
    }

    pub async fn create(&self, order: &Order) -> Result<Payment, &'static str> {
        let bank_id = self.client.bank().await?;
        let return_url = format!("{}/pedido/{}", self.origin, order.id);
        let payment: Payment = self.client.request(Method::POST, "/v3/payments", Some(json!({
            "amount": order.total, "currency": "CLP", "subject": "Pedido Taller Circuito",
            "transaction_id": order.id, "bank_id": bank_id,
            "return_url": return_url, "cancel_url": format!("{return_url}?abandono=1"),
            "notify_url": format!("{}/webhooks/khipu", self.origin), "notify_api_version": "3.0"
        }))).await?;
        if !payment_id(&payment.payment_id) || !hosted_url(&payment.payment_url) {
            return Err("invalid_checkout_response");
        }
        Ok(payment)
    }
}

fn https_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn hosted_url(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| {
        https_url(&url)
            && url.port().is_none()
            && matches!(url.host_str(), Some("khipu.com" | "app.khipu.com"))
    })
}

fn payment_id(value: &str) -> bool {
    value.len() == 12 && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn exact_pesos(amount: &Value) -> Option<i32> {
    // arbitrary_precision preserves JSON numbers as decimal text. Accept only
    // nonnegative decimal pesos with a zero fractional part and an i32 whole part.
    let number;
    let text = match amount {
        Value::String(text) => text.as_str(),
        Value::Number(value) => {
            number = value.to_string();
            &number
        }
        _ => return None,
    };
    let whole = match text.split_once('.') {
        Some((whole, fraction))
            if !fraction.is_empty() && fraction.bytes().all(|byte| byte == b'0') =>
        {
            whole
        }
        Some(_) => return None,
        None => text,
    };
    if !whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    whole.parse().ok()
}

fn signed(secret: &str, header: &str, body: &[u8]) -> Option<()> {
    let (timestamp, signature) = header.split_once(',')?;
    let timestamp = timestamp.trim().strip_prefix("t=")?;
    timestamp.parse::<u64>().ok()?;
    if !timestamp.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let signature = STANDARD.decode(signature.trim().strip_prefix("s=")?).ok()?;
    // Khipu signs the original bytes after the literal timestamp and dot.
    // Permit delayed retries; provider lookup and conditional updates guard state.
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    mac.verify_slice(&signature).ok()
}

impl Attributes {
    fn matches(&self, order: &Order) -> bool {
        self.transaction_id == order.id
            && self.currency == "CLP"
            && exact_pesos(&self.amount) == Some(order.total)
            && order.payment_id.as_deref() == Some(self.payment_id.as_str())
    }
}

pub async fn webhook(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, Error> {
    let result = confirm(&app, &headers, &body).await;
    if let Err(error) = &result {
        tracing::warn!(
            operation = "webhook",
            outcome = "rejected",
            status = error.0.as_u16()
        );
    }
    result
}

async fn confirm(app: &App, headers: &HeaderMap, body: &[u8]) -> Result<StatusCode, Error> {
    let invalid = || Error(StatusCode::BAD_REQUEST, "Notificación inválida.");
    let retry = || Error(StatusCode::SERVICE_UNAVAILABLE, "Verificación pendiente.");
    let config = app.provider.as_ref().ok_or_else(invalid)?;
    shop::signature_header(headers)
        .and_then(|header| signed(&config.secret, header, body))
        .ok_or(Error(StatusCode::UNAUTHORIZED, "Firma inválida."))?;
    let event: Attributes = serde_json::from_slice(body).map_err(|_| invalid())?;
    if !payment_id(&event.payment_id) {
        return Err(invalid());
    }
    let order = shop::find(&app.db, &event.transaction_id)
        .await?
        .ok_or_else(invalid)?;
    // A webhook can arrive before the creation response is persisted. Khipu retries
    // the notification, and only a previously stored payment ID can authorize payment.
    if order.status == "unconfirmed" {
        return Err(retry());
    }
    if !event.matches(&order) {
        return Err(invalid());
    }
    if order.status == "paid" {
        tracing::info!(operation = "webhook", outcome = "duplicate", order_id = %order.id, payment_id = %event.payment_id);
        return Ok(StatusCode::OK);
    }
    let checked: Verification = config.client.request(Method::GET, &format!("/v3/payments/{}", event.payment_id), None)
        .await.map_err(|outcome| {
            tracing::warn!(operation = "provider_verify", outcome, order_id = %order.id, payment_id = %event.payment_id);
            retry()
        })?;
    if !checked.attributes.matches(&order) {
        return Err(invalid());
    }
    if checked.status != "done" {
        return Err(retry());
    }
    if checked.status_detail != "normal" {
        return Err(invalid());
    }
    // Browser navigation has no write path. This conditional write is the only
    // Khipu paid transition and concurrent confirmations can only win once.
    let changed = sqlx::query(
        "UPDATE orders SET status='paid' WHERE id=$1::uuid AND payment_id=$2 AND mode='khipu' AND status='pending'"
    ).bind(&order.id).bind(&event.payment_id).execute(&app.db).await?.rows_affected();
    tracing::info!(operation = "webhook", outcome = if changed == 1 { "paid" } else { "duplicate" },
        order_id = %order.id, payment_id = %event.payment_id);
    Ok(StatusCode::OK)
}

#[cfg(test)]
#[path = "verification_tests.rs"]
mod tests;
