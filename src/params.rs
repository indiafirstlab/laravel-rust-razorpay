//! What you send to create or change entities.
//!
//! Each type has a constructor taking the required fields and builder methods for the rest.
//! Every field is public too, so you may build one with struct syntax and `..Default::default()`.

use serde::Serialize;

use crate::models::{LinkCustomer, Notes, Period, RefundSpeed};

fn notes_are_empty(notes: &Notes) -> bool {
    notes.is_empty()
}

macro_rules! with_notes {
    ($type:ty) => {
        impl $type {
            /// Attach a note.
            pub fn note(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
                self.notes.insert(key.into(), value.into());
                self
            }
        }
    };
}

/// A new order.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateOrder {
    /// The amount, in the currency's smallest unit: `49900` is ₹499.00.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    pub currency: String,
    /// Your own reference, such as an invoice number, up to 40 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    /// Whether the customer may pay in parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial_payment: Option<bool>,
    /// The smallest first part, when partial payments are allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_payment_min_amount: Option<u64>,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreateOrder {
    /// An order for `amount` in the currency's smallest unit.
    pub fn new(amount: u64, currency: impl Into<String>) -> Self {
        Self {
            amount,
            currency: currency.into(),
            ..Self::default()
        }
    }

    /// An order for `amount` paise.
    pub fn inr(amount: u64) -> Self {
        Self::new(amount, "INR")
    }

    /// Set your own reference for the order.
    pub fn receipt(mut self, receipt: impl Into<String>) -> Self {
        self.receipt = Some(receipt.into());
        self
    }

    /// Let the customer pay in parts, the first at least `first_payment_min_amount`.
    pub fn partial_payment(mut self, first_payment_min_amount: u64) -> Self {
        self.partial_payment = Some(true);
        self.first_payment_min_amount = Some(first_payment_min_amount);
        self
    }
}

with_notes!(CreateOrder);

/// A refund.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateRefund {
    /// How much to refund. Leave it unset to refund what remains of the payment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<u64>,
    /// How fast to refund.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<RefundSpeed>,
    /// Your own reference for the refund.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreateRefund {
    /// Refund what remains of the payment.
    pub fn full() -> Self {
        Self::default()
    }

    /// Refund `amount` of the payment.
    pub fn partial(amount: u64) -> Self {
        Self {
            amount: Some(amount),
            ..Self::default()
        }
    }

    /// Refund instantly where the payment method supports it.
    pub fn instant(mut self) -> Self {
        self.speed = Some(RefundSpeed::Optimum);
        self
    }

    /// Set your own reference for the refund.
    pub fn receipt(mut self, receipt: impl Into<String>) -> Self {
        self.receipt = Some(receipt.into());
        self
    }
}

with_notes!(CreateRefund);

/// A new customer.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateCustomer {
    /// The customer's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The customer's email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The customer's phone number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    /// The customer's GST number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gstin: Option<String>,
    /// `"0"` returns an existing customer with the same details instead of failing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_existing: Option<&'static str>,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreateCustomer {
    /// A customer with a name, email address and phone number.
    pub fn new(
        name: impl Into<String>,
        email: impl Into<String>,
        contact: impl Into<String>,
    ) -> Self {
        Self {
            name: Some(name.into()),
            email: Some(email.into()),
            contact: Some(contact.into()),
            ..Self::default()
        }
    }

    /// Return the existing customer with the same details rather than failing.
    pub fn or_existing(mut self) -> Self {
        self.fail_existing = Some("0");
        self
    }

    /// Set the customer's GST number.
    pub fn gstin(mut self, gstin: impl Into<String>) -> Self {
        self.gstin = Some(gstin.into());
        self
    }
}

with_notes!(CreateCustomer);

/// Changes to a customer.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EditCustomer {
    /// The new name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The new email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The new phone number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
}

