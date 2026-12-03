# Changelog

## 0.1.1

### Fixed

- Replies with `null` in a field that has no value yet, such as `"amount_paid": null` on an order, no longer fail with `RazorpayError::Decode`. `null` now reads as the field's default.
- Webhooks with `null` in `contains` or `created_at` are no longer rejected with `400`, and `null` in a webhook's entities no longer stops its typed event.

## 0.1.0

First release.
