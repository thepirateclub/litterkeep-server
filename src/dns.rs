//! Минимальный DNS-клиент для маршрутизации исходящей почты.
//!
//! Клиент сам читает `/etc/resolv.conf`, спрашивает MX, затем A и AAAA и
//! возвращает готовые адреса доставки. Зависимостей нет: используется только
//! `std::net`.

#[path = "dns/message.rs"]
pub(crate) mod message;
#[cfg(test)]
#[path = "dns/tests.rs"]
mod tests;

use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Порт SMTP-доставки по умолчанию.
pub const SMTP_PORT: u16 = 25;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_ATTEMPTS: u32 = 2;
const UDP_BUFFER_BYTES: usize = 4096;
const MAX_CNAME_HOPS: usize = 5;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Одна MX-запись домена.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mx {
    pub preference: u16,
    pub exchange: String,
}

/// Результат MX-запроса с явным признаком RFC 7505 null MX.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MxSet {
    pub records: Vec<Mx>,
    /// Домен объявил `MX .` и почту не принимает.
    pub null_mx: bool,
}

/// Резолвер с фиксированным списком серверов и таймаутом.
#[derive(Clone, Debug)]
pub struct Resolver {
    servers: Vec<SocketAddr>,
    timeout: Duration,
    attempts: u32,
}

impl Resolver {
    /// Читает системный `/etc/resolv.conf`.
    pub fn from_system() -> io::Result<Self> {
        Self::from_resolv_conf(Path::new("/etc/resolv.conf"))
    }

