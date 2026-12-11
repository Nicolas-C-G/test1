use super::*;
use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::State,
    http::{Request, Response},
    routing::{get, post},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use tower::ServiceExt;

const KEY: &str = "fixture-api-key";
const SECRET: &str = "fixture-merchant-secret";
const ID: &str = "abc123def456";

fn sign(body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(b"1711965600393.");
    mac.update(body);
    format!(
        "t=1711965600393,s={}",
        STANDARD.encode(mac.finalize().into_bytes())
    )
}

#[test]
fn exact_money_raw_signature_and_host_allowlist() {
    for (literal, expected) in [
        ("8990.0000", Some(8990)),
        ("8990.0001", None),
        ("2147483648", None),
        ("-1", None),
        ("8e3", None),
        (r#""8990.0000""#, Some(8990)),
        ("null", None),
    ] {
        assert_eq!(
            exact_pesos(&serde_json::from_str(literal).unwrap()),
            expected,
            "{literal}"
        );
    }
    let bytes = br#"{ "payment_id": "abc123def456" }"#;
    let signature = sign(bytes);
    assert!(signed(SECRET, &signature, bytes).is_some());
    assert!(signed(SECRET, &signature, br#"{"payment_id":"abc123def456"}"#).is_none());
    assert!(signed("bad-secret", &signature, bytes).is_none());
    assert!(hosted_url("https://khipu.com/payment/info/abc123def456"));
    assert!(hosted_url(
        "https://app.khipu.com/payment/info/abc123def456"
    ));
    for url in [
        "http://khipu.com",
        "https://khipu.com.example.test",
        "https://user@khipu.com",
        "https://khipu.com:444",
    ] {
        assert!(!hosted_url(url));
    }
}

#[derive(Default)]
struct Fixture {
    banks: AtomicUsize,
    creates: AtomicUsize,
    verifies: AtomicUsize,
    create_body: Mutex<Value>,
    verification: Mutex<Value>,
    delay_create: AtomicUsize,
}

async fn fixture() -> (Arc<Fixture>, Config) {
    let fixture = Arc::new(Fixture::default());
    let router = Router::new()
        .route("/v3/banks", get(|State(f): State<Arc<Fixture>>, headers: HeaderMap| async move {
            f.banks.fetch_add(1, Ordering::SeqCst);
            match headers.get("x-api-key").unwrap().to_str().unwrap() {
                KEY => Ok(Json(json!({"banks":[{"name":"Banco local","bank_id":"local"},{"name":"DemoBank","bank_id":"fixture-bank"}]}))),
                "no-demo" => Ok(Json(json!({"banks":[]}))),
                _ => Err(StatusCode::UNAUTHORIZED),
            }
        }))
        .route("/v3/payments", post(|State(f): State<Arc<Fixture>>, headers: HeaderMap, Json(body): Json<Value>| async move {
            assert_eq!(headers["x-api-key"], KEY);
            f.creates.fetch_add(1, Ordering::SeqCst);
            *f.create_body.lock().unwrap() = body;
            tokio::time::sleep(Duration::from_millis(f.delay_create.load(Ordering::SeqCst) as u64)).await;
            Json(json!({"payment_id":ID,"payment_url":"https://khipu.com/payment/info/abc123def456"}))
        }))
        .route("/v3/payments/{id}", get(|State(f): State<Arc<Fixture>>, headers: HeaderMap, axum::extract::Path(id): axum::extract::Path<String>| async move {
            assert_eq!(headers["x-api-key"], KEY);
            assert_eq!(id, ID);
            f.verifies.fetch_add(1, Ordering::SeqCst);
            let value = f.verification.lock().unwrap().clone();
            if value.is_null() { return Err(StatusCode::BAD_GATEWAY); }
            Ok(Json(value))
        }))
        .with_state(fixture.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = Client::new(KEY.into(), base).unwrap();
    (
        fixture,
        Config {
            client,
            secret: SECRET.into(),
            origin: "https://shop.example.test".into(),
        },
    )
}

#[tokio::test]
#[ignore = "requires permission to bind a loopback fixture"]
async fn probe_is_read_only() {
    let (f, config) = fixture().await;
    assert_eq!(config.client.bank().await, Ok("fixture-bank".into()));
    for (key, expected) in [
        ("invalid", "credentials_rejected"),
        ("no-demo", "demobank_unavailable"),
    ] {
        let mut client = config.client.clone();
        client.key = key.into();
        assert_eq!(client.bank().await, Err(expected));
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut client = config.client;
    client.base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    assert_eq!(client.bank().await, Err("provider_transport_error"));
    assert_eq!(f.banks.load(Ordering::SeqCst), 3);
    assert_eq!(f.creates.load(Ordering::SeqCst), 0);
    assert_eq!(f.verifies.load(Ordering::SeqCst), 0);
}

async fn dispatch(
    router: &Router,
    method: &str,
    uri: &str,
    body: &str,
    signature: Option<&str>,
) -> Response<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(signature) = signature {
        request = request.header("x-khipu-signature", signature);
    }
    router
        .clone()
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap()
}

async fn response_json(response: Response<Body>) -> Value {
    serde_json::from_slice(&to_bytes(response.into_body(), 32768).await.unwrap()).unwrap()
}

fn attempt(n: u8, lines: Value) -> String {
    json!({"attempt": format!("4cd24f45-9a18-4000-8b00-0000000000{n:02x}"), "lines": lines})
        .to_string()
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database and loopback fixtures"]
async fn checkout_and_webhook() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_writer(move || LogWriter(writer.clone()))
        .finish();
    let _subscriber = tracing::subscriber::set_default(subscriber);
    let db = sqlx::PgPool::connect(&env::var("TEST_DATABASE_URL").expect("set TEST_DATABASE_URL"))
        .await
        .unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    let mut conn = db.acquire().await.unwrap();
    // This suite expects a fresh, dedicated database. Refuse to delete data.
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM orders")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(count, 0, "use a fresh test database");
    drop(conn);
    let (f, mut config) = fixture().await;
    config.client.http = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .retry(reqwest::retry::never())
        .build()
        .unwrap();
    let mock = shop::router(App {
        db: db.clone(),
        provider: None,
    });
    let live = shop::router(App {
        db: db.clone(),
        provider: Some(config),
    });
    let exact = json!([{"id":"esp32","quantity":1,"price":1},{"id":"dupont","quantity":1}]);
    let over = json!([{"id":"esp32","quantity":2}]);
    for router in [&mock, &live] {
        for invalid in [
            json!([]),
            json!([{"id":"no","quantity":1}]),
            json!([{"id":"motor","quantity":0}]),
            json!([{"id":"motor","quantity":11}]),
            json!([{"id":"motor","quantity":1},{"id":"motor","quantity":1}]),
        ] {
            assert_eq!(
                dispatch(router, "POST", "/api/orders", &attempt(1, invalid), None)
                    .await
                    .status(),
                400
            );
        }
        assert_eq!(
            dispatch(
                router,
                "POST",
                "/api/orders",
                &attempt(2, over.clone()),
                None
            )
            .await
            .status(),
            422
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM orders")
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
    assert_eq!(f.banks.load(Ordering::SeqCst), 0);
    for (n, decision, expected) in [(3, "approve", "paid"), (4, "cancel", "canceled")] {
        let body = attempt(n, exact.clone());
        let first = response_json(dispatch(&mock, "POST", "/api/orders", &body, None).await).await;
        assert_eq!(first["total"], 5000);
        assert_eq!(
            response_json(dispatch(&mock, "POST", "/api/orders", &body, None).await).await,
            first
        );
        assert_eq!(
            dispatch(&live, "POST", "/api/orders", &body, None)
                .await
                .status(),
            409
        );
        assert_eq!(
            dispatch(
                &mock,
                "POST",
                "/api/orders",
                &attempt(n, json!([{"id":"motor","quantity":1}])),
                None
            )
            .await
            .status(),
            409
        );
        let id = first["id"].as_str().unwrap();
        let path = format!("/api/mock/{id}");
        assert_eq!(
            response_json(dispatch(&mock, "POST", &path, &json!(decision).to_string(), None).await)
                .await["status"],
            expected
        );
        for replay in ["approve", "cancel"] {
            assert_eq!(
                response_json(
                    dispatch(&mock, "POST", &path, &json!(replay).to_string(), None).await
                )
                .await["status"],
                expected
            );
        }
        assert_eq!(
            response_json(dispatch(&mock, "GET", &format!("/api/orders/{id}"), "", None).await)
                .await["status"],
            expected
        );
    }
    assert_eq!(
        dispatch(&mock, "GET", "/api/orders/invalid", "", None)
            .await
            .status(),
        404
    );
    let body = attempt(5, exact.clone());
    let (one, two) = tokio::join!(
        dispatch(&live, "POST", "/api/orders", &body, None),
        dispatch(&live, "POST", "/api/orders", &body, None)
    );
    let (one, two) = (response_json(one).await, response_json(two).await);
    assert_eq!(one["id"], two["id"]);
    assert_eq!(f.creates.load(Ordering::SeqCst), 1);
    let id = one["id"].as_str().unwrap();
    let order_path = format!("/api/orders/{id}");
    let order = response_json(dispatch(&live, "GET", &order_path, "", None).await).await;
    assert_eq!(
        order["payment_url"],
        "https://khipu.com/payment/info/abc123def456"
    );
    assert_eq!(
        *f.create_body.lock().unwrap(),
        json!({
            "amount":5000,"currency":"CLP","subject":"Pedido Taller Circuito","transaction_id":id,"bank_id":"fixture-bank",
            "return_url":format!("https://shop.example.test/pedido/{id}"),
            "cancel_url":format!("https://shop.example.test/pedido/{id}?abandono=1"),
            "notify_url":"https://shop.example.test/webhooks/khipu","notify_api_version":"3.0"
        })
    );
    assert_eq!(
        dispatch(&live, "GET", &format!("/pedido/{id}?abandono=1"), "", None)
            .await
            .status(),
        200
    );
    assert_eq!(
        response_json(dispatch(&live, "GET", &order_path, "", None).await).await["status"],
        "pending"
    );
    assert_eq!(
        dispatch(
            &live,
            "POST",
            &format!("/api/mock/{id}"),
            r#""approve""#,
            None
        )
        .await
        .status(),
        404
    );
    let event = json!({"transaction_id":id,"payment_id":ID,"amount":"5000.0000","currency":"CLP","payer_email":"payer-fixture@example.test"});
    let payload = event.to_string();
    let path = "/webhooks/khipu";
    assert_eq!(
        dispatch(&live, "POST", path, &payload, Some("bad"))
            .await
            .status(),
        401
    );
    assert_eq!(
        dispatch(
            &live,
            "POST",
            path,
            &format!(" {payload}"),
            Some(&sign(payload.as_bytes()))
        )
        .await
        .status(),
        401
    );
    let signature = sign(payload.as_bytes());
    let mut bad_event = event.clone();
    bad_event["amount"] = json!("5000.0001");
    let bad_payload = bad_event.to_string();
    let bad_signature = sign(bad_payload.as_bytes());
    assert_eq!(
        dispatch(&live, "POST", path, &bad_payload, Some(&bad_signature))
            .await
            .status(),
        400
    );
    assert_eq!(f.verifies.load(Ordering::SeqCst), 0);
    assert_eq!(
        dispatch(&live, "POST", path, &payload, Some(&signature))
            .await
            .status(),
        503
    );

    let mut verified = event.clone();
    verified["amount"] = serde_json::from_str("5000.0000").unwrap();
    verified["status"] = json!("done");
    verified["status_detail"] = json!("normal");
    for (field, value, status) in [
        ("payment_id", json!("000000000000"), 400),
        ("transaction_id", json!("unknown"), 400),
        ("amount", json!("5000.0001"), 400),
        ("currency", json!("USD"), 400),
        ("status", json!("verifying"), 503),
        ("status_detail", json!("marked-paid-by-receiver"), 400),
    ] {
        let mut mismatch = verified.clone();
        mismatch[field] = value;
        *f.verification.lock().unwrap() = mismatch;
        assert_eq!(
            dispatch(&live, "POST", path, &payload, Some(&signature))
                .await
                .status(),
            status
        );
        assert_eq!(
            response_json(dispatch(&live, "GET", &order_path, "", None).await).await["status"],
            "pending"
        );
    }
    *f.verification.lock().unwrap() = verified;
    let (one, two) = tokio::join!(
        dispatch(&live, "POST", path, &payload, Some(&signature)),
        dispatch(&live, "POST", path, &payload, Some(&signature))
    );
    assert_eq!(
        (one.status(), two.status()),
        (StatusCode::OK, StatusCode::OK)
    );
    let before = f.verifies.load(Ordering::SeqCst);
    assert_eq!(
        dispatch(&live, "POST", path, &payload, Some(&signature))
            .await
            .status(),
        200
    );
    assert_eq!(f.verifies.load(Ordering::SeqCst), before);
    assert_eq!(
        response_json(dispatch(&live, "GET", &order_path, "", None).await).await["status"],
        "paid"
    );

    f.delay_create.store(3000, Ordering::SeqCst);
    let body = attempt(6, exact);
    let timed_out = response_json(dispatch(&live, "POST", "/api/orders", &body, None).await).await;
    assert_eq!(timed_out["status"], "unconfirmed");
    assert_eq!(
        response_json(dispatch(&live, "POST", "/api/orders", &body, None).await).await,
        timed_out
    );
    assert_eq!(f.creates.load(Ordering::SeqCst), 2);

    let captured = String::from_utf8(log.lock().unwrap().clone()).unwrap();
    for sensitive in [
        KEY,
        SECRET,
        "payer-fixture@example.test",
        "payer_email",
        &payload,
        &signature,
    ] {
        assert!(!captured.contains(sensitive));
    }
    let events: Vec<Value> = captured
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        events
            .iter()
            .all(|event| event["timestamp"].is_string() && event["level"].is_string())
    );
    for (operation, outcome) in [
        ("checkout", "rejected"),
        ("checkout", "replayed"),
        ("provider_create", "provider_timeout"),
        ("provider_verify", "provider_rejected"),
        ("webhook", "paid"),
        ("webhook", "duplicate"),
        ("mock_completion", "canceled"),
    ] {
        assert!(
            events
                .iter()
                .any(|event| event["fields"]["operation"] == operation
                    && event["fields"]["outcome"] == outcome),
            "{operation}: {outcome}"
        );
    }
    assert_eq!(
        events
            .iter()
            .filter(|event| event["fields"]["operation"] == "webhook"
                && event["fields"]["outcome"] == "paid")
            .count(),
        1
    );
}

struct LogWriter(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for LogWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
