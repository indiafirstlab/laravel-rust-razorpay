//! The `RazorpayConfig` section, read from `RAZORPAY_*` environment variables.

use laravel::config::Section;
use laravel::time::ExactDuration;

/// Razorpay settings.
///
/// Every field reads an environment variable. Applications may change any field in
/// `with_config` through `config.section_mut::<RazorpayConfig>()`.
#[derive(Debug, Clone, Section)]
pub struct RazorpayConfig {
    /// The API key ID, such as `rzp_test_1DP5mmOlF5G5ag`. It's public: Checkout needs it in the
    /// browser.
    ///
    /// With no key ID and secret, the application still starts and payments are off: API calls
    /// and signature checks return [`RazorpayError::NotConfigured`].
    ///
    /// [`RazorpayError::NotConfigured`]: crate::RazorpayError::NotConfigured
    #[env("RAZORPAY_KEY_ID")]
    pub key_id: Option<String>,

    /// The API key secret. Never send it to the browser.
    #[env("RAZORPAY_KEY_SECRET")]
    pub key_secret: Option<String>,

    /// The secret you entered when creating the webhook in the Razorpay Dashboard. The webhook
    /// route is only registered when it's set.
    #[env("RAZORPAY_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,

    /// Where Razorpay posts webhooks. Outside the `web` and `api` groups, so no session, CSRF
    /// check or `/api` prefix applies: the signature authenticates the request instead.
    #[env("RAZORPAY_WEBHOOK_PATH", default = "/razorpay/webhook")]
    pub webhook_path: String,

    /// Whether to register the callback route. Turn it off for an application that verifies
    /// Checkout payments in a handler of its own.
    #[env("RAZORPAY_CALLBACK_ENABLED", default = true)]
    pub callback_enabled: bool,

    /// Where the checkout page posts the payment after the customer pays. A `web` route, so
    /// it's protected by CSRF and has the session.
    #[env("RAZORPAY_CALLBACK_PATH", default = "/razorpay/callback")]
    pub callback_path: String,

    /// Where the customer goes once the payment's signature checks out.
    #[env("RAZORPAY_SUCCESS_URL", default = "/")]
    pub success_url: String,

    /// Where the customer goes when the payment fails or its signature doesn't check out.
    #[env("RAZORPAY_FAILURE_URL", default = "/")]
    pub failure_url: String,

    /// The business name Checkout shows. Defaults to the application's name.
    #[env("RAZORPAY_CHECKOUT_NAME")]
    pub checkout_name: Option<String>,

    /// A logo URL for Checkout.
    #[env("RAZORPAY_CHECKOUT_IMAGE")]
    pub checkout_image: Option<String>,

    /// Checkout's theme color, such as `#3399cc`.
    #[env("RAZORPAY_CHECKOUT_COLOR")]
    pub checkout_color: Option<String>,

    /// The API's base URL. Change it only to point the client at a mock server.
    #[env("RAZORPAY_BASE_URL", default = "https://api.razorpay.com/v1")]
    pub base_url: String,

    /// How long to wait for the API before giving up.
    #[env("RAZORPAY_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
}

impl RazorpayConfig {
    /// The key ID, unless it's unset or blank.
    pub fn key_id(&self) -> Option<&str> {
        present(self.key_id.as_deref())
    }

    /// The key secret, unless it's unset or blank.
    pub fn key_secret(&self) -> Option<&str> {
        present(self.key_secret.as_deref())
    }

    /// The webhook secret, unless it's unset or blank.
    pub fn webhook_secret(&self) -> Option<&str> {
        present(self.webhook_secret.as_deref())
    }

    /// The callback route's path, unless the route is turned off.
    pub fn callback_path(&self) -> Option<&str> {
        present(Some(&self.callback_path)).filter(|_| self.callback_enabled)
    }

    /// Whether both the key ID and the key secret are set, so payments are on.
    pub fn is_configured(&self) -> bool {
        self.key_id().is_some() && self.key_secret().is_some()
    }

    /// Whether the key is a test-mode key.
    pub fn is_test_mode(&self) -> bool {
        self.key_id()
            .is_some_and(|key| key.starts_with("rzp_test_"))
    }
}

fn present(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
