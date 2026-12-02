//! The package's console commands.

use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::client::Razorpay;
use crate::models::ListParams;

/// Check that the Razorpay keys work and show how the package is set up.
#[command("razorpay:check")]
pub async fn check(console: &mut Console, razorpay: Inject<Razorpay>) -> laravel::Result<u8> {
    let config = razorpay.config();

    let Some(key_id) = config.key_id().filter(|_| config.is_configured()) else {
        console.error("Payments are off: set RAZORPAY_KEY_ID and RAZORPAY_KEY_SECRET.");

        return Ok(1);
    };

    let mode = if config.is_test_mode() {
        "test"
    } else {
        "live"
    };

    console.info(format!("Key ID: {key_id} ({mode} mode)"));

    match razorpay.orders().all(&ListParams::new().count(1)).await {
        Ok(_) => console.info("The API accepted the key."),
        Err(error) => {
            console.error(format!("The API refused the key: {error}"));

            return Ok(1);
        }
    }

    match config.webhook_secret() {
        Some(_) => console.info(format!("Webhooks: POST {}", config.webhook_path)),
        None => console.warn("Webhooks: off. Set RAZORPAY_WEBHOOK_SECRET to receive them."),
    }

    match config.callback_path() {
        Some(path) => console.info(format!("Checkout callback: POST {path}")),
        None => console.info("Checkout callback: off. Verify payments in your own handler."),
    }

    Ok(0)
}