/// Who Razorpay notifies about a payment link.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Notify {
    /// Send the link by SMS.
    pub sms: bool,
    /// Send the link by email.
    pub email: bool,
}

/// A new payment link.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreatePaymentLink {
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    pub currency: String,
    /// Whether the customer may pay in parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_partial: Option<bool>,
    /// The smallest first part, when partial payments are allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_min_partial_amount: Option<u64>,
    /// What the payment is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Your unique reference for the link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
    /// The customer the link is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer: Option<LinkCustomer>,
    /// Who Razorpay sends the link to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notify: Option<Notify>,
    /// Whether Razorpay sends reminders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder_enable: Option<bool>,
    /// Where the customer goes after paying. Razorpay adds the payment's details and a
    /// signature to the query string: check it with [`Razorpay::verify_payment_link`].
    ///
    /// [`Razorpay::verify_payment_link`]: crate::Razorpay::verify_payment_link
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback_url: Option<String>,
    /// `get` for a callback URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub callback_method: Option<&'static str>,
    /// When the link expires, as a Unix timestamp at least 15 minutes away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expire_by: Option<i64>,
    /// Whether the link opens UPI apps directly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upi_link: Option<bool>,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreatePaymentLink {
    /// A link for `amount` in the currency's smallest unit.
    pub fn new(amount: u64, currency: impl Into<String>) -> Self {
        Self {
            amount,
            currency: currency.into(),
            ..Self::default()
        }
    }

    /// A link for `amount` paise.
    pub fn inr(amount: u64) -> Self {
        Self::new(amount, "INR")
    }

    /// Describe what the payment is for.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set your unique reference for the link.
    pub fn reference_id(mut self, reference_id: impl Into<String>) -> Self {
        self.reference_id = Some(reference_id.into());
        self
    }

    /// Set the customer the link is for.
    pub fn customer(mut self, customer: LinkCustomer) -> Self {
        self.customer = Some(customer);
        self
    }

    /// Have Razorpay send the link by SMS and email.
    pub fn notify(mut self, sms: bool, email: bool) -> Self {
        self.notify = Some(Notify { sms, email });
        self
    }

    /// Send the customer to `url` after paying.
    pub fn callback_url(mut self, url: impl Into<String>) -> Self {
        self.callback_url = Some(url.into());
        self.callback_method = Some("get");
        self
    }

    /// Expire the link at this Unix timestamp.
    pub fn expire_by(mut self, timestamp: i64) -> Self {
        self.expire_by = Some(timestamp);
        self
    }

    /// Open UPI apps directly. UPI links only take `INR` and don't take partial payments.
    pub fn upi(mut self) -> Self {
        self.upi_link = Some(true);
        self
    }
}

with_notes!(CreatePaymentLink);

/// Changes to a payment link.
#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdatePaymentLink {
    /// A new reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_id: Option<String>,
    /// A new expiry, as a Unix timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expire_by: Option<i64>,
    /// Whether the customer may pay in parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept_partial: Option<bool>,
    /// Whether Razorpay sends reminders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reminder_enable: Option<bool>,
    /// New notes, replacing the old ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Notes>,
}

/// What a new plan charges each cycle.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PlanItem {
    /// The item's name.
    pub name: String,
    /// The amount, in the currency's smallest unit.
    pub amount: u64,
    /// The ISO currency code, such as `INR`.
    pub currency: String,
    /// A description of the item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A new plan.
