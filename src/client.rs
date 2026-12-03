//! The `Razorpay` service: an authenticated client for Razorpay's REST API.

use laravel::http::client::{Client, PendingRequest};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::checkout::Checkout;
use crate::config::RazorpayConfig;
use crate::error::{RazorpayError, Result};
use crate::models::{
    Collection, Customer, ListParams, Notes, Order, Payment, PaymentLink, Plan, Refund,
    Subscription,
};
use crate::params::{
    CreateCustomer, CreateOrder, CreatePaymentLink, CreatePlan, CreateRefund, CreateSubscription,
    EditCustomer, UpdatePaymentLink, UpdateSubscription,
};
use crate::signature;

/// Razorpay's API, authenticated with your key.
///
/// The provider registers it as a singleton, so inject it with `Inject<Razorpay>`:
///
/// ```no_run
/// use laravel::prelude::*;
/// use razorpay::{CreateOrder, Razorpay};
///
/// pub async fn store(razorpay: Inject<Razorpay>) -> laravel::Result<Json<razorpay::Order>> {
///     let order = razorpay.orders().create(CreateOrder::inr(49900).receipt("rcpt_1")).await?;
///
///     Ok(Json(order))
/// }
/// ```
///
/// Requests go through Laravel's HTTP client, so `laravel::http::client::fake()` intercepts them
/// in tests.
#[derive(Clone)]
pub struct Razorpay {
    http: Client,
    config: RazorpayConfig,
}

impl Razorpay {
    /// A client for the keys and settings in `config`.
    pub fn new(config: RazorpayConfig) -> Self {
        let http = Client::new()
            .timeout(config.timeout)
            .user_agent(concat!("laravel-rust-razorpay/", env!("CARGO_PKG_VERSION")));

        Self { http, config }
    }

    /// The settings this client uses.
    pub fn config(&self) -> &RazorpayConfig {
        &self.config
    }

    /// The public key ID, for Checkout, when it's set.
    pub fn key_id(&self) -> Option<&str> {
        self.config.key_id()
    }

    /// Whether the key ID and secret are set. When they aren't, API calls and signature checks
    /// return [`RazorpayError::NotConfigured`], so an application can treat payments as off:
    ///
    /// ```no_run
    /// # fn example(razorpay: &razorpay::Razorpay) {
    /// if !razorpay.is_configured() {
    ///     // Hide the "Upgrade" button...
    /// }
    /// # }
    /// ```
    pub fn is_configured(&self) -> bool {
        self.config.is_configured()
    }

    fn key_secret(&self) -> Result<&str> {
        self.config.key_secret().ok_or(RazorpayError::NotConfigured)
    }

    /// A request template with the base URL and your key's credentials, for endpoints this crate
    /// doesn't wrap. Send it with [`send`](Self::send):
    ///
    /// ```no_run
    /// # async fn example(razorpay: &razorpay::Razorpay) -> razorpay::Result<()> {
    /// let settlements: serde_json::Value = razorpay.send(razorpay.request().get("/settlements")).await?;
    /// # Ok(()) }
    /// ```
    pub fn request(&self) -> PendingRequest {
        self.http
            .base_url(self.config.base_url.trim_end_matches('/'))
            .basic_auth(
                self.config.key_id().unwrap_or_default(),
                self.config.key_secret().unwrap_or_default(),
            )
            .accept_json()
    }

    /// Send a request and read the JSON reply, turning Razorpay's errors into [`RazorpayError`].
    ///
    /// Returns [`RazorpayError::NotConfigured`] without sending anything when the keys aren't set.
    pub async fn send<T: DeserializeOwned>(&self, request: PendingRequest) -> Result<T> {
        if !self.is_configured() {
            return Err(RazorpayError::NotConfigured);
        }

        let response = request
            .send()
            .await
            .map_err(|error| RazorpayError::Connection(Box::new(error)))?;

        if !response.successful() {
            return Err(RazorpayError::from_response(&response));
        }

        response
            .json()
            .map_err(|error| RazorpayError::Decode(Box::new(error)))
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, id: &str) -> Result<T> {
        self.send(self.request().get(path).url_parameters([("id", id)]))
            .await
    }

