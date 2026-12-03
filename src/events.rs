//! The events this package dispatches.
//!
//! Every verified webhook dispatches [`WebhookReceived`] and, for the events below, a typed event
//! too. Listen to them like any event:
//!
//! ```no_run
//! use laravel::event::{Event, listener};
//! use razorpay::events::OrderPaid;
//!
//! #[listener]
//! pub async fn fulfil_order(event: Event<OrderPaid>) -> laravel::Result<()> {
//!     // Mark `event.order.receipt` as paid...
//!     Ok(())
//! }
//! ```
//!
//! Razorpay retries a webhook until it gets a `2xx`, and may deliver one more than once, so make
//! listeners idempotent: [`WebhookReceived::event_id`] (and `event_id` on each typed event)
//! identifies the delivery.

use laravel::event::Event;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::RazorpayError;
use crate::models::{Order, Payment, PaymentLink, Refund, Subscription};

/// A webhook's body.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WebhookPayload {
    /// The event, such as `payment.captured`.
    pub event: String,
    /// Your Razorpay account's ID.
    #[serde(default)]
    pub account_id: Option<String>,
    /// The entities in `payload`, such as `["payment"]`.
    #[serde(default, deserialize_with = "crate::models::null_as_default")]
    pub contains: Vec<String>,
    /// The entities, as `{"payment": {"entity": {..}}, ..}`.
    #[serde(default, deserialize_with = "crate::models::null_as_default")]
    pub payload: Value,
    /// When the event happened.
    #[serde(default, deserialize_with = "crate::models::null_as_default")]
    pub created_at: i64,
}

impl WebhookPayload {
    /// Read the entity named `name` from the payload, such as `"payment"`. `None` when it's
    /// missing or doesn't fit `T`; [`read_entity`](Self::read_entity) says why.
    pub fn entity<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.read_entity(name).ok()
    }

    /// Read the entity named `name` from the payload, or say why it can't be read.
    pub fn read_entity<T: DeserializeOwned>(&self, name: &str) -> Result<T, RazorpayError> {
        let unreadable = |reason: String| RazorpayError::UnreadableWebhook {
            event: self.event.clone(),
            entity: name.to_owned(),
            reason,
        };

        let entity = self
            .payload
            .get(name)
            .and_then(|entity| entity.get("entity"))
            .ok_or_else(|| unreadable("it's missing from the payload".to_owned()))?;

        serde_json::from_value(entity.clone()).map_err(|error| unreadable(error.to_string()))
    }

    /// The payment in the payload.
    pub fn payment(&self) -> Option<Payment> {
        self.entity("payment")
    }

    /// The order in the payload.
    pub fn order(&self) -> Option<Order> {
        self.entity("order")
    }

    /// The refund in the payload.
    pub fn refund(&self) -> Option<Refund> {
        self.entity("refund")
    }

    /// The payment link in the payload.
    pub fn payment_link(&self) -> Option<PaymentLink> {
        self.entity("payment_link")
    }

    /// The subscription in the payload.
    pub fn subscription(&self) -> Option<Subscription> {
        self.entity("subscription")
    }
}

/// Every verified webhook, whatever its event.
#[derive(Debug, Clone, Event)]
pub struct WebhookReceived {
    /// The delivery's `X-Razorpay-Event-Id`, the same on every retry of it.
    pub event_id: Option<String>,
    /// The webhook's body.
    pub webhook: WebhookPayload,
}

/// The customer paid through Checkout, and the payment's signature checked out.
///
/// Dispatched by the callback route the checkout page posts to. The webhook for the same payment
/// arrives separately, and may arrive first.
#[derive(Debug, Clone, Event)]
pub struct PaymentVerified {
    /// The payment.
    pub payment_id: String,
    /// The order it paid for, for an order checkout.
    pub order_id: Option<String>,
    /// The subscription it authorized, for a subscription checkout.
    pub subscription_id: Option<String>,
}

