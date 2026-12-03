//! The entities Razorpay returns: orders, payments, refunds, customers, payment links, plans
//! and subscriptions.
//!
//! Amounts are in the currency's smallest unit, such as paise for `INR`, so ₹499.00 is `49900`.
//! Timestamps are Unix seconds. Every entity keeps the fields this crate doesn't model in
//! `extra`, so nothing Razorpay sends is lost.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// Up to 15 key-value pairs of your own, attached to an entity.
///
/// Razorpay sends empty notes as `[]` rather than `{}`, and may send numbers as values; both
/// read as strings here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Notes(pub BTreeMap<String, String>);

impl Notes {
    /// No notes.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether there are no notes.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for Notes {
    type Target = BTreeMap<String, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Notes {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<K: Into<String>, V: Into<String>> FromIterator<(K, V)> for Notes {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        Self(
            iter.into_iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
        )
    }
}

impl<'de> Deserialize<'de> for Notes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let notes = match Value::deserialize(deserializer)? {
            Value::Object(map) => map
                .into_iter()
                .map(|(key, value)| {
                    let value = match value {
                        Value::String(value) => value,
                        Value::Null => String::new(),
                        other => other.to_string(),
                    };

                    (key, value)
                })
                .collect(),
            _ => BTreeMap::new(),
        };

        Ok(Self(notes))
    }
}

/// A page of entities, as list endpoints return them.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Collection<T> {
    /// How many entities this page holds.
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: u64,
    /// The entities.
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<T>,
}

impl<T> IntoIterator for Collection<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

/// Filters and paging for list endpoints.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ListParams {
    /// Only entities created at or after this Unix timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<i64>,
    /// Only entities created at or before this Unix timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<i64>,
    /// How many entities to return, up to 100. Razorpay defaults to 10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// How many entities to skip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<u32>,
}

impl ListParams {
    /// No filters: Razorpay's first page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return up to `count` entities.
    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    /// Skip the first `skip` entities.
    pub fn skip(mut self, skip: u32) -> Self {
        self.skip = Some(skip);
        self
    }

    /// Only entities created between these Unix timestamps.
    pub fn between(mut self, from: i64, to: i64) -> Self {
        self.from = Some(from);
        self.to = Some(to);
        self
    }
}

macro_rules! status_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident => $value:literal,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$variant_meta])* #[serde(rename = $value)] $variant,)*
            /// A value this crate doesn't know yet, or one Razorpay left out.
            #[serde(other)]
            #[default]
            Unknown,
        }

        impl $name {
            /// The status as Razorpay spells it.
            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)*
                    Self::Unknown => "unknown",
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

status_enum! {
    /// Where an order is in its life.
    OrderStatus {
        /// Created, with no payment attempted yet.
        Created => "created",
        /// A payment was attempted but none has been captured.
        Attempted => "attempted",
        /// A payment was captured: the order is paid.
        Paid => "paid",
    }
}

status_enum! {
    /// Where a payment is in its life.
    PaymentStatus {
        /// Created, but the customer hasn't finished paying.
        Created => "created",
        /// The bank authorized the payment; capture it to settle the money.
        Authorized => "authorized",
        /// Captured: the money will be settled to you.
        Captured => "captured",
        /// Fully refunded.
        Refunded => "refunded",
        /// The payment failed.
        Failed => "failed",
    }
}

status_enum! {
    /// Where a refund is in its life.
    RefundStatus {
        /// Being processed.
        Pending => "pending",
        /// Refunded to the customer.
        Processed => "processed",
        /// The refund failed.
        Failed => "failed",
    }
}

status_enum! {
    /// How fast a refund is processed.
    RefundSpeed {
        /// Within 5-7 working days.
        Normal => "normal",
        /// Instantly where the payment method supports it, normally otherwise. Ask for this one.
        Optimum => "optimum",
        /// Processed instantly. Razorpay reports this in `speed_processed`.
        Instant => "instant",
    }
}

status_enum! {
    /// Where a payment link is in its life.
    PaymentLinkStatus {
        /// Created and waiting to be paid.
        Created => "created",
        /// Paid in part.
        PartiallyPaid => "partially_paid",
        /// Past its expiry without being paid in full.
        Expired => "expired",
        /// Cancelled.
        Cancelled => "cancelled",
        /// Paid in full.
        Paid => "paid",
    }
}

