//! `litterkeep-server` is deliberately built from small, owned components.
//! The first component is the lifecycle orchestrator: protocol code may not
//! hand an exclusive resource to another task without going through it.

#![deny(unsafe_code)]

pub mod abuse;
pub mod accounts;
pub mod admin;
pub mod auth;
pub mod bootstrap;
pub mod config;
#[cfg(target_os = "linux")]
pub mod control;
pub(crate) mod crlf;
pub mod dkim;
pub mod dns;
pub mod dsn;
mod dsn_target;
pub mod hooks;
pub mod imap;
pub mod imap_fetch;
pub mod importer;
pub mod limits;
pub mod local_route;
pub mod log;
pub mod mail_date;
pub mod mail_flags;
pub mod mailbox_id;
pub mod maintenance;
pub mod managesieve;
pub(crate) mod metadata_entry;
pub mod mime;
pub mod outbound;
#[cfg(test)]
#[path = "outbound_bare_reply_tests.rs"]
mod outbound_bare_reply_tests;
pub mod outbound_policy;
pub mod outbound_pool;
#[cfg(test)]
#[path = "outbound_pool_tests.rs"]
mod outbound_pool_tests;
pub mod outbound_queue;
pub mod outbound_route;
#[cfg(target_os = "linux")]
pub mod outbound_service;
#[cfg(target_os = "linux")]
#[path = "outbound_service_support.rs"]
mod outbound_service_support;
#[cfg(test)]
#[path = "outbound_smtputf8_tests.rs"]
mod outbound_smtputf8_tests;
#[cfg(test)]
#[path = "outbound_tests.rs"]
mod outbound_tests;
pub mod outbound_tls;
#[cfg(test)]
#[path = "outbound_tls_421_tests.rs"]
mod outbound_tls_421_tests;
#[cfg(test)]
#[path = "outbound_tls_binarymime_tests.rs"]
mod outbound_tls_binarymime_tests;
pub mod outbound_tls_pool;
#[cfg(test)]
#[path = "outbound_tls_quit_tests.rs"]
mod outbound_tls_quit_tests;
#[cfg(test)]
#[path = "outbound_tls_tests.rs"]
mod outbound_tls_tests;
#[cfg(test)]
#[path = "outbound_tls_timeout_tests.rs"]
mod outbound_tls_timeout_tests;
#[cfg(target_os = "linux")]
pub mod outbound_wakeup;
pub mod outbound_worker;
#[cfg(test)]
#[path = "outbound_worker_tests.rs"]
mod outbound_worker_tests;
pub(crate) mod pem;
pub mod platform;
pub mod pop3;
pub mod poppassd;
pub mod prepare;
pub mod queue;
#[cfg(test)]
#[path = "queue_tests.rs"]
mod queue_tests;
#[cfg(target_os = "linux")]
pub mod reactor;
pub mod redirect_policy;
#[cfg(test)]
#[path = "redirect_policy_tests.rs"]
mod redirect_policy_tests;
pub mod registry;
pub mod runtime;
pub mod sasl;
pub mod seed;
pub mod sieve;
pub mod smtp;
pub(crate) mod smtp_reply_diagnostic;
pub mod smtp_trace;
pub mod special_use;
pub mod storage_worker;
pub mod store;
#[cfg(unix)]
pub mod systemd;
pub mod tls;
pub mod tls_transport;
#[path = "unicode.rs"]
pub(crate) mod unicode;

pub const PRODUCT: &str = "litterkeep-server";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