macro_rules! webhook_events {
    ($(
        $(#[$meta:meta])*
        $event:literal => $name:ident { $($field:ident: $type:ty),* $(,)? }
    )*) => {
        $(
            $(#[$meta])*
            #[derive(Debug, Clone, Event)]
            pub struct $name {
                /// The delivery's `X-Razorpay-Event-Id`, the same on every retry of it.
                pub event_id: Option<String>,
                $(
                    #[doc = concat!("The `", stringify!($field), "` in the webhook.")]
                    pub $field: $type,
                )*
                /// The whole webhook body, for anything else it holds.
                pub webhook: WebhookPayload,
            }
        )*

        /// The webhook events that have a typed event of their own.
        pub const TYPED_EVENTS: &[&str] = &[$($event),*];

        /// The typed event a webhook dispatches.
        pub(crate) enum TypedEvent {
            $($name($name),)*
        }

        impl TypedEvent {
            /// Dispatch the event to its listeners.
            pub(crate) async fn dispatch(self) -> laravel::Result<()> {
                match self {
                    $(Self::$name(event) => event.dispatch().await,)*
                }
            }
        }

        /// Read the typed event for `webhook`.
        ///
        /// Returns `Ok(None)` for an event with no typed event of its own, and an error when one of
        /// its entities can't be read, so the delivery fails and Razorpay retries it.
        pub(crate) fn parse_typed(
            event_id: Option<String>,
            webhook: &WebhookPayload,
        ) -> Result<Option<TypedEvent>, RazorpayError> {
            match webhook.event.as_str() {
                $(
                    $event => {
                        $(let $field = webhook.read_entity::<$type>(stringify!($field))?;)*

                        Ok(Some(TypedEvent::$name($name {
                            event_id,
                            $($field,)*
                            webhook: webhook.clone(),
                        })))
                    }
                )*
                _ => Ok(None),
            }
        }
    };
}

webhook_events! {
    /// `payment.authorized`: the bank authorized a payment. Capture it if your account doesn't
    /// capture automatically.
    "payment.authorized" => PaymentAuthorized { payment: Payment }

    /// `payment.captured`: a payment was captured and will be settled to you.
    "payment.captured" => PaymentCaptured { payment: Payment }

    /// `payment.failed`: a payment attempt failed. The customer may try again.
    "payment.failed" => PaymentFailed { payment: Payment }

    /// `order.paid`: an order is paid. The usual event to fulfil an order on.
    "order.paid" => OrderPaid { order: Order, payment: Payment }

    /// `refund.created`: a refund was started.
    "refund.created" => RefundCreated { refund: Refund }

    /// `refund.processed`: a refund reached the customer.
    "refund.processed" => RefundProcessed { refund: Refund }

    /// `refund.failed`: a refund failed.
    "refund.failed" => RefundFailed { refund: Refund }

    /// `payment_link.paid`: a payment link is paid in full.
    "payment_link.paid" => PaymentLinkPaid { payment_link: PaymentLink, payment: Payment }

    /// `payment_link.partially_paid`: part of a payment link is paid.
    "payment_link.partially_paid" => PaymentLinkPartiallyPaid { payment_link: PaymentLink, payment: Payment }

    /// `payment_link.expired`: a payment link expired unpaid.
    "payment_link.expired" => PaymentLinkExpired { payment_link: PaymentLink }

    /// `payment_link.cancelled`: a payment link was cancelled.
    "payment_link.cancelled" => PaymentLinkCancelled { payment_link: PaymentLink }

    /// `subscription.authenticated`: the customer authorized a subscription.
    "subscription.authenticated" => SubscriptionAuthenticated { subscription: Subscription }

    /// `subscription.activated`: a subscription started billing.
    "subscription.activated" => SubscriptionActivated { subscription: Subscription }

    /// `subscription.charged`: a billing cycle was charged. The usual event to extend access on.
    "subscription.charged" => SubscriptionCharged { subscription: Subscription, payment: Payment }

    /// `subscription.pending`: a charge failed and Razorpay is retrying.
    "subscription.pending" => SubscriptionPending { subscription: Subscription }

    /// `subscription.halted`: every retry failed and billing stopped.
    "subscription.halted" => SubscriptionHalted { subscription: Subscription }

    /// `subscription.paused`: a subscription was paused.
    "subscription.paused" => SubscriptionPaused { subscription: Subscription }

    /// `subscription.resumed`: a subscription was resumed.
    "subscription.resumed" => SubscriptionResumed { subscription: Subscription }

    /// `subscription.cancelled`: a subscription was cancelled.
    "subscription.cancelled" => SubscriptionCancelled { subscription: Subscription }

    /// `subscription.completed`: every billing cycle completed.
    "subscription.completed" => SubscriptionCompleted { subscription: Subscription }

    /// `subscription.updated`: a subscription's plan or quantity changed.
    "subscription.updated" => SubscriptionUpdated { subscription: Subscription }
}
