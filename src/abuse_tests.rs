use super::*;
use std::net::{Ipv4Addr, Ipv6Addr};

fn peer(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, last))
}

fn config() -> AbuseConfig {
    AbuseConfig {
        max_sessions: 4,
        max_sessions_per_ip: 2,
        connection_rate_limit: 10,
        connection_rate_window: Duration::from_secs(60),
        auth_failure_limit: 2,
        auth_failure_window: Duration::from_secs(60),
        auth_block_duration: Duration::from_secs(30),
    }
}

#[test]
fn defaults_pass_validation() {
    let value = AbuseConfig::default();
    assert_eq!(value, AbuseConfig::default());
    assert_eq!(value.max_sessions, DEFAULT_MAX_SESSIONS);
    assert_eq!(value.max_sessions_per_ip, DEFAULT_MAX_SESSIONS_PER_IP);
    assert!(value.validate().is_ok());
}

#[test]
fn out_of_range_values_are_rejected() {
    let cases = [
        AbuseConfig {
            max_sessions: 0,
            ..config()
        },
        AbuseConfig {
            max_sessions: MAX_SESSIONS + 1,
            ..config()
        },
        AbuseConfig {
            max_sessions_per_ip: 0,
            ..config()
        },
        AbuseConfig {
            connection_rate_limit: 0,
            ..config()
        },
        AbuseConfig {
            connection_rate_window: Duration::ZERO,
            ..config()
        },
        AbuseConfig {
            connection_rate_window: Duration::from_secs(MAX_WINDOW_SECONDS + 1),
            ..config()
        },
        AbuseConfig {
            auth_failure_limit: 0,
            ..config()
        },
        AbuseConfig {
            auth_failure_window: Duration::ZERO,
            ..config()
        },
        AbuseConfig {
            auth_block_duration: Duration::ZERO,
            ..config()
        },
        AbuseConfig {
            auth_block_duration: Duration::from_secs(MAX_BLOCK_SECONDS + 1),
            ..config()
        },
    ];
    for case in cases {
        assert!(
            case.validate().is_err(),
            "accepted invalid config: {case:?}"
        );
    }
}

#[test]
fn global_limit_rejects_and_release_returns_slot() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let first = guard.admit(peer(1), now).expect("first");
    let second = guard.admit(peer(2), now).expect("second");
    let third = guard.admit(peer(3), now).expect("third");
    let fourth = guard.admit(peer(4), now).expect("fourth");
    assert_eq!(
        guard.admit(peer(5), now).err(),
        Some(Rejection::MaxSessions)
    );
    drop(second);
    assert!(guard.admit(peer(5), now).is_ok());
    drop(first);
    drop(third);
    drop(fourth);
    let metrics = guard.metrics(now);
    assert_eq!(metrics.accepted_total, 5);
    assert_eq!(metrics.rejections[Rejection::MaxSessions.index()], 1);
    assert_eq!(metrics.max_sessions, 4);
}

#[test]
fn per_ip_limit_is_independent_between_addresses() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let first = guard.admit(peer(1), now).expect("first");
    let second = guard.admit(peer(1), now).expect("second");
    assert_eq!(
        guard.admit(peer(1), now).err(),
        Some(Rejection::MaxSessionsPerIp)
    );
    let other = guard.admit(peer(2), now).expect("other ip");
    drop(first);
    assert!(guard.admit(peer(1), now).is_ok());
    drop(second);
    drop(other);
    let metrics = guard.metrics(now);
    assert_eq!(metrics.rejections[Rejection::MaxSessionsPerIp.index()], 1);
}

#[test]
fn connection_rate_window_expires_without_sleep() {
    let guard = Guard::new(AbuseConfig {
        max_sessions: 16,
        max_sessions_per_ip: 16,
        connection_rate_limit: 2,
        connection_rate_window: Duration::from_secs(10),
        ..config()
    });
    let start = Instant::now();
    let _first = guard.admit(peer(1), start).expect("first");
    let _second = guard
        .admit(peer(1), start + Duration::from_secs(1))
        .expect("second");
    assert_eq!(
        guard.admit(peer(1), start + Duration::from_secs(2)).err(),
        Some(Rejection::ConnectionRate)
    );
    assert_eq!(
        guard.admit(peer(1), start + Duration::from_secs(9)).err(),
        Some(Rejection::ConnectionRate)
    );
    assert!(
        guard
            .admit(peer(1), start + Duration::from_secs(10))
            .is_ok()
    );
    let metrics = guard.metrics(start + Duration::from_secs(10));
    assert_eq!(metrics.rejections[Rejection::ConnectionRate.index()], 2);
    assert_eq!(metrics.accepted_total, 3);
}