status_enum! {
    /// How often a plan bills.
    Period {
        /// Every `interval` days. Razorpay requires an interval of at least 7.
        Daily => "daily",
        /// Every `interval` weeks.
        Weekly => "weekly",
        /// Every `interval` months.
        Monthly => "monthly",
        /// Every `interval` years.
        Yearly => "yearly",
    }
}

status_enum! {
    /// Where a subscription is in its life.
    SubscriptionStatus {
        /// Created, waiting for the customer to authorize it.
        Created => "created",
        /// Authorized, waiting for its start date.
        Authenticated => "authenticated",
        /// Active and billing.
        Active => "active",
        /// A charge failed and Razorpay is retrying.
        Pending => "pending",
        /// Every retry failed: billing stopped.
        Halted => "halted",
        /// Cancelled.
        Cancelled => "cancelled",
        /// Every billing cycle completed.
        Completed => "completed",
        /// Expired before the customer authorized it.
        Expired => "expired",
        /// Paused.
        Paused => "paused",
    }
}

/// An order: the amount you expect the customer to pay, created before opening Checkout.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Order {
    /// The order's ID, such as `order_EKwxwAgItmmXdp`.
    pub id: String,
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// How much of the amount is paid.
    #[serde(default, deserialize_with = "null_as_default")]
    pub amount_paid: u64,
    /// How much of the amount is still due.
    #[serde(default, deserialize_with = "null_as_default")]
    pub amount_due: u64,
    /// The ISO currency code, such as `INR`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub currency: String,
    /// Your own reference for the order, such as an invoice number.
    #[serde(default)]
    pub receipt: Option<String>,
    /// The offer applied to the order.
    #[serde(default)]
    pub offer_id: Option<String>,
    /// The order's status.
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: OrderStatus,
    /// How many payments were attempted.
    #[serde(default, deserialize_with = "null_as_default")]
    pub attempts: u32,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the order was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Order {
    /// Whether the order is paid.
    pub fn is_paid(&self) -> bool {
        self.status == OrderStatus::Paid
    }
}

/// A payment.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Payment {
    /// The payment's ID, such as `pay_29QQoUBi66xm2f`.
    pub id: String,
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub currency: String,
    /// The payment's status.
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: PaymentStatus,
    /// The order the payment is for.
    #[serde(default)]
    pub order_id: Option<String>,
    /// The invoice the payment is for.
    #[serde(default)]
    pub invoice_id: Option<String>,
    /// Whether the card was issued outside India.
    #[serde(default, deserialize_with = "null_as_default")]
    pub international: bool,
    /// How the customer paid: `card`, `netbanking`, `wallet`, `emi`, `upi` and so on.
    #[serde(default)]
    pub method: Option<String>,
    /// How much was refunded.
    #[serde(default, deserialize_with = "null_as_default")]
    pub amount_refunded: u64,
    /// `partial` or `full` once refunded.
    #[serde(default)]
    pub refund_status: Option<String>,
    /// Whether the payment was captured.
    #[serde(default, deserialize_with = "null_as_default")]
    pub captured: bool,
    /// A description of the payment.
    #[serde(default)]
    pub description: Option<String>,
    /// The card's ID, for card payments.
    #[serde(default)]
    pub card_id: Option<String>,
    /// The bank code, for netbanking payments.
    #[serde(default)]
    pub bank: Option<String>,
    /// The wallet, for wallet payments.
    #[serde(default)]
    pub wallet: Option<String>,
    /// The UPI address, for UPI payments.
    #[serde(default)]
    pub vpa: Option<String>,
    /// The customer's email address.
    #[serde(default)]
    pub email: Option<String>,
    /// The customer's phone number.
    #[serde(default)]
    pub contact: Option<String>,
    /// The customer's ID.
    #[serde(default)]
    pub customer_id: Option<String>,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// Razorpay's fee, including tax.
    #[serde(default)]
    pub fee: Option<u64>,
    /// The tax on Razorpay's fee.
    #[serde(default)]
    pub tax: Option<u64>,
    /// Why the payment failed, such as `BAD_REQUEST_ERROR`.
    #[serde(default)]
    pub error_code: Option<String>,
    /// A description of the failure, suitable for the customer.
    #[serde(default)]
    pub error_description: Option<String>,
    /// A machine readable reason for the failure.
    #[serde(default)]
    pub error_reason: Option<String>,
    /// When the payment was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Payment {
    /// Whether the payment is captured.
    pub fn is_captured(&self) -> bool {
        self.status == PaymentStatus::Captured
    }

    /// How much can still be refunded.
    pub fn refundable_amount(&self) -> u64 {
        self.amount.saturating_sub(self.amount_refunded)
    }
}

