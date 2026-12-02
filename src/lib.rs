//! Razorpay for [Laravel for Rust](https://laravel.com/rust).
//!
//! - [`Razorpay`]: an authenticated client for orders, payments, refunds, customers, payment
//!   links, plans and subscriptions, injected with `Inject<Razorpay>`.
//! - [`Checkout`]: a ready-made Razorpay Checkout page, plus a `razorpay::button` partial for your
//!   own pages, and a callback route that verifies the payment and dispatches
//!   [`PaymentVerified`].
//! - A webhook route that verifies `X-Razorpay-Signature` and dispatches typed
//!   [`events`] such as [`events::OrderPaid`] and [`events::SubscriptionCharged`].
//! - [`signature`]: the signature checks on their own.
//! - `razorpay:check`: a command that checks your keys.
//!
//! Register the provider in `src/app.rs`:
//!
//! ```no_run
//! use laravel::prelude::*;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(razorpay::RazorpayServiceProvider);
//!     });
//! ```

mod checkout;
mod client;
mod config;
mod console;
mod error;
pub mod events;
pub mod http;
mod models;
mod params;
mod provider;
pub mod signature;

pub use checkout::{Checkout, Prefill};
pub use client::{
    Customers, NotifyBy, Orders, PaymentLinks, Payments, Plans, Razorpay, Refunds, Subscriptions,
};
pub use config::RazorpayConfig;
pub use console::check;
pub use error::{ApiError, RazorpayError, Result};
pub use events::{PaymentVerified, WebhookPayload, WebhookReceived};
pub use models::*;
pub use params::*;
pub use provider::RazorpayServiceProvider;
