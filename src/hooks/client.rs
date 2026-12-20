//! Клиент Unix-сокета для одного обмена хуком.

use super::HookConfig;
#[cfg(unix)]
use super::wire;
use std::io;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::time::Instant;

/// Выполняет один обмен: greeting, запрос, ответ.
#[cfg(unix)]
pub(super) fn exchange(config: &HookConfig, request: &[u8]) -> io::Result<Vec<u8>> {
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(config.socket())?;
    stream.set_read_timeout(Some(config.timeout))?;
    stream.set_write_timeout(Some(config.timeout))?;
    let deadline = Instant::now() + config.timeout;
    let greeting = read_frame(&mut stream, config, deadline)?;
    if greeting.kind != wire::KIND_GREETING {
        return Err(invalid("hook greeting expected"));
    }
    let (fields, _) = wire::decode_fields(&greeting.payload)?;
    match fields.get("version").map(String::as_str) {
        Some("1") => {}
        _ => return Err(invalid("unsupported hook protocol version")),
    }
    write_all(&mut stream, request, deadline)?;
    let response = read_frame(&mut stream, config, deadline)?;
    if response.kind != wire::KIND_RESPONSE {
        return Err(invalid("hook response expected"));
    }
    Ok(response.payload)
}

/// На платформах без Unix-сокетов хук недоступен и не подменяется.
#[cfg(not(unix))]
pub(super) fn exchange(_config: &HookConfig, _request: &[u8]) -> io::Result<Vec<u8>> {
    Err(io::Error::other("hook sockets require unix"))
}

/// Прочитанный кадр с проверенной длиной и контрольной суммой.
#[cfg(unix)]
struct Frame {
    kind: u8,
    payload: Vec<u8>,
}

#[cfg(unix)]
fn read_frame<R: Read>(
    reader: &mut R,
    config: &HookConfig,
    deadline: Instant,
) -> io::Result<Frame> {
    let mut header = [0_u8; wire::HEADER_LEN];
    read_exact(reader, &mut header, deadline)?;
    let header = wire::decode_header(&header)?;
    if header.length > config.max_frame() {
        return Err(invalid("hook frame exceeds the configured limit"));
    }
    let mut payload = vec![0_u8; header.length];
    read_exact(reader, &mut payload, deadline)?;
    wire::verify_payload(&header, &payload)?;
    Ok(Frame {
        kind: header.kind,
        payload,
    })
}

#[cfg(unix)]
fn read_exact<R: Read>(reader: &mut R, buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
    let mut filled = 0;
    while filled < buffer.len() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "hook deadline exceeded",
            ));
        }
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => return Err(invalid("hook closed the connection")),
            Ok(count) => filled += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(unix)]
fn write_all<W: Write>(writer: &mut W, buffer: &[u8], deadline: Instant) -> io::Result<()> {
    let mut written = 0;
    while written < buffer.len() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "hook deadline exceeded",
            ));
        }
        match writer.write(&buffer[written..]) {
            Ok(0) => return Err(invalid("hook closed the connection")),
            Ok(count) => written += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    writer.flush()
}

#[cfg(unix)]
fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
