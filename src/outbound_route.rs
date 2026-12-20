//! Типизированный маршрут и его единственный SMTP connection pool.

use crate::{outbound, outbound_pool, outbound_tls_pool};
use std::{io, net::SocketAddr};

/// Transport policy становится enum до запуска worker-а.
#[derive(Clone)]
pub enum Route {
    Plain {
        address: SocketAddr,
    },
    ImplicitTls {
        address: SocketAddr,
        server_name: String,
        ca_der: Vec<u8>,
    },
}

impl Route {
    pub fn plain(address: &str) -> io::Result<Self> {
        Ok(Self::Plain {
            address: outbound::parse_route(address)?,
        })
    }

    pub fn implicit_tls(
        address: &str,
        server_name: impl Into<String>,
        ca_der: Vec<u8>,
    ) -> io::Result<Self> {
        Ok(Self::ImplicitTls {
            address: outbound::parse_route(address)?,
            server_name: server_name.into(),
            ca_der,
        })
    }
}

/// Enum не позволяет вернуть TLS connection в plaintext pool или наоборот.
pub(crate) enum Pool {
    Plain(outbound_pool::ConnectionPool),
    ImplicitTls(outbound_tls_pool::ConnectionPool),
}

impl Pool {
    pub(crate) fn new(route: Route, capacity: usize) -> io::Result<Self> {
        match route {
            Route::Plain { address } => {
                outbound_pool::ConnectionPool::new(address.to_string(), capacity).map(Self::Plain)
            }
            Route::ImplicitTls {
                address,
                server_name,
                ca_der,
            } => outbound_tls_pool::ConnectionPool::new(
                address.to_string(),
                server_name,
                ca_der,
                capacity,
            )
            .map(Self::ImplicitTls),
        }
    }

    /// Прокидывает durable DSN policy в выбранный pool без смены route identity.
    pub(crate) fn deliver_detailed_with_dsn(
        &mut self,
        sender: &str,
        recipient: &str,
        payload: &[u8],
        metadata: Option<&crate::queue::DsnDeliveryMetadata>,
    ) -> io::Result<outbound::DeliveryAttempt> {
        let recipient = crate::redirect_policy::Recipient::parse(recipient)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        let recipient = recipient.canonical();
        match self {
            Self::Plain(pool) => {
                pool.deliver_detailed_with_dsn(sender, &recipient, payload, metadata)
            }
            Self::ImplicitTls(pool) => {
                pool.deliver_detailed_with_dsn(sender, &recipient, payload, metadata)
            }
        }
    }

    /// Передаёт explicit shutdown обоим transport pool владельцам.
    pub(crate) fn shutdown(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(pool) => pool.shutdown(),
            Self::ImplicitTls(pool) => pool.shutdown(),
        }
    }
}

/// Политика выбора маршрута доставки одного получателя.
pub enum RoutePolicy {
    /// Фиксированный peer, как в прежнем режиме.
    Fixed(Route),
    /// MX-маршрутизация по домену получателя.
    Mx(crate::dns::Resolver),
}

impl RoutePolicy {
    /// Собирает политику из адреса фиксированного пира.
    pub fn fixed(address: &str) -> io::Result<Self> {
        Ok(Self::Fixed(Route::plain(address)?))
    }

    /// Собирает MX-политику по системному резолверу.
    pub fn mx_system() -> io::Result<Self> {
        Ok(Self::Mx(crate::dns::Resolver::from_system()?))
    }
}

/// Верхняя граница числа одновременно живущих пулов маршрутов.
const MAX_POOLS: usize = 8;

/// Набор пулов, создаваемых по требованию для каждого адреса маршрута.
pub(crate) struct PoolSet {
    pools: std::collections::HashMap<String, Pool>,
    order: std::collections::VecDeque<String>,
    capacity: usize,
}