    async fn list<T: DeserializeOwned>(&self, path: &str, params: &ListParams) -> Result<T> {
        self.send(self.request().get(path).query(params)).await
    }

    async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        id: &str,
        body: impl Serialize,
    ) -> Result<T> {
        self.send(
            self.request()
                .post(path)
                .url_parameters([("id", id)])
                .json(body),
        )
        .await
    }

    async fn patch<T: DeserializeOwned>(
        &self,
        path: &str,
        id: &str,
        body: impl Serialize,
    ) -> Result<T> {
        self.send(
            self.request()
                .patch(path)
                .url_parameters([("id", id)])
                .json(body),
        )
        .await
    }

    /// Orders.
    pub fn orders(&self) -> Orders<'_> {
        Orders(self)
    }

    /// Payments.
    pub fn payments(&self) -> Payments<'_> {
        Payments(self)
    }

    /// Refunds.
    pub fn refunds(&self) -> Refunds<'_> {
        Refunds(self)
    }

    /// Customers.
    pub fn customers(&self) -> Customers<'_> {
        Customers(self)
    }

    /// Payment links.
    pub fn payment_links(&self) -> PaymentLinks<'_> {
        PaymentLinks(self)
    }

    /// Plans.
    pub fn plans(&self) -> Plans<'_> {
        Plans(self)
    }

    /// Subscriptions.
    pub fn subscriptions(&self) -> Subscriptions<'_> {
        Subscriptions(self)
    }

    /// A Checkout page for paying `order`.
    pub fn checkout(&self, order: &Order) -> Checkout {
        Checkout::for_order(&self.config, order)
    }

    /// A Checkout page for authorizing `subscription`.
    pub fn checkout_subscription(&self, subscription: &Subscription) -> Checkout {
        Checkout::for_subscription(&self.config, subscription)
    }

    /// Check the signature Checkout returns after paying for an order.
    pub fn verify_payment(&self, order_id: &str, payment_id: &str, signature: &str) -> Result<()> {
        signature::verify_payment(order_id, payment_id, signature, self.key_secret()?)
    }

    /// Check the signature Checkout returns after paying for a subscription.
    pub fn verify_subscription(
        &self,
        subscription_id: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<()> {
        signature::verify_subscription(subscription_id, payment_id, signature, self.key_secret()?)
    }

    /// Check the signature on a payment link's callback URL, from its `razorpay_payment_link_id`,
    /// `razorpay_payment_link_reference_id`, `razorpay_payment_link_status`,
    /// `razorpay_payment_id` and `razorpay_signature` query parameters.
    pub fn verify_payment_link(
        &self,
        payment_link_id: &str,
        reference_id: &str,
        status: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<()> {
        signature::verify_payment_link(
            payment_link_id,
            reference_id,
            status,
            payment_id,
            signature,
            self.key_secret()?,
        )
    }

    /// Check a webhook's `X-Razorpay-Signature` against its raw body.
    pub fn verify_webhook(&self, body: impl AsRef<[u8]>, signature: &str) -> Result<()> {
        let secret = self
            .config
            .webhook_secret()
            .ok_or(RazorpayError::MissingSecret("RAZORPAY_WEBHOOK_SECRET"))?;

        signature::verify_webhook(body, signature, secret)
    }
}

/// `razorpay.orders()`: create an order before opening Checkout.
pub struct Orders<'a>(&'a Razorpay);

