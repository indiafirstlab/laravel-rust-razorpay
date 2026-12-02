//! `RazorpayServiceProvider`: wires the package into an application.

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::client::Razorpay;
use crate::config::RazorpayConfig;
use crate::http;

/// Registers the package: its config, the [`Razorpay`] service, the webhook and callback routes,
/// the checkout views and the `razorpay:check` command.
///
/// ```no_run
/// use laravel::prelude::*;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(razorpay::RazorpayServiceProvider);
///     });
/// ```
pub struct RazorpayServiceProvider;

impl ServiceProvider for RazorpayServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<RazorpayConfig>().clone();

        app.singleton(async |app| {
            let mut config = app.config().section::<RazorpayConfig>().clone();

            if config.checkout_name.is_none() {
                config.checkout_name = Some(app.config().app.name.clone());
            }

            Ok(Razorpay::new(config))
        });

        // Razorpay's servers post webhooks with no session or CSRF token, so the route sits
        // outside the `web` and `api` groups: the signature authenticates it instead.
        if config.webhook_secret().is_some() {
            let path = config.webhook_path.clone();

            app.routing().routes(move |route| {
                route.post(&path, http::webhook);
            });
        }

        // The checkout page posts here with a CSRF token, so it stays in the `web` group.
        // `RAZORPAY_CALLBACK_ENABLED=false` leaves it out, for apps that verify payments themselves.
        if let Some(callback_path) = config.callback_path().map(str::to_owned) {
            app.routing().web(move |route| {
                route.post(&callback_path, http::callback);
            });
        }

        app.views()
            .namespace("razorpay", laravel::embed!("resources/views"));

        app.discover(env!("CARGO_CRATE_NAME"));
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config().section::<RazorpayConfig>();

        // No keys at all: payments are off, and the application starts anyway.
        let key_id = match (config.key_id(), config.key_secret()) {
            (None, None) => {
                tracing::info!(
                    "Razorpay is off: RAZORPAY_KEY_ID and RAZORPAY_KEY_SECRET aren't set"
                );

                return Ok(());
            }
            (Some(key_id), Some(_)) => key_id,
            // Half a key is a mistake worth stopping for.
            (Some(_), None) => {
                return Err(laravel::abort_with(
                    500,
                    "RAZORPAY_KEY_ID is set but RAZORPAY_KEY_SECRET isn't.",
                ));
            }
            (None, Some(_)) => {
                return Err(laravel::abort_with(
                    500,
                    "RAZORPAY_KEY_SECRET is set but RAZORPAY_KEY_ID isn't.",
                ));
            }
        };

        if !key_id.starts_with("rzp_") {
            return Err(laravel::abort_with(
                500,
                "RAZORPAY_KEY_ID should start with `rzp_test_` or `rzp_live_`.",
            ));
        }

        if app.config().app.env.is_production() && config.is_test_mode() {
            tracing::warn!("Razorpay is using a test key in production");
        }

        Ok(())
    }
}
