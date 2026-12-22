//! Веб-почта: JSON API поверх IMAP, SMTP и ManageSieve.

#![deny(unsafe_code)]

pub mod api;
pub mod compose;
pub mod config;
pub mod error;
pub mod imap;
pub mod mime_view;
pub mod net;
pub mod session;
pub mod sieve;
pub mod smtp;
