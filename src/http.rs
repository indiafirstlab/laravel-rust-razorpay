//! The package's routes: Razorpay's webhook and the checkout page's callback.

use laravel::OrAbort;
use laravel::config::Section;
use laravel::container::Inject;
use laravel::http::{Redirect, Request, StatusCode};
use laravel::validation::Valid;

use crate::client::Razorpay;
use crate::config::RazorpayConfig;
use crate::error::RazorpayError;
use crate::events::{self, PaymentVerified, WebhookPayload, WebhookReceived};

/// `POST /razorpay/webhook`: check the signature, then dispatch the webhook's events.
///
/// Responds `400` to a bad signature or body. `WebhookReceived` is dispatched first, then the
/// typed event. A listener's error, or a typed event whose entities can't be read, responds
/// `500`, so Razorpay retries the delivery later.
pub async fn webhook(razorpay: Inject<Razorpay>, request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let signature = request.header("x-razorpay-signature").or_abort(400)?;

    razorpay.verify_webhook(body, signature)?;

    let webhook: WebhookPayload = serde_json::from_slice(body).map_err(|_| laravel::abort(400))?;
    let event_id = request.header("x-razorpay-event-id").map(str::to_owned);

    tracing::debug!(event = %webhook.event, event_id = ?event_id, "Razorpay webhook received");

    // Read the typed event before dispatching anything, but let `WebhookReceived` listeners see
    // the payload even when it can't be read.
    let typed = events::parse_typed(event_id.clone(), &webhook);

    WebhookReceived { event_id, webhook }.dispatch().await?;

    if let Some(event) = typed? {
        event.dispatch().await?;
    }

    Ok(StatusCode::OK)
}

/// What Checkout hands the page after a successful payment.
#[laravel::input]
#[validate(anyone)]
pub struct CheckoutCallback {
    /// The payment's ID.
    #[validate(required, max_length(64))]
    pub razorpay_payment_id: String,
    /// The order's ID, for an order checkout.
    #[validate(max_length(64))]
    pub razorpay_order_id: Option<String>,
    /// The subscription's ID, for a subscription checkout.
    #[validate(max_length(64))]
    pub razorpay_subscription_id: Option<String>,
    /// The signature over the IDs.
    #[validate(required, max_length(128))]
    pub razorpay_signature: String,
}

/// `POST /razorpay/callback`: check the payment's signature, dispatch [`PaymentVerified`] and send
/// the customer to `RAZORPAY_SUCCESS_URL`, or to `RAZORPAY_FAILURE_URL` when the signature doesn't
/// check out.
pub async fn callback(
    razorpay: Inject<Razorpay>,
    config: Section<RazorpayConfig>,
    Valid(input): Valid<CheckoutCallback>,
) -> laravel::Result<Redirect> {
    let verified = match (&input.razorpay_order_id, &input.razorpay_subscription_id) {
        (Some(order_id), _) => razorpay.verify_payment(
            order_id,
            &input.razorpay_payment_id,
            &input.razorpay_signature,
        ),
        (None, Some(subscription_id)) => razorpay.verify_subscription(
            subscription_id,
            &input.razorpay_payment_id,
            &input.razorpay_signature,
        ),
        (None, None) => Err(RazorpayError::InvalidSignature),
    };

    if verified.is_err() {
        tracing::warn!(payment_id = %input.razorpay_payment_id, "a Razorpay payment's signature didn't check out");

        return Ok(Redirect::to(with_query(
            &config.failure_url,
            &[("razorpay_error", "invalid_signature")],
        )));
    }

    PaymentVerified {
        payment_id: input.razorpay_payment_id.clone(),
        order_id: input.razorpay_order_id.clone(),
        subscription_id: input.razorpay_subscription_id.clone(),
    }
    .dispatch()
    .await?;

    // The signature covers these IDs, so they're Razorpay's own.
    let mut query = vec![("razorpay_payment_id", input.razorpay_payment_id.as_str())];

    if let Some(order_id) = &input.razorpay_order_id {
        query.push(("razorpay_order_id", order_id));
    }

    if let Some(subscription_id) = &input.razorpay_subscription_id {
        query.push(("razorpay_subscription_id", subscription_id));
    }

    Ok(Redirect::to(with_query(&config.success_url, &query)))
}

/// Append `pairs` to `url`'s query string, before any `#fragment`.
fn with_query(url: &str, pairs: &[(&str, &str)]) -> String {
    let (url, fragment) = match url.split_once('#') {
        Some((url, fragment)) => (url, Some(fragment)),
        None => (url, None),
    };

    let query = pairs
        .iter()
        .map(|(key, value)| format!("{}={}", encode(key), encode(value)))
        .collect::<Vec<_>>()
        .join("&");

    let separator = match url.find('?') {
        Some(at) if at + 1 == url.len() || url.ends_with('&') => "",
        Some(_) => "&",
        None => "?",
    };

    match fragment {
        Some(fragment) => format!("{url}{separator}{query}#{fragment}"),
        None => format!("{url}{separator}{query}"),
    }
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_are_appended() {
        assert_eq!(
            with_query("/thanks", &[("a", "1"), ("b", "x y")]),
            "/thanks?a=1&b=x%20y"
        );
        assert_eq!(
            with_query("/thanks?plan=pro", &[("a", "1")]),
            "/thanks?plan=pro&a=1"
        );
        assert_eq!(with_query("/thanks?", &[("a", "1")]), "/thanks?a=1");
    }

    #[test]
    fn queries_go_before_the_fragment() {
        assert_eq!(
            with_query("/billing#paid", &[("a", "1")]),
            "/billing?a=1#paid"
        );
        assert_eq!(
            with_query("https://example.com/billing?tab=plans#paid", &[("a", "1")]),
            "https://example.com/billing?tab=plans&a=1#paid"
        );
    }
}