#[test]
fn auth_failures_block_and_block_expires() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let permit = guard.admit(peer(1), now).expect("permit");
    assert!(!permit.record_auth_failure(now));
    assert!(!permit.auth_blocked(now));
    assert!(permit.record_auth_failure(now + Duration::from_secs(1)));
    assert!(permit.auth_blocked(now + Duration::from_secs(2)));
    assert!(!permit.record_auth_failure(now + Duration::from_secs(2)));
    let blocked = guard.metrics(now + Duration::from_secs(2));
    assert_eq!(blocked.auth_failures_total, 2);
    assert_eq!(blocked.auth_blocks_total, 1);
    assert_eq!(blocked.blocked_ips, 1);
    assert!(!permit.auth_blocked(now + Duration::from_secs(31)));
    let after = guard.metrics(now + Duration::from_secs(31));
    assert_eq!(after.blocked_ips, 0);
    assert!(!permit.record_auth_failure(now + Duration::from_secs(32)));
    assert!(permit.record_auth_failure(now + Duration::from_secs(33)));
    assert_eq!(
        guard
            .metrics(now + Duration::from_secs(33))
            .auth_blocks_total,
        2
    );
}

#[test]
fn auth_success_resets_failure_window_but_not_active_block() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let permit = guard.admit(peer(1), now).expect("permit");
    assert!(!permit.record_auth_failure(now));
    permit.record_auth_success(now + Duration::from_secs(1));
    assert!(!permit.record_auth_failure(now + Duration::from_secs(2)));
    assert!(!permit.auth_blocked(now + Duration::from_secs(2)));
    assert!(permit.record_auth_failure(now + Duration::from_secs(3)));
    permit.record_auth_success(now + Duration::from_secs(4));
    assert!(permit.auth_blocked(now + Duration::from_secs(4)));
}

#[test]
fn auth_window_resets_after_quiet_period() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let permit = guard.admit(peer(1), now).expect("permit");
    assert!(!permit.record_auth_failure(now));
    assert!(!permit.record_auth_failure(now + Duration::from_secs(61)));
    assert!(!permit.auth_blocked(now + Duration::from_secs(61)));
    assert!(permit.record_auth_failure(now + Duration::from_secs(62)));
}

#[test]
fn ipv6_peers_are_tracked_independently() {
    let guard = Guard::new(config());
    let now = Instant::now();
    let ipv6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
    let _first = guard.admit(ipv6, now).expect("ipv6");
    let _second = guard.admit(ipv6, now).expect("ipv6 second");
    assert_eq!(
        guard.admit(ipv6, now).err(),
        Some(Rejection::MaxSessionsPerIp)
    );
    let _v4 = guard.admit(peer(1), now).expect("ipv4");
}

#[test]
fn tracking_table_limit_rejects_new_addresses() {
    let guard = Guard::new(AbuseConfig {
        max_sessions: 8,
        max_sessions_per_ip: 8,
        connection_rate_limit: 1000,
        ..config()
    });
    let now = Instant::now();
    for index in 0..MAX_TRACKED_IPS {
        let address = IpAddr::V6(Ipv6Addr::new(
            0x2001,
            0x0db8,
            0,
            0,
            0,
            0,
            (index >> 16) as u16,
            (index & 0xffff) as u16,
        ));
        drop(guard.admit(address, now).expect("tracked address"));
    }
    let extra = IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 1, 0, 0, 0));
    assert_eq!(
        guard.admit(extra, now).err(),
        Some(Rejection::TrackingLimit)
    );
    assert_eq!(
        guard.metrics(now).rejections[Rejection::TrackingLimit.index()],
        1
    );
}

#[test]
fn configuration_file_parses_abuse_policy() {
    let config = crate::config::parse(
        "max_sessions = 32\nmax_sessions_per_ip = 8\nconnection_rate_limit = 20\nconnection_rate_window_seconds = 30\nauth_failure_limit = 5\nauth_failure_window_seconds = 120\nauth_block_seconds = 90\n",
    )
    .expect("parse");
    let abuse = config.abuse;
    assert_eq!(abuse.max_sessions, 32);
    assert_eq!(abuse.max_sessions_per_ip, 8);
    assert_eq!(abuse.connection_rate_limit, 20);
    assert_eq!(abuse.connection_rate_window, Duration::from_secs(30));
    assert_eq!(abuse.auth_failure_limit, 5);
    assert_eq!(abuse.auth_failure_window, Duration::from_secs(120));
    assert_eq!(abuse.auth_block_duration, Duration::from_secs(90));
    assert!(abuse.validate().is_ok());
}

#[test]
fn configuration_file_rejects_invalid_abuse_values() {
    assert!(crate::config::parse("max_sessions = 0\n").is_err());
    assert!(crate::config::parse("max_sessions = 65537\n").is_err());
    assert!(crate::config::parse("connection_rate_limit = many\n").is_err());
    assert!(crate::config::parse("auth_block_seconds = 0\n").is_err());
    assert!(crate::config::parse("auth_failure_window_seconds = 99999999\n").is_err());
}
