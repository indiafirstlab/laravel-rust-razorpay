//! Razorpay's HMAC-SHA256 signatures.
//!
//! Razorpay signs four things, each with HMAC-SHA256 as lowercase hex:
//!
//! | What | Signed message | Key |
//! | --- | --- | --- |
//! | A Checkout payment for an order | `{order_id}\|{payment_id}` | the key secret |
//! | A Checkout payment for a subscription | `{payment_id}\|{subscription_id}` | the key secret |
//! | A payment link's redirect | `{link_id}\|{reference_id}\|{status}\|{payment_id}` | the key secret |
//! | A webhook | the raw request body | the webhook secret |
//!
//! Every check compares in constant time.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::error::{RazorpayError, Result};

type HmacSha256 = Hmac<Sha256>;

/// Sign `message` with `secret`, as lowercase hex.
pub fn sign(message: impl AsRef<[u8]>, secret: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(message.as_ref());

    hex::encode(mac.finalize().into_bytes())
}

/// Check that `signature` is `message` signed with `secret`.
pub fn verify(message: impl AsRef<[u8]>, signature: &str, secret: &str) -> Result<()> {
    let expected = hex::decode(signature.trim()).map_err(|_| RazorpayError::InvalidSignature)?;

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(message.as_ref());

    mac.verify_slice(&expected)
        .map_err(|_| RazorpayError::InvalidSignature)
}

/// Check the `razorpay_signature` Checkout returns after paying for an order.
pub fn verify_payment(
    order_id: &str,
    payment_id: &str,
    signature: &str,
    key_secret: &str,
) -> Result<()> {
    verify(format!("{order_id}|{payment_id}"), signature, key_secret)
}

/// Check the `razorpay_signature` Checkout returns after paying for a subscription.
pub fn verify_subscription(
    subscription_id: &str,
    payment_id: &str,
    signature: &str,
    key_secret: &str,
) -> Result<()> {
    verify(
        format!("{payment_id}|{subscription_id}"),
        signature,
        key_secret,
    )
}

/// Check the `razorpay_signature` on a payment link's callback URL.
pub fn verify_payment_link(
    payment_link_id: &str,
    reference_id: &str,
    status: &str,
    payment_id: &str,
    signature: &str,
    key_secret: &str,
) -> Result<()> {
    verify(
        format!("{payment_link_id}|{reference_id}|{status}|{payment_id}"),
        signature,
        key_secret,
    )
}

/// Check a webhook's `X-Razorpay-Signature` against its raw body.
pub fn verify_webhook(body: impl AsRef<[u8]>, signature: &str, webhook_secret: &str) -> Result<()> {
    verify(body, signature, webhook_secret)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payment_signature_round_trips() {
        let signature = sign("order_1|pay_1", "secret");

        assert!(verify_payment("order_1", "pay_1", &signature, "secret").is_ok());
        assert!(verify_payment("order_1", "pay_2", &signature, "secret").is_err());
        assert!(verify_payment("order_1", "pay_1", &signature, "other").is_err());
    }

    #[test]
    fn subscriptions_sign_the_payment_first() {
        let signature = sign("pay_1|sub_1", "secret");

        assert!(verify_subscription("sub_1", "pay_1", &signature, "secret").is_ok());
    }

    #[test]
    fn signatures_that_arent_hex_are_invalid() {
        assert!(matches!(
            verify("message", "not hex", "secret"),
            Err(RazorpayError::InvalidSignature)
        ));
    }

    #[test]
    fn it_matches_a_known_hmac() {
        // HMAC-SHA256("key", "The quick brown fox jumps over the lazy dog")
        assert_eq!(
            sign("The quick brown fox jumps over the lazy dog", "key"),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }
}