/// A refund of all or part of a payment.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Refund {
    /// The refund's ID, such as `rfnd_FP8QHiV938haTz`.
    pub id: String,
    /// The amount refunded, in the currency's smallest unit.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub currency: String,
    /// The refunded payment.
    #[serde(default, deserialize_with = "null_as_default")]
    pub payment_id: String,
    /// Your reference for the refund.
    #[serde(default)]
    pub receipt: Option<String>,
    /// The refund's status.
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: RefundStatus,
    /// The speed you asked for.
    #[serde(default)]
    pub speed_requested: Option<RefundSpeed>,
    /// The speed Razorpay processed it at.
    #[serde(default)]
    pub speed_processed: Option<RefundSpeed>,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the refund was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A customer, for saved cards, subscriptions and prefilled Checkout details.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Customer {
    /// The customer's ID, such as `cust_1Aa00000000004`.
    pub id: String,
    /// The customer's name.
    #[serde(default)]
    pub name: Option<String>,
    /// The customer's email address.
    #[serde(default)]
    pub email: Option<String>,
    /// The customer's phone number.
    #[serde(default)]
    pub contact: Option<String>,
    /// The customer's GST number.
    #[serde(default)]
    pub gstin: Option<String>,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the customer was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A customer's details on a payment link.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct LinkCustomer {
    /// The customer's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The customer's email address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The customer's phone number, with the country code, such as `+919000090000`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
}

/// A hosted page the customer pays on, shared as a short URL.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PaymentLink {
    /// The link's ID, such as `plink_ExjpAUN3gVHrPJ`.
    pub id: String,
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// How much is paid.
    #[serde(default, deserialize_with = "null_as_default")]
    pub amount_paid: u64,
    /// The ISO currency code, such as `INR`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub currency: String,
    /// Whether the customer may pay in parts.
    #[serde(default, deserialize_with = "null_as_default")]
    pub accept_partial: bool,
    /// What the payment is for.
    #[serde(default)]
    pub description: Option<String>,
    /// Your reference for the link.
    #[serde(default)]
    pub reference_id: Option<String>,
    /// The URL to share with the customer.
    #[serde(default, deserialize_with = "null_as_default")]
    pub short_url: String,
    /// The link's status.
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: PaymentLinkStatus,
    /// The customer the link is for.
    #[serde(default)]
    pub customer: Option<LinkCustomer>,
    /// Whether the link opens UPI apps directly.
    #[serde(default, deserialize_with = "null_as_default")]
    pub upi_link: bool,
    /// When the link expires, if it does.
    #[serde(default)]
    pub expire_by: Option<i64>,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the link was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a plan charges for each billing cycle.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Item {
    /// The item's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The item's name.
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub currency: String,
    /// A description of the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A plan: what a subscription charges, and how often.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Plan {
    /// The plan's ID, such as `plan_00000000000001`.
    pub id: String,
    /// How often the plan bills.
    #[serde(default, deserialize_with = "null_as_default")]
    pub period: Period,
    /// How many periods make one billing cycle.
    #[serde(default, deserialize_with = "null_as_default")]
    pub interval: u32,
    /// What each cycle charges.
    #[serde(default, deserialize_with = "null_as_default")]
    pub item: Item,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the plan was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A subscription: a customer billed on a plan's schedule.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Subscription {
    /// The subscription's ID, such as `sub_00000000000001`.
    pub id: String,
    /// The plan it bills on.
    #[serde(default, deserialize_with = "null_as_default")]
    pub plan_id: String,
    /// The customer.
    #[serde(default)]
    pub customer_id: Option<String>,
    /// The subscription's status.
    #[serde(default, deserialize_with = "null_as_default")]
    pub status: SubscriptionStatus,
    /// How many of the plan's item each cycle charges for.
    #[serde(default = "one", deserialize_with = "null_as_one")]
    pub quantity: u32,
    /// How many cycles it bills for in total.
    #[serde(default, deserialize_with = "null_as_default")]
    pub total_count: u32,
    /// How many cycles were paid.
    #[serde(default, deserialize_with = "null_as_default")]
    pub paid_count: u32,
    /// How many cycles remain.
    #[serde(default)]
    pub remaining_count: Option<u32>,
    /// When the current cycle started.
    #[serde(default)]
    pub current_start: Option<i64>,
    /// When the current cycle ends.
    #[serde(default)]
    pub current_end: Option<i64>,
    /// When the next charge happens.
    #[serde(default)]
    pub charge_at: Option<i64>,
    /// When billing starts.
    #[serde(default)]
    pub start_at: Option<i64>,
    /// When billing ends.
    #[serde(default)]
    pub end_at: Option<i64>,
    /// When the subscription ended.
    #[serde(default)]
    pub ended_at: Option<i64>,
    /// The link the customer authorizes the subscription on.
    #[serde(default)]
    pub short_url: Option<String>,
    /// Whether a plan or quantity change is waiting for the end of the cycle.
    #[serde(default, deserialize_with = "null_as_default")]
    pub has_scheduled_changes: bool,
    /// Your notes.
    #[serde(default, deserialize_with = "null_as_default")]
    pub notes: Notes,
    /// When the subscription was created.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_at: i64,
    /// Fields this crate doesn't model.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Subscription {
    /// Whether the subscription is active and billing.
    pub fn is_active(&self) -> bool {
        self.status == SubscriptionStatus::Active
    }
}

