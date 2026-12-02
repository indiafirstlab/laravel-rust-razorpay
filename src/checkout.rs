//! Razorpay Checkout: the payment form that opens over your page.

use laravel::view::{View, data, view};
use serde::Serialize;
use serde_json::Value;

use crate::config::RazorpayConfig;
use crate::models::{Notes, Order, Subscription};

/// The customer's details, filled into Checkout so they needn't type them.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Prefill {
    /// The customer's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The customer's email address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The customer's phone number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
struct Theme {
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
}

/// The options Checkout opens with, for an order or a subscription.
///
/// Build one with `razorpay.checkout(&order)`, then return [`view`](Self::view) from a handler for
/// a ready-made payment page, or pass [`options`](Self::options) to a page of your own that
/// includes the `razorpay::button` partial.
///
/// Once the customer pays, the page posts the payment to the plugin's callback route, which
/// checks its signature, dispatches [`PaymentVerified`](crate::PaymentVerified), and redirects to
/// `RAZORPAY_SUCCESS_URL`.
#[derive(Debug, Clone, Serialize)]
pub struct Checkout {
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subscription_id: Option<String>,
    prefill: Prefill,
    #[serde(skip_serializing_if = "Notes::is_empty")]
    notes: Notes,
    theme: Theme,
    #[serde(skip)]
    callback_url: String,
    #[serde(skip)]
    cancel_url: String,
}

impl Checkout {
    fn new(config: &RazorpayConfig) -> Self {
        Self {
            key: config.key_id().unwrap_or_default().to_owned(),
            amount: None,
            currency: None,
            name: config.checkout_name.clone().unwrap_or_default(),
            description: None,
            image: config.checkout_image.clone(),
            order_id: None,
            subscription_id: None,
            prefill: Prefill::default(),
            notes: Notes::new(),
            theme: Theme {
                color: config.checkout_color.clone(),
            },
            callback_url: config.callback_path.clone(),
            cancel_url: config.failure_url.clone(),
        }
    }

    /// Checkout for paying `order`.
    pub fn for_order(config: &RazorpayConfig, order: &Order) -> Self {
        Self {
            // What's still due, for an order paid in parts; the whole amount otherwise.
            amount: Some(if order.amount_due > 0 {
                order.amount_due
            } else {
                order.amount
            }),
            currency: Some(order.currency.clone()),
            order_id: Some(order.id.clone()),
            ..Self::new(config)
        }
    }

    /// Checkout for authorizing `subscription`.
    pub fn for_subscription(config: &RazorpayConfig, subscription: &Subscription) -> Self {
        Self {
            subscription_id: Some(subscription.id.clone()),
            ..Self::new(config)
        }
    }

    /// The business name shown at the top of Checkout.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// What the customer is paying for.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A logo URL.
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(url.into());
        self
    }

    /// The theme color, such as `#3399cc`.
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.theme.color = Some(color.into());
        self
    }

    /// Fill in the customer's details.
    pub fn prefill(mut self, prefill: Prefill) -> Self {
        self.prefill = prefill;
        self
    }

    /// Fill in the customer's name.
    pub fn customer_name(mut self, name: impl Into<String>) -> Self {
        self.prefill.name = Some(name.into());
        self
    }

    /// Fill in the customer's email address.
    pub fn customer_email(mut self, email: impl Into<String>) -> Self {
        self.prefill.email = Some(email.into());
        self
    }

    /// Fill in the customer's phone number.
    pub fn customer_contact(mut self, contact: impl Into<String>) -> Self {
        self.prefill.contact = Some(contact.into());
        self
    }

    /// Attach a note to the payment.
    pub fn note(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.notes.insert(key.into(), value.into());
        self
    }

    /// Where the page posts the payment, instead of the plugin's callback route. Set it when
    /// the callback route is off (`RAZORPAY_CALLBACK_ENABLED=false`).
    pub fn callback_url(mut self, url: impl Into<String>) -> Self {
        self.callback_url = url.into();
        self
    }

    /// Where the "Cancel" link goes, instead of `RAZORPAY_FAILURE_URL`.
    pub fn cancel_url(mut self, url: impl Into<String>) -> Self {
        self.cancel_url = url.into();
        self
    }

    /// The options to pass to `new Razorpay(..)` in the browser. They hold the public key ID,
    /// never the secret.
    pub fn options(&self) -> Value {
        serde_json::to_value(self).expect("Checkout options serialize to JSON")
    }

    /// The data the `razorpay::button` partial reads, for passing to a view of your own:
    ///
    /// ```no_run
    /// # use laravel::prelude::*;
    /// # fn example(checkout: razorpay::Checkout) -> laravel::view::View {
    /// view("orders.pay", checkout.data())
    /// # }
    /// ```
    ///
    /// ```html
    /// {% include "razorpay::button" %}
    /// ```
    pub fn data(&self) -> Value {
        serde_json::json!({
            "razorpay": {
                "options": self.options(),
                "callback_url": self.callback_url,
                "cancel_url": self.cancel_url,
                "title": self.description.clone().unwrap_or_else(|| self.name.clone()),
                "amount": self.amount_label(),
            }
        })
    }

    /// The amount for people to read, such as `₹499.00`, `¥1000` or `KWD 1.250`, when Checkout
    /// has one. Amounts are in the currency's smallest unit, whose size depends on the currency.
    pub fn amount_label(&self) -> Option<String> {
        let currency = self.currency.as_deref().unwrap_or("INR");

        Some(amount_label(self.amount?, currency))
    }

    /// A standalone payment page that opens Checkout right away.
    pub fn view(&self) -> View {
        let razorpay = self.data()["razorpay"].clone();

        view("razorpay::checkout", data! { razorpay })
    }
}

/// How many decimal places a currency's smallest unit takes, per ISO 4217.
fn minor_units(currency: &str) -> u32 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "UYI" | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

fn amount_label(amount: u64, currency: &str) -> String {
    let decimals = minor_units(currency);
    let scale = 10u64.pow(decimals);

    let number = match decimals {
        0 => amount.to_string(),
        _ => format!(
            "{}.{:0width$}",
            amount / scale,
            amount % scale,
            width = decimals as usize
        ),
    };

    match currency {
        "INR" => format!("₹{number}"),
        "JPY" => format!("¥{number}"),
        other => format!("{other} {number}"),
    }
}

#[cfg(test)]
mod tests {
    use super::amount_label;

    #[test]
    fn amounts_use_each_currencys_minor_unit() {
        assert_eq!(amount_label(49900, "INR"), "₹499.00");
        assert_eq!(amount_label(5, "INR"), "₹0.05");
        assert_eq!(amount_label(1000, "JPY"), "¥1000");
        assert_eq!(amount_label(1250, "KWD"), "KWD 1.250");
        assert_eq!(amount_label(1999, "USD"), "USD 19.99");
    }
}