impl Orders<'_> {
    /// Create an order.
    pub async fn create(&self, order: CreateOrder) -> Result<Order> {
        self.0
            .send(self.0.request().post("/orders").json(order))
            .await
    }

    /// Fetch an order.
    pub async fn fetch(&self, id: &str) -> Result<Order> {
        self.0.get("/orders/{id}", id).await
    }

    /// List orders, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Order>> {
        self.0.list("/orders", params).await
    }

    /// The payments made towards an order.
    pub async fn payments(&self, id: &str) -> Result<Collection<Payment>> {
        self.0.get("/orders/{id}/payments", id).await
    }

    /// Replace an order's notes.
    pub async fn update_notes(&self, id: &str, notes: Notes) -> Result<Order> {
        self.0
            .patch("/orders/{id}", id, json!({ "notes": notes }))
            .await
    }
}

/// `razorpay.payments()`: fetch, capture and refund payments.
pub struct Payments<'a>(&'a Razorpay);

impl Payments<'_> {
    /// Fetch a payment.
    pub async fn fetch(&self, id: &str) -> Result<Payment> {
        self.0.get("/payments/{id}", id).await
    }

    /// List payments, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Payment>> {
        self.0.list("/payments", params).await
    }

    /// Capture an authorized payment. `amount` must equal the authorized amount.
    ///
    /// Payments for orders are captured automatically when your account's capture setting says
    /// so; capture by hand only when it doesn't.
    pub async fn capture(&self, id: &str, amount: u64, currency: &str) -> Result<Payment> {
        self.0
            .post(
                "/payments/{id}/capture",
                id,
                json!({ "amount": amount, "currency": currency }),
            )
            .await
    }

    /// Refund all or part of a captured payment.
    pub async fn refund(&self, id: &str, refund: CreateRefund) -> Result<Refund> {
        self.0.post("/payments/{id}/refund", id, refund).await
    }

    /// The refunds of a payment.
    pub async fn refunds(&self, id: &str) -> Result<Collection<Refund>> {
        self.0.get("/payments/{id}/refunds", id).await
    }

    /// Replace a payment's notes.
    pub async fn update_notes(&self, id: &str, notes: Notes) -> Result<Payment> {
        self.0
            .patch("/payments/{id}", id, json!({ "notes": notes }))
            .await
    }
}

/// `razorpay.refunds()`: look up refunds. Create one with `razorpay.payments().refund(..)`.
pub struct Refunds<'a>(&'a Razorpay);

impl Refunds<'_> {
    /// Fetch a refund.
    pub async fn fetch(&self, id: &str) -> Result<Refund> {
        self.0.get("/refunds/{id}", id).await
    }

    /// List refunds, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Refund>> {
        self.0.list("/refunds", params).await
    }

    /// Replace a refund's notes.
    pub async fn update_notes(&self, id: &str, notes: Notes) -> Result<Refund> {
        self.0
            .patch("/refunds/{id}", id, json!({ "notes": notes }))
            .await
    }
}

/// `razorpay.customers()`.
pub struct Customers<'a>(&'a Razorpay);

impl Customers<'_> {
    /// Create a customer.
    pub async fn create(&self, customer: CreateCustomer) -> Result<Customer> {
        self.0
            .send(self.0.request().post("/customers").json(customer))
            .await
    }

    /// Fetch a customer.
    pub async fn fetch(&self, id: &str) -> Result<Customer> {
        self.0.get("/customers/{id}", id).await
    }

    /// List customers, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Customer>> {
        self.0.list("/customers", params).await
    }

    /// Change a customer's details.
    pub async fn edit(&self, id: &str, changes: EditCustomer) -> Result<Customer> {
        self.0
            .send(
                self.0
                    .request()
                    .put("/customers/{id}")
                    .url_parameters([("id", id)])
                    .json(changes),
            )
            .await
    }
}

/// `razorpay.payment_links()`.
pub struct PaymentLinks<'a>(&'a Razorpay);

/// How to send a payment link to its customer again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyBy {
    /// By SMS.
    Sms,
    /// By email.
    Email,
}