fn one() -> u32 {
    1
}

fn null_as_one<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    Ok(Option::deserialize(deserializer)?.unwrap_or_else(one))
}

/// Razorpay sends `null` for some fields that have no value yet, which `default` alone refuses:
/// it only covers fields that are missing.
pub(crate) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_notes_arrive_as_an_array() {
        let order: Order = serde_json::from_value(json!({
            "id": "order_1", "amount": 100, "currency": "INR", "status": "created", "notes": [],
        }))
        .unwrap();

        assert!(order.notes.is_empty());
    }

    #[test]
    fn notes_with_numbers_read_as_strings() {
        let notes: Notes = serde_json::from_value(json!({ "user_id": 42, "plan": "pro" })).unwrap();

        assert_eq!(notes["user_id"], "42");
        assert_eq!(notes["plan"], "pro");
    }

    #[test]
    fn unknown_statuses_dont_fail() {
        let status: PaymentStatus = serde_json::from_value(json!("something_new")).unwrap();

        assert_eq!(status, PaymentStatus::Unknown);
    }

    #[test]
    fn unmodelled_fields_are_kept() {
        let payment: Payment = serde_json::from_value(json!({
            "id": "pay_1", "amount": 100, "currency": "INR", "status": "captured",
            "acquirer_data": { "rrn": "123" },
        }))
        .unwrap();

        assert_eq!(payment.extra["acquirer_data"]["rrn"], "123");
    }

    #[test]
    fn missing_values_may_be_null() {
        let order: Order = serde_json::from_value(json!({
            "id": "order_1", "amount": 1900, "amount_due": 1900, "amount_paid": null,
            "currency": "INR", "status": "created", "notes": [],
        }))
        .unwrap();

        assert_eq!(order.amount_paid, 0);
    }

    /// Read a `T` with only its required fields, write it back out to learn every field it has,
    /// then read it again with all the others `null`.
    fn read_with_nulls<T: serde::de::DeserializeOwned + Serialize>(required: Value) -> T {
        let entity: T = serde_json::from_value(required.clone()).unwrap();
        let mut fields = serde_json::to_value(entity).unwrap();

        for (name, value) in fields.as_object_mut().unwrap() {
            if required.get(name).is_none() {
                *value = Value::Null;
            }
        }

        serde_json::from_value(fields.clone())
            .unwrap_or_else(|error| panic!("{}: {error}\n{fields}", std::any::type_name::<T>()))
    }

    #[test]
    fn every_optional_field_of_every_entity_may_be_null() {
        let required = json!({ "id": "id_1", "amount": 100 });

        read_with_nulls::<Order>(required.clone());
        read_with_nulls::<Payment>(required.clone());
        read_with_nulls::<Refund>(required.clone());
        read_with_nulls::<PaymentLink>(required.clone());
        read_with_nulls::<Item>(json!({ "amount": 100 }));
        read_with_nulls::<Customer>(json!({ "id": "cust_1" }));
        read_with_nulls::<Plan>(json!({ "id": "plan_1" }));

        let subscription: Subscription = read_with_nulls(json!({ "id": "sub_1" }));
        assert_eq!(subscription.quantity, 1);

        let page: Collection<Order> = read_with_nulls(json!({}));
        assert!(page.items.is_empty());
    }
}