#[derive(Debug, Clone, Serialize)]
pub struct CreatePlan {
    /// How often it bills.
    pub period: Period,
    /// How many periods make one billing cycle.
    pub interval: u32,
    /// What each cycle charges.
    pub item: PlanItem,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreatePlan {
    /// A plan billing `amount` (in the currency's smallest unit) every `interval` periods.
    pub fn new(
        period: Period,
        interval: u32,
        name: impl Into<String>,
        amount: u64,
        currency: impl Into<String>,
    ) -> Self {
        Self {
            period,
            interval,
            item: PlanItem {
                name: name.into(),
                amount,
                currency: currency.into(),
                description: None,
            },
            notes: Notes::new(),
        }
    }

    /// A plan billing `amount` paise every month.
    pub fn monthly(name: impl Into<String>, amount: u64) -> Self {
        Self::new(Period::Monthly, 1, name, amount, "INR")
    }

    /// A plan billing `amount` paise every year.
    pub fn yearly(name: impl Into<String>, amount: u64) -> Self {
        Self::new(Period::Yearly, 1, name, amount, "INR")
    }

    /// Describe the plan's item.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.item.description = Some(description.into());
        self
    }
}

with_notes!(CreatePlan);

/// A one-time charge added to a subscription's first invoice.
#[derive(Debug, Clone, Serialize)]
pub struct Addon {
    /// What the add-on charges.
    pub item: PlanItem,
}

/// A new subscription.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateSubscription {
    /// The plan to bill on.
    pub plan_id: String,
    /// How many cycles to bill for.
    pub total_count: u32,
    /// How many of the plan's item each cycle charges for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    /// When billing starts, as a Unix timestamp. Unset, it starts once authorized.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    /// The last moment the customer may authorize it, as a Unix timestamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expire_by: Option<i64>,
    /// Whether Razorpay emails and texts the customer, rather than you.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_notify: Option<bool>,
    /// One-time charges on the first invoice.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<Addon>,
    /// An offer to apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer_id: Option<String>,
    /// Your notes.
    #[serde(skip_serializing_if = "notes_are_empty")]
    pub notes: Notes,
}

impl CreateSubscription {
    /// A subscription to `plan_id` for `total_count` cycles.
    pub fn new(plan_id: impl Into<String>, total_count: u32) -> Self {
        Self {
            plan_id: plan_id.into(),
            total_count,
            ..Self::default()
        }
    }

    /// Charge for `quantity` of the plan's item each cycle.
    pub fn quantity(mut self, quantity: u32) -> Self {
        self.quantity = Some(quantity);
        self
    }

    /// Start billing at this Unix timestamp.
    pub fn start_at(mut self, timestamp: i64) -> Self {
        self.start_at = Some(timestamp);
        self
    }

    /// Let Razorpay notify the customer, or not.
    pub fn customer_notify(mut self, notify: bool) -> Self {
        self.customer_notify = Some(notify);
        self
    }

    /// Add a one-time charge to the first invoice.
    pub fn addon(
        mut self,
        name: impl Into<String>,
        amount: u64,
        currency: impl Into<String>,
    ) -> Self {
        self.addons.push(Addon {
            item: PlanItem {
                name: name.into(),
                amount,
                currency: currency.into(),
                description: None,
            },
        });
        self
    }
}

with_notes!(CreateSubscription);

/// When a subscription change takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeAt {
    /// Right away.
    Now,
    /// When the current billing cycle ends.
    CycleEnd,
}

/// Changes to a subscription.
#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateSubscription {
    /// Move to another plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    /// Charge for a different quantity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    /// Change how many cycles remain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_count: Option<u32>,
    /// Change when billing starts, for a subscription that hasn't started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    /// When the change takes effect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule_change_at: Option<ChangeAt>,
    /// Whether Razorpay notifies the customer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_notify: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unset_fields_are_left_out() {
        let order = CreateOrder::inr(49900)
            .receipt("rcpt_1")
            .note("user_id", "42");

        assert_eq!(
            serde_json::to_value(order).unwrap(),
            json!({
                "amount": 49900,
                "currency": "INR",
                "receipt": "rcpt_1",
                "notes": { "user_id": "42" },
            })
        );
    }

    #[test]
    fn a_full_refund_sends_an_empty_body() {
        assert_eq!(
            serde_json::to_value(CreateRefund::full()).unwrap(),
            json!({})
        );
    }
}
