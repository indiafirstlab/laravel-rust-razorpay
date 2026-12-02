mod common;

use laravel::event;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use razorpay::{Order, PaymentVerified, Razorpay, signature};

use common::{KEY_ID, KEY_SECRET};

fn order() -> Order {
    serde_json::from_value(common::order("order_1", "created")).unwrap()
}

/// The host application: a page that opens Checkout, and the pages Checkout sends people to.
fn configure() -> ApplicationBuilder {
    common::configure_at(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures")).with_routing(
        |routing, _| {
            routing.web(|route| {
                route.get("/pay", async |razorpay: Inject<Razorpay>| {
                    razorpay
                        .checkout(&order())
                        .description("Order #1")
                        .customer_email("customer@example.com")
                        .view()
                });

                route.get("/embedded", async |razorpay: Inject<Razorpay>| {
                    view("embedded", razorpay.checkout(&order()).data())
                });

                route.get("/thanks", async |request: Request| {
                    format!("Thanks {}", request.uri().query().unwrap_or_default())
                });

                route.get("/failed", async |request: Request| {
                    format!(
                        "Payment failed {}",
                        request.uri().query().unwrap_or_default()
                    )
                });
            });
        },
    )
}

fn create() -> Application {
    configure().create()
}

#[laravel::test(app = create)]
async fn the_checkout_page_opens_checkout_for_the_order(app: Application) {
    app.get("/pay")
        .await
        .assert_ok()
        .assert_see("checkout.razorpay.com/v1/checkout.js")
        .assert_see(KEY_ID)
        .assert_see("order_1")
        .assert_see("₹499.00")
        .assert_see("Acme Store")
        .assert_see("Order #1")
        .assert_see("customer@example.com")
        .assert_see_html(r#"action="/razorpay/callback""#)
        .assert_see_html(r#"name="_token""#)
        .assert_see("open();")
        .assert_dont_see(KEY_SECRET);
}

#[laravel::test(app = create)]
async fn the_button_partial_works_inside_another_view(app: Application) {
    app.get("/embedded")
        .await
        .assert_ok()
        .assert_see("My own page")
        .assert_see("Pay now")
        .assert_see(KEY_ID)
        .assert_dont_see(KEY_SECRET);
}

#[laravel::test(app = create)]
async fn a_verified_payment_redirects_to_the_success_url(app: Application) {
    let events = event::fake();

    app.post("/razorpay/callback")
        .form([
            ("razorpay_payment_id", "pay_1"),
            ("razorpay_order_id", "order_1"),
            (
                "razorpay_signature",
                &signature::sign("order_1|pay_1", KEY_SECRET),
            ),
        ])
        .await
        .assert_redirect_to("/thanks?razorpay_payment_id=pay_1&razorpay_order_id=order_1");

    events.assert_dispatched_where::<PaymentVerified>(|event| {
        event.payment_id == "pay_1"
            && event.order_id.as_deref() == Some("order_1")
            && event.subscription_id.is_none()
    });
}

#[laravel::test(app = create)]
async fn a_verified_subscription_payment_redirects_to_the_success_url(app: Application) {
    let events = event::fake();

    app.post("/razorpay/callback")
        .form([
            ("razorpay_payment_id", "pay_1"),
            ("razorpay_subscription_id", "sub_1"),
            (
                "razorpay_signature",
                &signature::sign("pay_1|sub_1", KEY_SECRET),
            ),
        ])
        .await
        .assert_redirect_to("/thanks?razorpay_payment_id=pay_1&razorpay_subscription_id=sub_1");

    events.assert_dispatched_where::<PaymentVerified>(|event| {
        event.subscription_id.as_deref() == Some("sub_1")
    });
}

#[laravel::test(app = create)]
async fn a_forged_payment_redirects_to_the_failure_url(app: Application) {
    let events = event::fake();

    let response = app
        .post("/razorpay/callback")
        .form([
            ("razorpay_payment_id", "pay_2"),
            ("razorpay_order_id", "order_1"),
            (
                "razorpay_signature",
                &signature::sign("order_1|pay_1", KEY_SECRET),
            ),
        ])
        .await;

    response.assert_redirect_to("/failed?razorpay_error=invalid_signature");

    events.assert_not_dispatched::<PaymentVerified>();
}

#[laravel::test(app = create)]
async fn a_callback_without_an_order_or_subscription_is_refused(app: Application) {
    let events = event::fake();

    app.post("/razorpay/callback")
        .form([
            ("razorpay_payment_id", "pay_1"),
            ("razorpay_signature", "abc"),
        ])
        .await
        .assert_redirect_to("/failed?razorpay_error=invalid_signature");

    events.assert_nothing_dispatched();
}
