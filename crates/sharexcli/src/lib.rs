//! ShareX's command-line destination, routing and upload commands, without any UI. `sharex` uses [`legacy`] for its
//! `instance`, `route` and `upload` verbs, on top of [`ops`].

pub mod legacy;
pub mod ops;
