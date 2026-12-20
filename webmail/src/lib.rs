//! Веб-почта: JSON API поверх IMAP, SMTP и ManageSieve.

#![deny(unsafe_code)]

pub mod api;
pub mod config;
pub mod imap;
pub mod mime_view;
pub mod net;
pub mod sieve;
pub mod smtp;
