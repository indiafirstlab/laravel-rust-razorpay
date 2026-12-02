mod common;

use laravel::event;
use laravel::testing::prelude::*;
use razorpay::WebhookReceived;
use razorpay::events::{OrderPaid, PaymentCaptured, SubscriptionCharged};
use razorpay::signature;
use serde_json::json;

use common::WEBHOOK_SECRET;

fn order_paid() -> String {
    json!({
        "entity": "event",
        "account_id": "acc_BFQ7uQEaa7j2z7",
        "event": "order.paid",
        "contains": ["payment", "order"],
        "payload": {
            "payment": { "entity": common::payment("pay_1", "order_1", "captured") },
            "order": { "entity": common::order("order_1", "paid") },
        },
        "created_at": 1_700_000_300,
    })
    .to_string()
}

fn post_webhook(app: &Application, body: &str, signature: &str) -> laravel::testing::TestRequest {
    app.post("/razorpay/webhook")
        .header("content-type", "application/json")
        .header("x-razorpay-signature", signature)
        .header("x-razorpay-event-id", "evt_1")
        .body(body.to_owned())
}

#[laravel::test(app = common::create)]
async fn a_signed_webhook_dispatches_its_events(app: Application) {
    let events = event::fake();
    let body = order_paid();

    post_webhook(&app, &body, &signature::sign(&body, WEBHOOK_SECRET))
        .await
        .assert_ok();

    events.assert_dispatched_where::<OrderPaid>(|event| {
        event.event_id.as_deref() == Some("evt_1")
            && event.order.id == "order_1"
            && event.order.is_paid()
            && event.payment.id == "pay_1"
            && event.payment.notes["user_id"] == "42"
    });
    events.assert_dispatched_where::<WebhookReceived>(|event| {
        event.webhook.event == "order.paid"
            && event.webhook.account_id.as_deref() == Some("acc_BFQ7uQEaa7j2z7")
    });
    events.assert_not_dispatched::<PaymentCaptured>();
}

#[laravel::test(app = common::create)]
async fn subscription_charges_carry_the_subscription_and_payment(app: Application) {
    let events = event::fake();
    let body = json!({
        "entity": "event",
        "account_id": "acc_1",
        "event": "subscription.charged",
        "contains": ["subscription", "payment"],
        "payload": {
            "subscription": { "entity": {
                "id": "sub_1", "entity": "subscription", "plan_id": "plan_1", "status": "active",
                "quantity": 1, "total_count": 12, "paid_count": 4, "notes": [], "created_at": 1,
            }},
            "payment": { "entity": common::payment("pay_2", "order_2", "captured") },
        },
        "created_at": 1_700_000_300,
    })
    .to_string();

    post_webhook(&app, &body, &signature::sign(&body, WEBHOOK_SECRET))
        .await
        .assert_ok();

    events.assert_dispatched_where::<SubscriptionCharged>(|event| {
        event.subscription.paid_count == 4 && event.payment.id == "pay_2"
    });
}

#[laravel::test(app = common::create)]
async fn events_without_a_typed_event_still_dispatch_the_generic_one(app: Application) {
    let events = event::fake();
    let body = json!({
        "entity": "event", "account_id": "acc_1", "event": "settlement.processed",
        "contains": ["settlement"], "payload": { "settlement": { "entity": { "id": "setl_1" } } },
        "created_at": 1,
    })
    .to_string();

    post_webhook(&app, &body, &signature::sign(&body, WEBHOOK_SECRET))
        .await
        .assert_ok();

    events.assert_dispatched_where::<WebhookReceived>(|event| {
        event.webhook.payload["settlement"]["entity"]["id"] == "setl_1"
    });
}

#[laravel::test(app = common::create)]
async fn a_bad_signature_is_rejected(app: Application) {
    let events = event::fake();
    let body = order_paid();

    post_webhook(&app, &body, &signature::sign(&body, "wrong-secret"))
        .await
        .assert_bad_request();
    post_webhook(&app, &body, "not-even-hex")
        .await
        .assert_bad_request();

    events.assert_nothing_dispatched();
}

#[laravel::test(app = common::create)]
async fn a_tampered_body_is_rejected(app: Application) {
    let events = event::fake();
    let body = order_paid();
    let signature = signature::sign(&body, WEBHOOK_SECRET);

    post_webhook(&app, &body.replace("49900", "1"), &signature)
        .await
        .assert_bad_request();

    events.assert_nothing_dispatched();
}

#[laravel::test(app = common::create)]
async fn a_missing_signature_is_rejected(app: Application) {
    app.post("/razorpay/webhook")
        .header("content-type", "application/json")
        .body(order_paid())
        .await
        .assert_bad_request();
}

#[laravel::test]
async fn without_a_webhook_secret_there_is_no_webhook_route() {
    let app = common::configure()
        .with_envs([("RAZORPAY_WEBHOOK_SECRET", "")])
        .create();

    let body = order_paid();

    app.post("/razorpay/webhook")
        .header("content-type", "application/json")
        .header("x-razorpay-signature", signature::sign(&body, ""))
        .body(body)
        .await
        .assert_not_found();
}

fn with_custom_webhook_path() -> Application {
    common::configure()
        .with_envs([("RAZORPAY_WEBHOOK_PATH", "/hooks/razorpay")])
        .create()
}

#[laravel::test(app = with_custom_webhook_path)]
async fn the_webhook_path_can_be_changed(app: Application) {
    let events = event::fake();
    let body = order_paid();

    app.post("/hooks/razorpay")
        .header("content-type", "application/json")
        .header(
            "x-razorpay-signature",
            signature::sign(&body, WEBHOOK_SECRET),
        )
        .body(body)
        .await
        .assert_ok();

    events.assert_dispatched::<OrderPaid>();
}
