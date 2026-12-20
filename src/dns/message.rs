//! Кодирование и разбор DNS-сообщений RFC 1035 без внешних зависимостей.
//!
//! Поддержаны только записи, нужные маршрутизации почты: A, AAAA, CNAME и MX.
//! Неизвестные записи пропускаются, но их длина обязана сходиться с пакетом.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};

pub const TYPE_A: u16 = 1;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_MX: u16 = 15;
pub const TYPE_AAAA: u16 = 28;
pub const CLASS_IN: u16 = 1;

const HEADER_BYTES: usize = 12;
const MAX_LABEL_BYTES: usize = 63;
const MAX_NAME_BYTES: usize = 255;
const MAX_POINTER_JUMPS: usize = 16;
const FLAG_RESPONSE: u16 = 0x8000;
const FLAG_TRUNCATED: u16 = 0x0200;
const RCODE_MASK: u16 = 0x000f;
pub const RCODE_NXDOMAIN: u16 = 3;

/// Данные одной поддержанной записи ответа.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordData {
    A(Ipv4Addr),
    Aaaa(Ipv6Addr),
    Cname(String),
    Mx { preference: u16, exchange: String },
    Other,
}

/// Одна запись раздела ответов.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub name: String,
    pub ttl: u32,
    pub data: RecordData,
}

/// Разобранный ответ резолвера.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    pub id: u16,
    pub truncated: bool,
    /// Код ответа: ноль означает успех, `RCODE_NXDOMAIN` означает пустой ответ.
    pub rcode: u16,
    pub answers: Vec<Record>,
}

/// Кодирует рекурсивный запрос одного имени и типа.
pub fn encode_query(id: u16, name: &str, qtype: u16) -> io::Result<Vec<u8>> {
    let mut packet = Vec::with_capacity(HEADER_BYTES + name.len() + 6);
    packet.extend_from_slice(&id.to_be_bytes());
    packet.extend_from_slice(&0x0100_u16.to_be_bytes());
    packet.extend_from_slice(&1_u16.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    encode_name(&mut packet, name)?;
    packet.extend_from_slice(&qtype.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    Ok(packet)
}

/// Разбирает ответ и отвергает пакет чужого запроса.
pub fn decode_response(packet: &[u8], expected_id: u16) -> io::Result<Response> {
    let header = packet
        .get(..HEADER_BYTES)
        .ok_or_else(|| invalid("dns packet is shorter than header"))?;
    let id = u16::from_be_bytes([header[0], header[1]]);
    if id != expected_id {
        return Err(invalid("dns response id mismatch"));
    }
    let flags = u16::from_be_bytes([header[2], header[3]]);
    if flags & FLAG_RESPONSE == 0 {
        return Err(invalid("dns packet is not a response"));
    }
    let questions = u16::from_be_bytes([header[4], header[5]]);
    let answers = u16::from_be_bytes([header[6], header[7]]);
    let mut offset = HEADER_BYTES;
    for _ in 0..questions {
        let (_, next) = read_name(packet, offset)?;
        offset = next
            .checked_add(4)
            .ok_or_else(|| invalid("dns question overflow"))?;
        if offset > packet.len() {
            return Err(invalid("dns question is truncated"));
        }
    }
    let mut records = Vec::with_capacity(usize::from(answers));
    for _ in 0..answers {
        let (name, next) = read_name(packet, offset)?;
        let fixed = packet
            .get(next..next + 10)
            .ok_or_else(|| invalid("dns record header is truncated"))?;
        let rtype = u16::from_be_bytes([fixed[0], fixed[1]]);
        let ttl = u32::from_be_bytes([fixed[4], fixed[5], fixed[6], fixed[7]]);
        let rdlength = usize::from(u16::from_be_bytes([fixed[8], fixed[9]]));
        let rdata = next + 10;
        let end = rdata
            .checked_add(rdlength)
            .ok_or_else(|| invalid("dns record length overflow"))?;
        if end > packet.len() {
            return Err(invalid("dns record data is truncated"));
        }
        let data = decode_record_data(packet, rtype, rdata, rdlength)?;
        records.push(Record { name, ttl, data });
        offset = end;
    }
    Ok(Response {
        id,
        truncated: flags & FLAG_TRUNCATED != 0,
        rcode: flags & RCODE_MASK,
        answers: records,
    })
}

/// Декодирует данные записи по её типу.
fn decode_record_data(
    packet: &[u8],
    rtype: u16,
    rdata: usize,
    rdlength: usize,
) -> io::Result<RecordData> {
    match (rtype, rdlength) {
        (TYPE_A, 4) => {
            let bytes = &packet[rdata..rdata + 4];
            Ok(RecordData::A(Ipv4Addr::new(
                bytes[0], bytes[1], bytes[2], bytes[3],
            )))
        }
        (TYPE_AAAA, 16) => {
            let bytes = &packet[rdata..rdata + 16];
            let mut octets = [0_u8; 16];
            octets.copy_from_slice(bytes);
            Ok(RecordData::Aaaa(Ipv6Addr::from(octets)))
        }
        (TYPE_CNAME, _) => {
            let (target, _) = read_name(packet, rdata)?;
            Ok(RecordData::Cname(target))
        }
        (TYPE_MX, length) if length >= 3 => {
            let preference = u16::from_be_bytes([packet[rdata], packet[rdata + 1]]);
            let (exchange, _) = read_name(packet, rdata + 2)?;
            Ok(RecordData::Mx {
                preference,
                exchange,
            })
        }
        _ => Ok(RecordData::Other),
    }
}

/// Кодирует имя в последовательность длинных меток.
fn encode_name(packet: &mut Vec<u8>, name: &str) -> io::Result<()> {
    let trimmed = name.trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > MAX_NAME_BYTES {
        return Err(invalid("dns name is empty or too long"));
    }
    let mut total = 1;
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > MAX_LABEL_BYTES {
            return Err(invalid("dns label is empty or too long"));
        }
        total += label.len() + 1;
        if total > MAX_NAME_BYTES {
            return Err(invalid("dns name is too long"));
        }
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
    Ok(())
}

/// Читает имя с учётом указателей сжатия и возвращает смещение после имени.
fn read_name(packet: &[u8], start: usize) -> io::Result<(String, usize)> {
    let mut labels: Vec<&str> = Vec::new();
    let mut offset = start;
    let mut after = None;
    let mut jumps = 0;
    loop {
        let byte = *packet
            .get(offset)
            .ok_or_else(|| invalid("dns name is truncated"))?;
        match byte & 0xc0 {
            0x00 => {
                offset += 1;
                if byte == 0 {
                    break;
                }
                let length = usize::from(byte);
                let end = offset
                    .checked_add(length)
                    .ok_or_else(|| invalid("dns label length overflow"))?;
                let label = packet
                    .get(offset..end)
                    .ok_or_else(|| invalid("dns label is truncated"))?;
                labels
                    .push(std::str::from_utf8(label).map_err(|_| invalid("dns name is not utf8"))?);
                offset = end;
            }
            0xc0 => {
                let low = *packet
                    .get(offset + 1)
                    .ok_or_else(|| invalid("dns pointer is truncated"))?;
                if after.is_none() {
                    after = Some(offset + 2);
                }
                jumps += 1;
                if jumps > MAX_POINTER_JUMPS {
                    return Err(invalid("dns compression loop"));
                }
                offset = (usize::from(byte & 0x3f) << 8) | usize::from(low);
            }
            _ => return Err(invalid("dns label type is not supported")),
        }
    }
    Ok((labels.join("."), after.unwrap_or(offset)))
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
#[path = "message_tests.rs"]
mod tests;
