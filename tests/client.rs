mod common;

use laravel::http::Method;
use laravel::http::client;
use laravel::testing::prelude::*;
use razorpay::{
    CreateOrder, CreatePaymentLink, CreateRefund, LinkCustomer, ListParams, OrderStatus,
    PaymentStatus, Razorpay, RazorpayError, RefundStatus, SubscriptionStatus,
};
use serde_json::json;

use common::{KEY_ID, KEY_SECRET};

#[laravel::test(app = common::create)]
async fn orders_are_created_with_the_key(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.razorpay.com/v1/orders",
            common::order("order_1", "created"),
        )
        .prevent_stray_requests();

    let razorpay = app.resolve::<Razorpay>().await;

    let order = razorpay
        .orders()
        .create(
            CreateOrder::inr(49900)
                .receipt("rcpt_1")
                .note("user_id", "42"),
        )
        .await?;

    assert_eq!(order.id, "order_1");
    assert_eq!(order.status, OrderStatus::Created);
    assert_eq!(order.amount_due, 49900);

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://api.razorpay.com/v1/orders"
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("Basic "))
            && request.data()["amount"] == 49900
            && request.data()["currency"] == "INR"
            && request.data()["notes"]["user_id"] == "42"
    });

    let [(request, _)] = http.recorded().try_into().unwrap();
    let credentials = request
        .header("authorization")
        .unwrap()
        .trim_start_matches("Basic ")
        .to_owned();
    assert_eq!(
        decode_base64(&credentials),
        format!("{KEY_ID}:{KEY_SECRET}")
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn ids_are_encoded_into_the_path(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "api.razorpay.com/*",
        common::payment("pay_1", "order_1", "captured"),
    );

    let razorpay = app.resolve::<Razorpay>().await;
    razorpay.payments().fetch("../orders").await?;

    http.assert_sent(|request| request.url() == "https://api.razorpay.com/v1/payments/..%2Forders");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn payments_are_captured_and_refunded(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.razorpay.com/v1/payments/pay_1/capture", common::payment("pay_1", "order_1", "captured"))
        .with(
            "api.razorpay.com/v1/payments/pay_1/refund",
            json!({
                "id": "rfnd_1", "entity": "refund", "amount": 10000, "currency": "INR",
                "payment_id": "pay_1", "notes": [], "status": "processed",
                "speed_requested": "optimum", "speed_processed": "instant", "created_at": 1_700_000_200,
            }),
        );

    let razorpay = app.resolve::<Razorpay>().await;

    let payment = razorpay.payments().capture("pay_1", 49900, "INR").await?;
    assert_eq!(payment.status, PaymentStatus::Captured);
    assert_eq!(payment.notes["user_id"], "42");

    let refund = razorpay
        .payments()
        .refund("pay_1", CreateRefund::partial(10000).instant())
        .await?;
    assert_eq!(refund.status, RefundStatus::Processed);
    assert_eq!(refund.speed_processed, Some(razorpay::RefundSpeed::Instant));

    http.assert_sent(|request| {
        request.url().ends_with("/payments/pay_1/capture")
            && request.data() == json!({ "amount": 49900, "currency": "INR" })
    });
    http.assert_sent(|request| {
        request.url().ends_with("/payments/pay_1/refund")
            && request.data() == json!({ "amount": 10000, "speed": "optimum" })
    });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn razorpay_errors_are_read(app: Application) {
    let _http = client::fake().with(
        "api.razorpay.com/*",
        client::response().status(400).json(json!({
            "error": {
                "code": "BAD_REQUEST_ERROR",
                "description": "The amount must be atleast INR 1.00",
                "field": "amount",
                "source": "business",
                "step": "payment_initiation",
                "reason": "input_validation_failed",
                "metadata": {},
            }
        })),
    );

    let razorpay = app.resolve::<Razorpay>().await;
    let error = razorpay
        .orders()
        .create(CreateOrder::inr(10))
        .await
        .unwrap_err();

    assert!(error.is_client_error());
    assert_eq!(error.code(), Some("BAD_REQUEST_ERROR"));
    let api = error.api().unwrap();
    assert_eq!(api.status, 400);
    assert_eq!(api.field.as_deref(), Some("amount"));
    assert_eq!(api.source.as_deref(), Some("business"));
    assert_eq!(api.reason.as_deref(), Some("input_validation_failed"));
}

#[laravel::test(app = common::create)]
async fn unreachable_razorpay_is_a_connection_error(app: Application) {
    let _http = client::fake().with("api.razorpay.com/*", client::failed_connection());

    let razorpay = app.resolve::<Razorpay>().await;
    let error = razorpay.orders().fetch("order_1").await.unwrap_err();

    assert!(matches!(error, RazorpayError::Connection(_)));
}

#[laravel::test(app = common::create)]
async fn lists_send_their_filters(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "api.razorpay.com/v1/orders*",
        json!({ "entity": "collection", "count": 1, "items": [common::order("order_1", "paid")] }),
    );

    let razorpay = app.resolve::<Razorpay>().await;
    let orders = razorpay
        .orders()
        .all(&ListParams::new().count(5).skip(10))
        .await?;

    assert_eq!(orders.count, 1);
    assert!(orders.items[0].is_paid());

    http.assert_sent(|request| {
        request.url() == "https://api.razorpay.com/v1/orders?count=5&skip=10"
    });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn payment_links_are_created_and_listed(app: Application) -> laravel::Result<()> {
    let link = json!({
        "id": "plink_1", "amount": 100000, "amount_paid": 0, "currency": "INR",
        "accept_partial": false, "description": "Invoice #42", "reference_id": "INV-42",
        "short_url": "https://rzp.io/i/abc", "status": "created", "upi_link": false,
        "customer": { "name": "Gaurav", "email": "gaurav@example.com", "contact": "+919000090000" },
        "notes": null, "created_at": 1_700_000_000,
    });

    let http = client::fake()
        .with(
            "api.razorpay.com/v1/payment_links?*",
            json!({ "payment_links": [link.clone()] }),
        )
        .with("api.razorpay.com/v1/payment_links", link);

    let razorpay = app.resolve::<Razorpay>().await;

    let created = razorpay
        .payment_links()
        .create(
            CreatePaymentLink::inr(100000)
                .description("Invoice #42")
                .reference_id("INV-42")
                .customer(LinkCustomer {
                    name: Some("Gaurav".into()),
                    email: Some("gaurav@example.com".into()),
                    contact: None,
                })
                .notify(true, true)
                .callback_url("https://example.com/paid"),
        )
        .await?;

    assert_eq!(created.short_url, "https://rzp.io/i/abc");
    assert!(created.notes.is_empty());

    let links = razorpay
        .payment_links()
        .all(&ListParams::new().count(1))
        .await?;
    assert_eq!(links.len(), 1);

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.data()["callback_method"] == "get"
            && request.data()["notify"] == json!({ "sms": true, "email": true })
            && request.data()["customer"]
                == json!({ "name": "Gaurav", "email": "gaurav@example.com" })
    });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn subscriptions_are_cancelled_at_the_cycle_end(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "api.razorpay.com/*",
        json!({
            "id": "sub_1", "entity": "subscription", "plan_id": "plan_1", "status": "active",
            "quantity": 1, "total_count": 12, "paid_count": 3, "has_scheduled_changes": false,
            "notes": [], "created_at": 1_700_000_000,
        }),
    );

    let razorpay = app.resolve::<Razorpay>().await;
    let subscription = razorpay.subscriptions().cancel("sub_1", true).await?;

    assert_eq!(subscription.status, SubscriptionStatus::Active);

    http.assert_sent(|request| {
        request.url() == "https://api.razorpay.com/v1/subscriptions/sub_1/cancel"
            && request.data() == json!({ "cancel_at_cycle_end": 1 })
    });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_check_command_tries_the_key(app: Application) {
    let _http = client::fake().with(
        "api.razorpay.com/v1/orders*",
        json!({ "entity": "collection", "count": 0, "items": [] }),
    );

    app.command("razorpay:check")
        .await
        .assert_successful()
        .assert_error_output_contains("test mode")
        .assert_error_output_contains("The API accepted the key.");
}

#[laravel::test(app = common::create)]
async fn the_check_command_fails_on_a_refused_key(app: Application) {
    let _http = client::fake().with(
        "api.razorpay.com/*",
        client::response().status(401).json(json!({
            "error": { "code": "BAD_REQUEST_ERROR", "description": "Authentication failed" }
        })),
    );

    app.command("razorpay:check")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Authentication failed");
}

#[laravel::test]
async fn a_malformed_key_stops_the_application_from_booting() {
    let error = common::configure()
        .with_envs([("RAZORPAY_KEY_ID", "not-a-key")])
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("RAZORPAY_KEY_ID"), "{error}");
}

fn decode_base64(input: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut bits = 0u32;
    let mut count = 0;
    let mut output = Vec::new();

    for byte in input.bytes().filter(|byte| *byte != b'=') {
        bits = (bits << 6) | ALPHABET.iter().position(|c| *c == byte).unwrap() as u32;
        count += 6;

        if count >= 8 {
            count -= 8;
            output.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }

    String::from_utf8(output).unwrap()
}