impl PaymentLinks<'_> {
    /// Create a payment link.
    pub async fn create(&self, link: CreatePaymentLink) -> Result<PaymentLink> {
        self.0
            .send(self.0.request().post("/payment_links").json(link))
            .await
    }

    /// Fetch a payment link.
    pub async fn fetch(&self, id: &str) -> Result<PaymentLink> {
        self.0.get("/payment_links/{id}", id).await
    }

    /// List payment links, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Vec<PaymentLink>> {
        #[derive(serde::Deserialize)]
        struct Page {
            #[serde(default, deserialize_with = "crate::models::null_as_default")]
            payment_links: Vec<PaymentLink>,
        }

        let page: Page = self.0.list("/payment_links", params).await?;

        Ok(page.payment_links)
    }

    /// Change a payment link.
    pub async fn update(&self, id: &str, changes: UpdatePaymentLink) -> Result<PaymentLink> {
        self.0.patch("/payment_links/{id}", id, changes).await
    }

    /// Cancel a payment link.
    pub async fn cancel(&self, id: &str) -> Result<PaymentLink> {
        self.0
            .post("/payment_links/{id}/cancel", id, json!({}))
            .await
    }

    /// Send a payment link to its customer again.
    pub async fn notify(&self, id: &str, by: NotifyBy) -> Result<()> {
        let medium = match by {
            NotifyBy::Sms => "sms",
            NotifyBy::Email => "email",
        };

        let _: serde_json::Value = self
            .0
            .send(
                self.0
                    .request()
                    .post("/payment_links/{id}/notify_by/{medium}")
                    .url_parameters([("id", id), ("medium", medium)]),
            )
            .await?;

        Ok(())
    }
}

/// `razorpay.plans()`.
pub struct Plans<'a>(&'a Razorpay);

impl Plans<'_> {
    /// Create a plan.
    pub async fn create(&self, plan: CreatePlan) -> Result<Plan> {
        self.0
            .send(self.0.request().post("/plans").json(plan))
            .await
    }

    /// Fetch a plan.
    pub async fn fetch(&self, id: &str) -> Result<Plan> {
        self.0.get("/plans/{id}", id).await
    }

    /// List plans, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Plan>> {
        self.0.list("/plans", params).await
    }
}

/// `razorpay.subscriptions()`.
pub struct Subscriptions<'a>(&'a Razorpay);

impl Subscriptions<'_> {
    /// Create a subscription. Send the customer to its `short_url`, or open Checkout with
    /// `razorpay.checkout_subscription(..)`, to authorize it.
    pub async fn create(&self, subscription: CreateSubscription) -> Result<Subscription> {
        self.0
            .send(self.0.request().post("/subscriptions").json(subscription))
            .await
    }

    /// Fetch a subscription.
    pub async fn fetch(&self, id: &str) -> Result<Subscription> {
        self.0.get("/subscriptions/{id}", id).await
    }

    /// List subscriptions, newest first.
    pub async fn all(&self, params: &ListParams) -> Result<Collection<Subscription>> {
        self.0.list("/subscriptions", params).await
    }

    /// Change a subscription's plan, quantity or schedule.
    pub async fn update(&self, id: &str, changes: UpdateSubscription) -> Result<Subscription> {
        self.0.patch("/subscriptions/{id}", id, changes).await
    }

    /// Cancel a subscription, now or when the current cycle ends.
    pub async fn cancel(&self, id: &str, at_cycle_end: bool) -> Result<Subscription> {
        self.0
            .post(
                "/subscriptions/{id}/cancel",
                id,
                json!({ "cancel_at_cycle_end": u8::from(at_cycle_end) }),
            )
            .await
    }

    /// Pause an active subscription now.
    pub async fn pause(&self, id: &str) -> Result<Subscription> {
        self.0
            .post(
                "/subscriptions/{id}/pause",
                id,
                json!({ "pause_at": "now" }),
            )
            .await
    }

    /// Resume a paused subscription now.
    pub async fn resume(&self, id: &str) -> Result<Subscription> {
        self.0
            .post(
                "/subscriptions/{id}/resume",
                id,
                json!({ "resume_at": "now" }),
            )
            .await
    }
}
