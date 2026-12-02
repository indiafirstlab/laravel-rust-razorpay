//! Regression tests for the issues in BUG.md.

mod common;

use laravel::event;
use laravel::http::client;
use laravel::testing::prelude::*;
use razorpay::events::OrderPaid;
use razorpay::{CreateOrder, Razorpay, RazorpayError, WebhookReceived, signature};
use serde_json::json;

use common::WEBHOOK_SECRET;

fn without_keys() -> Application {
    common::configure()
        .with_envs([("RAZORPAY_KEY_ID", ""), ("RAZORPAY_KEY_SECRET", "")])
        .create()
}

fn without_callback() -> Application {
    common::configure()
        .with_envs([("RAZORPAY_CALLBACK_ENABLED", "false")])
        .create()
}

// 1. The app can't boot without Razorpay keys.

#[laravel::test]
async fn the_application_boots_without_keys() {
    without_keys()
        .boot()
        .await
        .expect("booting without keys should work");
}

#[laravel::test(app = without_keys)]
async fn without_keys_the_api_is_off_and_nothing_is_sent(app: Application) {
    let http = client::fake();
    let razorpay = app.resolve::<Razorpay>().await;

    assert!(!razorpay.is_configured());
    assert_eq!(razorpay.key_id(), None);

    let error = razorpay
        .orders()
        .create(CreateOrder::inr(100))
        .await
        .unwrap_err();

    assert!(matches!(error, RazorpayError::NotConfigured));
    assert!(matches!(
        razorpay.verify_payment("order_1", "pay_1", "abc"),
        Err(RazorpayError::NotConfigured)
    ));

    http.assert_nothing_sent();
}

#[laravel::test(app = without_keys)]
async fn the_check_command_says_payments_are_off(app: Application) {
    app.command("razorpay:check")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Payments are off");
}

#[laravel::test]
async fn half_a_key_stops_the_application_from_booting() {
    let error = common::configure()
        .with_envs([("RAZORPAY_KEY_SECRET", "")])
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("RAZORPAY_KEY_SECRET"), "{error}");
}

// 2. A webhook whose entity doesn't parse was acknowledged and dropped.

fn post_webhook(app: &Application, body: String) -> laravel::testing::TestRequest {
    app.post("/razorpay/webhook")
        .header("content-type", "application/json")
        .header(
            "x-razorpay-signature",
            signature::sign(&body, WEBHOOK_SECRET),
        )
        .body(body)
}

#[laravel::test(app = common::create)]
async fn an_unreadable_typed_webhook_fails_so_razorpay_retries(app: Application) {
    let events = event::fake();

    // The payment has no `amount`, which can't be defaulted.
    let body = json!({
        "event": "order.paid",
        "payload": {
            "payment": { "entity": { "id": "pay_1", "currency": "INR", "status": "captured" } },
            "order": { "entity": common::order("order_1", "paid") },
        },
    })
    .to_string();

    post_webhook(&app, body).await.assert_status(500);

    events.assert_not_dispatched::<OrderPaid>();
    // Generic listeners still see the payload.
    events.assert_dispatched_where::<WebhookReceived>(|event| event.webhook.event == "order.paid");
}

#[laravel::test(app = common::create)]
async fn missing_scalar_fields_dont_stop_the_event(app: Application) {
    let events = event::fake();

    // BUG.md's repro: the payment has no `currency`.
    let body = json!({
        "event": "order.paid",
        "payload": {
            "payment": { "entity": { "id": "pay_1", "amount": 100, "status": "captured", "order_id": "order_1" } },
            "order": { "entity": { "id": "order_1", "amount": 100, "currency": "INR", "status": "paid" } },
        },
    })
    .to_string();

    post_webhook(&app, body).await.assert_ok();

    events.assert_dispatched_where::<OrderPaid>(|event| {
        event.payment.id == "pay_1" && event.payment.currency.is_empty() && event.order.is_paid()
    });
}

// 5. `/razorpay/callback` was always registered.

#[laravel::test(app = without_callback)]
async fn turning_the_callback_off_leaves_the_route_out(app: Application) {
    app.post("/razorpay/callback")
        .form([
            ("razorpay_payment_id", "pay_1"),
            ("razorpay_signature", "abc"),
        ])
        .await
        .assert_not_found();
}