impl PoolSet {
    /// Создаёт пустой набор: соединения открываются только при доставке.
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            pools: std::collections::HashMap::new(),
            order: std::collections::VecDeque::new(),
            capacity,
        }
    }

    /// Доставляет письмо по политике, перебирая MX-адреса при отказе соединения.
    pub(crate) fn deliver_detailed_with_dsn(
        &mut self,
        policy: &RoutePolicy,
        sender: &str,
        recipient: &str,
        payload: &[u8],
        metadata: Option<&crate::queue::DsnDeliveryMetadata>,
    ) -> io::Result<outbound::DeliveryAttempt> {
        match policy {
            RoutePolicy::Fixed(route) => self.deliver(route, sender, recipient, payload, metadata),
            RoutePolicy::Mx(resolver) => {
                let domain = recipient_domain(recipient)?;
                let routes = resolver.mail_routes(&domain)?;
                if routes.is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::NotFound,
                        format!("no mail routes for {domain}"),
                    ));
                }
                let mut last = None;
                for address in routes {
                    let route = Route::Plain { address };
                    match self.deliver(&route, sender, recipient, payload, metadata) {
                        Ok(attempt) => return Ok(attempt),
                        Err(error) => {
                            let retry_next = should_try_next(&error);
                            last = Some(error);
                            if !retry_next {
                                break;
                            }
                        }
                    }
                }
                Err(last.unwrap_or_else(|| io::Error::other("no mail routes")))
            }
        }
    }

    /// Закрывает все созданные пулы, сохраняя первую ошибку shutdown.
    pub(crate) fn shutdown(mut self) -> io::Result<()> {
        let mut failure = None;
        self.order.clear();
        for (_, mut pool) in self.pools.drain() {
            if let Err(error) = pool.shutdown() {
                failure = Some(error);
            }
        }
        match failure {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn deliver(
        &mut self,
        route: &Route,
        sender: &str,
        recipient: &str,
        payload: &[u8],
        metadata: Option<&crate::queue::DsnDeliveryMetadata>,
    ) -> io::Result<outbound::DeliveryAttempt> {
        self.pool_for(route)?
            .deliver_detailed_with_dsn(sender, recipient, payload, metadata)
    }

    /// Возвращает пул маршрута, создавая его и вытесняя самый старый при переполнении.
    fn pool_for(&mut self, route: &Route) -> io::Result<&mut Pool> {
        let key = route_key(route);
        if !self.pools.contains_key(&key) {
            self.evict_oldest();
            let pool = Pool::new(route.clone(), self.capacity)?;
            self.pools.insert(key.clone(), pool);
            self.order.push_back(key.clone());
        }
        self.pools
            .get_mut(&key)
            .ok_or_else(|| io::Error::other("outbound pool disappeared"))
    }

    /// Закрывает самые старые пулы, пока не освободится место.
    fn evict_oldest(&mut self) {
        while self.pools.len() >= MAX_POOLS {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(mut pool) = self.pools.remove(&oldest) {
                let _ = pool.shutdown();
            }
        }
    }
}

/// Ключ пула: адрес, имя и отпечаток CA материала маршрута.
fn route_key(route: &Route) -> String {
    match route {
        Route::Plain { address } => format!("plain://{address}"),
        Route::ImplicitTls {
            address,
            server_name,
            ca_der,
        } => format!("tls://{address}/{server_name}/{}", fingerprint(ca_der)),
    }
}

/// Отпечаток FNV-1a 64 для различения CA материала в ключе пула.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |state, byte| {
        (state ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Сообщает, что ошибка допускает переход к следующему MX-адресу.
///
/// Переход разрешён только при отказе соединения: после начала SMTP-обмена
/// повтор на другом узле рискует доставить дубликат.
fn should_try_next(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::AddrNotAvailable
            | io::ErrorKind::NotFound
            | io::ErrorKind::PermissionDenied
    )
}

/// Извлекает домен получателя для MX-маршрутизации.
fn recipient_domain(recipient: &str) -> io::Result<String> {
    let (_, domain) = crate::smtp::canonical_parts(recipient).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "outbound recipient is not a mailbox",
        )
    })?;
    Ok(domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_mx_is_tried_only_after_connect_failure() {
        for kind in [
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::AddrNotAvailable,
            io::ErrorKind::NotFound,
            io::ErrorKind::PermissionDenied,
        ] {
            assert!(should_try_next(&io::Error::new(kind, "connect")));
        }
        for kind in [
            io::ErrorKind::TimedOut,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::Other,
        ] {
            assert!(!should_try_next(&io::Error::new(kind, "exchange")));
        }
    }

    #[test]
    fn recipient_domain_requires_a_mailbox() {
        assert_eq!(
            recipient_domain("alice@example.test").expect("domain"),
            "example.test"
        );
        assert!(recipient_domain("not-an-address").is_err());
        assert!(recipient_domain("").is_err());
    }

    #[test]
    fn route_key_separates_transport_and_ca_material() {
        let plain = Route::Plain {
            address: "192.0.2.1:25".parse().expect("address"),
        };
        let tls_a = Route::ImplicitTls {
            address: "192.0.2.1:465".parse().expect("address"),
            server_name: "peer.test".to_owned(),
            ca_der: vec![1, 2, 3],
        };
        let tls_b = Route::ImplicitTls {
            address: "192.0.2.1:465".parse().expect("address"),
            server_name: "peer.test".to_owned(),
            ca_der: vec![1, 2, 4],
        };
        assert_ne!(route_key(&plain), route_key(&tls_a));
        assert_ne!(route_key(&tls_a), route_key(&tls_b));
        assert_eq!(route_key(&tls_a), route_key(&tls_a.clone()));
    }

    #[test]
    fn pool_set_evicts_oldest_route_beyond_limit() {
        let mut pools = PoolSet::new(1);
        for index in 0..(MAX_POOLS + 3) {
            let route = Route::Plain {
                address: format!("192.0.2.{index}:25").parse().expect("address"),
            };
            pools.pool_for(&route).expect("pool");
        }
        assert_eq!(pools.pools.len(), MAX_POOLS);
        assert_eq!(pools.order.len(), MAX_POOLS);
        pools.shutdown().expect("shutdown");
    }

    #[test]
    fn mx_policy_without_nameservers_fails_before_transport() {
        let policy = RoutePolicy::Mx(crate::dns::Resolver::with_servers(Vec::new()));
        let mut pools = PoolSet::new(1);
        let error = pools
            .deliver_detailed_with_dsn(&policy, "a@example.test", "b@example.test", b"x", None)
            .expect_err("no route");
        assert_eq!(error.kind(), io::ErrorKind::Other);
        pools.shutdown().expect("shutdown");
    }
}
