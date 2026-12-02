#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use razorpay::RazorpayServiceProvider;
use serde_json::{Value, json};

pub const KEY_ID: &str = "rzp_test_1DP5mmOlF5G5ag";
pub const KEY_SECRET: &str = "thisisasecret";
pub const WEBHOOK_SECRET: &str = "webhook-secret";

pub fn configure() -> ApplicationBuilder {
    configure_at(env!("CARGO_MANIFEST_DIR"))
}

/// A test application whose own files (such as its views) live under `base_path`.
pub fn configure_at(base_path: &str) -> ApplicationBuilder {
    Application::configure()
        .for_testing(base_path)
        .with_envs([
            ("RAZORPAY_KEY_ID", KEY_ID),
            ("RAZORPAY_KEY_SECRET", KEY_SECRET),
            ("RAZORPAY_WEBHOOK_SECRET", WEBHOOK_SECRET),
            ("RAZORPAY_SUCCESS_URL", "/thanks"),
            ("RAZORPAY_FAILURE_URL", "/failed"),
            ("RAZORPAY_CHECKOUT_NAME", "Acme Store"),
        ])
        .with_providers(|providers| {
            providers.add(RazorpayServiceProvider);
        })
}

pub fn create() -> Application {
    configure().create()
}

pub fn order(id: &str, status: &str) -> Value {
    json!({
        "id": id,
        "entity": "order",
        "amount": 49900,
        "amount_paid": if status == "paid" { 49900 } else { 0 },
        "amount_due": if status == "paid" { 0 } else { 49900 },
        "currency": "INR",
        "receipt": "rcpt_1",
        "offer_id": null,
        "status": status,
        "attempts": 0,
        "notes": [],
        "created_at": 1_700_000_000,
    })
}

pub fn payment(id: &str, order_id: &str, status: &str) -> Value {
    json!({
        "id": id,
        "entity": "payment",
        "amount": 49900,
        "currency": "INR",
        "status": status,
        "order_id": order_id,
        "international": false,
        "method": "upi",
        "amount_refunded": 0,
        "refund_status": null,
        "captured": status == "captured",
        "vpa": "customer@okbank",
        "email": "customer@example.com",
        "contact": "+919000090000",
        "notes": { "user_id": "42" },
        "fee": 1178,
        "tax": 180,
        "created_at": 1_700_000_100,
    })
}
