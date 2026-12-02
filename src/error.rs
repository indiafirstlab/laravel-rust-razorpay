//! Errors returned by the Razorpay client and signature checks.

use laravel::errors::Status;
use laravel::http::client;
use serde::Deserialize;

/// Something went wrong talking to Razorpay or checking a signature.
///
/// Returned from a handler with `?`, each variant responds with a sensible status: a bad
/// signature is the caller's fault (`400`), while Razorpay rejecting a request or being
/// unreachable is an upstream failure (`502`, `503`).
#[derive(Debug, thiserror::Error, Status)]
pub enum RazorpayError {
    /// Razorpay answered with an error, such as `BAD_REQUEST_ERROR`.
    #[error("Razorpay returned {} {}: {}", .0.status, .0.code, .0.description)]
    #[status(502)]
    Api(Box<ApiError>),

    /// The request never got an answer: Razorpay was unreachable or timed out.
    #[error("couldn't reach Razorpay: {0}")]
    #[status(503)]
    Connection(#[source] Box<client::Error>),

    /// Razorpay's answer wasn't the JSON the client expected.
    #[error("couldn't read Razorpay's response: {0}")]
    #[status(502)]
    Decode(#[source] Box<client::Error>),

    /// A payment, subscription, payment link or webhook signature didn't match.
    #[error("the Razorpay signature is invalid")]
    #[status(400)]
    InvalidSignature,

    /// The key ID or key secret isn't set, so payments are off.
    #[error("Razorpay isn't configured: set RAZORPAY_KEY_ID and RAZORPAY_KEY_SECRET")]
    #[status(503)]
    NotConfigured,

    /// A verified webhook's entity couldn't be read, such as a payment missing a required field.
    ///
    /// The webhook route responds `500` with it, so Razorpay retries the delivery, and Laravel
    /// reports it, so it shows up in your logs.
    #[error("the `{entity}` in Razorpay's `{event}` webhook couldn't be read: {reason}")]
    UnreadableWebhook {
        /// The webhook's event, such as `order.paid`.
        event: String,
        /// The entity, such as `payment`.
        entity: String,
        /// What was wrong with it.
        reason: String,
    },

    /// A signature check needs a secret that isn't configured.
    #[error("set {0} to verify Razorpay signatures")]
    MissingSecret(&'static str),
}

/// The error Razorpay answered with.
#[derive(Debug, Clone)]
pub struct ApiError {
    /// The HTTP status Razorpay responded with.
    pub status: u16,
    /// Razorpay's error code, such as `BAD_REQUEST_ERROR` or `GATEWAY_ERROR`.
    pub code: String,
    /// A human readable description of the problem.
    pub description: String,
    /// The request field at fault, if any.
    pub field: Option<String>,
    /// Where the error came from, such as `business` or `customer`.
    pub source: Option<String>,
    /// The failed step, such as `payment_authorization`.
    pub step: Option<String>,
    /// A machine readable reason, such as `input_validation_failed`.
    pub reason: Option<String>,
}

impl RazorpayError {
    /// The error Razorpay answered with, if it answered with one.
    pub fn api(&self) -> Option<&ApiError> {
        match self {
            Self::Api(error) => Some(error),
            _ => None,
        }
    }

    /// Razorpay's error code, when Razorpay answered with an error.
    pub fn code(&self) -> Option<&str> {
        self.api().map(|error| error.code.as_str())
    }

    /// Whether Razorpay rejected the request as invalid (a `4xx` answer).
    pub fn is_client_error(&self) -> bool {
        self.api()
            .is_some_and(|error| (400..500).contains(&error.status))
    }

    /// Build an error from a non-2xx response, reading Razorpay's `{"error": {..}}` body.
    pub(crate) fn from_response(response: &client::Response) -> Self {
        #[derive(Deserialize)]
        struct Body {
            error: Detail,
        }

        #[derive(Deserialize)]
        struct Detail {
            code: Option<String>,
            description: Option<String>,
            field: Option<String>,
            source: Option<String>,
            step: Option<String>,
            reason: Option<String>,
        }

        // Razorpay fills fields that don't apply with "NA".
        fn known(value: Option<String>) -> Option<String> {
            value.filter(|value| value != "NA")
        }

        let status = response.status().as_u16();

        let error = match response.json::<Body>() {
            Ok(Body { error }) => ApiError {
                status,
                code: error.code.unwrap_or_else(|| "UNKNOWN_ERROR".to_owned()),
                description: error.description.unwrap_or_default(),
                field: known(error.field),
                source: known(error.source),
                step: known(error.step),
                reason: known(error.reason),
            },
            Err(_) => ApiError {
                status,
                code: "UNKNOWN_ERROR".to_owned(),
                description: response.text().chars().take(500).collect(),
                field: None,
                source: None,
                step: None,
                reason: None,
            },
        };

        Self::Api(Box::new(error))
    }
}

/// A `Result` whose error is a [`RazorpayError`].
pub type Result<T, E = RazorpayError> = std::result::Result<T, E>;