    /// Разбирает указанный файл конфигурации резолвера.
    pub fn from_resolv_conf(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        let mut resolver = Self::with_servers(Vec::new());
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("nameserver") => {
                    if let Some(address) = parts.next().and_then(parse_nameserver) {
                        resolver.servers.push(address);
                    }
                }
                Some("options") => {
                    for option in parts {
                        if let Some(value) = option.strip_prefix("timeout:")
                            && let Ok(seconds) = value.parse::<u64>()
                        {
                            resolver.timeout = Duration::from_secs(seconds.clamp(1, 30));
                        }
                        if let Some(value) = option.strip_prefix("attempts:")
                            && let Ok(attempts) = value.parse::<u32>()
                        {
                            resolver.attempts = attempts.clamp(1, 5);
                        }
                    }
                }
                Some(_) | None => {}
            }
        }
        match resolver.servers.is_empty() {
            true => Err(io::Error::new(
                io::ErrorKind::NotFound,
                "no nameservers in resolver configuration",
            )),
            false => Ok(resolver),
        }
    }

    /// Создаёт резолвер с явными серверами для проверок и нестандартных стендов.
    pub fn with_servers(servers: Vec<SocketAddr>) -> Self {
        Self {
            servers,
            timeout: DEFAULT_TIMEOUT,
            attempts: DEFAULT_ATTEMPTS,
        }
    }

    /// Возвращает MX-записи домена, отсортированные по приоритету.
    pub fn mx(&self, domain: &str) -> io::Result<MxSet> {
        let mut name = normalize(domain)?;
        for _ in 0..MAX_CNAME_HOPS {
            let response = self.query(&name, message::TYPE_MX)?;
            if response.rcode == message::RCODE_NXDOMAIN {
                return Ok(MxSet::default());
            }
            let mut set = MxSet::default();
            let mut cname = None;
            for record in response.answers {
                match record.data {
                    message::RecordData::Mx {
                        preference,
                        exchange,
                    } => {
                        if exchange.is_empty() {
                            set.null_mx = true;
                        } else {
                            set.records.push(Mx {
                                preference,
                                exchange,
                            });
                        }
                    }
                    message::RecordData::Cname(target)
                        if record.name.eq_ignore_ascii_case(&name) && cname.is_none() =>
                    {
                        cname = Some(target);
                    }
                    _ => {}
                }
            }
            if set.null_mx || !set.records.is_empty() {
                set.records.sort_by_key(|record| record.preference);
                return Ok(set);
            }
            match cname {
                Some(target) => name = target,
                None => return Ok(MxSet::default()),
            }
        }
        Ok(MxSet::default())
    }

    /// Возвращает адреса узла: литерал отдаётся сразу, иначе A и AAAA.
    pub fn addresses(&self, host: &str) -> io::Result<Vec<SocketAddr>> {
        if let Ok(address) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(address, SMTP_PORT)]);
        }
        let name = normalize(host)?;
        let mut addresses = Vec::new();
        if let Ok(response) = self.query(&name, message::TYPE_A) {
            addresses.extend(address_records(&response, SMTP_PORT));
        }
        if let Ok(response) = self.query(&name, message::TYPE_AAAA) {
            addresses.extend(address_records(&response, SMTP_PORT));
        }
        match addresses.is_empty() {
            true => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no addresses for host {name}"),
            )),
            false => Ok(addresses),
        }
    }

    /// Возвращает адреса доставки домена: MX по приоритету, затем сам домен.
    pub fn mail_routes(&self, domain: &str) -> io::Result<Vec<SocketAddr>> {
        let set = self.mx(domain)?;
        if set.null_mx {
            return Ok(Vec::new());
        }
        let mut routes = Vec::new();
        for record in &set.records {
            if let Ok(addresses) = self.addresses(&record.exchange) {
                routes.extend(addresses);
            }
        }
        if routes.is_empty() && set.records.is_empty() {
            return self.addresses(domain);
        }
        Ok(routes)
    }

    /// Выполняет запрос ко всем серверам, пока один не ответит.
    fn query(&self, name: &str, qtype: u16) -> io::Result<message::Response> {
        let mut last = None;
        for _ in 0..self.attempts {
            for server in &self.servers {
                match self.exchange(*server, name, qtype) {
                    Ok(response) => return Ok(response),
                    Err(error) => last = Some(error),
                }
            }
        }
        Err(last.unwrap_or_else(|| io::Error::other("no nameservers configured")))
    }

    /// Один обмен с сервером: UDP, а при усечении ответа TCP.
    fn exchange(
        &self,
        server: SocketAddr,
        name: &str,
        qtype: u16,
    ) -> io::Result<message::Response> {
        let id = next_id();
        let query = message::encode_query(id, name, qtype)?;
        let packet = self.udp(server, &query)?;
        let response = message::decode_response(&packet, id)?;
        if !response.truncated {
            return Ok(response);
        }
        let packet = self.tcp(server, &query)?;
        message::decode_response(&packet, id)
    }

    fn udp(&self, server: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
        let bind = match server.is_ipv4() {
            true => "0.0.0.0:0",
            false => "[::]:0",
        };
        let socket = UdpSocket::bind(bind)?;
        socket.set_read_timeout(Some(self.timeout))?;
        socket.set_write_timeout(Some(self.timeout))?;
        socket.connect(server)?;
        socket.send(query)?;
        let mut buffer = vec![0_u8; UDP_BUFFER_BYTES];
        let length = socket.recv(&mut buffer)?;
        buffer.truncate(length);
        Ok(buffer)
    }

    fn tcp(&self, server: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
        let length = u16::try_from(query.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "dns query too large"))?;
        let mut stream = TcpStream::connect_timeout(&server, self.timeout)?;
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        stream.write_all(&length.to_be_bytes())?;
        stream.write_all(query)?;
        stream.flush()?;
        let mut prefix = [0_u8; 2];
        stream.read_exact(&mut prefix)?;
        let expected = usize::from(u16::from_be_bytes(prefix));
        let mut packet = vec![0_u8; expected];
        stream.read_exact(&mut packet)?;
        Ok(packet)
    }
}

/// Собирает адреса из A и AAAA записей ответа.
fn address_records(response: &message::Response, port: u16) -> Vec<SocketAddr> {
    response
        .answers
        .iter()
        .filter_map(|record| match record.data {
            message::RecordData::A(address) => Some(SocketAddr::new(IpAddr::V4(address), port)),
            message::RecordData::Aaaa(address) => Some(SocketAddr::new(IpAddr::V6(address), port)),
            _ => None,
        })
        .collect()
}

/// Приводит имя к канонической форме без завершающей точки.
fn normalize(name: &str) -> io::Result<String> {
    let trimmed = name.trim().trim_end_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "dns name is empty",
        ));
    }
    Ok(trimmed)
}

/// Разбирает `nameserver` с необязательным портом.
fn parse_nameserver(value: &str) -> Option<SocketAddr> {
    if let Ok(address) = value.parse::<SocketAddr>() {
        return Some(address);
    }
    let address = value.parse::<IpAddr>().ok()?;
    Some(SocketAddr::new(address, 53))
}

/// Выдаёт следующий идентификатор запроса без криптографии.
fn next_id() -> u16 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos() as u64)
        .unwrap_or(0);
    let counter = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    ((nanos ^ counter.wrapping_mul(0x9e37_79b9)) & 0xffff) as u16
}
