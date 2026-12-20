//! Долговечные RFC 5464 metadata entries одного mailbox.

use super::folder_cursor::{Cursor, short};
use super::folders;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const MAGIC: [u8; 4] = *b"LKMD";
const VERSION: u16 = 1;
const COMMIT: u32 = 0x4d44_5441;

/// Предел имени entry, объявленный сервером.
pub const MAX_ENTRY_LENGTH: usize = 255;
/// Предел значения entry, объявленный сервером.
pub const MAX_VALUE_LENGTH: usize = 4096;
/// Число entry одного mailbox, включая удалённые в журнале.
const MAX_ENTRIES_PER_MAILBOX: usize = 64;

/// RFC 5464: entry принадлежит /private/ или /shared/ и не содержит wildcard.
pub fn validate_entry(entry: &str) -> io::Result<()> {
    let prefix = entry.starts_with("/private/") || entry.starts_with("/shared/");
    let clean = entry.len() <= MAX_ENTRY_LENGTH
        && !entry.ends_with('/')
        && !entry.contains("//")
        && entry
            .bytes()
            .all(|byte| (0x20..=0x7e).contains(&byte) && byte != b'*' && byte != b'%');
    match prefix && clean {
        true => Ok(()),
        false => Err(folders::invalid("invalid metadata entry name")),
    }
}

#[derive(Debug)]
pub(super) struct MetadataCatalog {
    root: PathBuf,
    accounts: HashMap<String, HashMap<String, BTreeMap<String, Vec<u8>>>>,
}

impl MetadataCatalog {
    pub(super) fn load(store_root: &Path) -> io::Result<Self> {
        let root = store_root.join("metadata");
        fs::create_dir_all(&root)?;
        let mut accounts = HashMap::new();
        let files = super::file_key::entries(&root, super::file_key::FileKind::Metadata)?;
        for (account, path) in files {
            folders::validate_account(&account)?;
            accounts.insert(account, read(&path)?);
        }
        Ok(Self { root, accounts })
    }

    /// Возвращает запрошенные entry в порядке запроса, пропуская отсутствующие.
    pub(super) fn get(
        &self,
        account: &str,
        mailbox: &str,
        entries: &[String],
    ) -> io::Result<Vec<(String, Vec<u8>)>> {
        folders::validate_account(account)?;
        let stored = self
            .accounts
            .get(account)
            .and_then(|mailboxes| mailboxes.get(mailbox));
        let mut values = Vec::with_capacity(entries.len());
        for entry in entries {
            validate_entry(entry)?;
            if let Some(value) = stored.and_then(|map| map.get(entry)) {
                values.push((entry.clone(), value.clone()));
            }
        }
        Ok(values)
    }

    /// Записывает или удаляет entry одного mailbox одним durable frame.
    pub(super) fn set(
        &mut self,
        account: &str,
        mailbox: &str,
        entry: &str,
        value: Option<&[u8]>,
    ) -> io::Result<()> {
        folders::validate_account(account)?;
        folders::validate_name(mailbox)?;
        validate_entry(entry)?;
        if value.is_some_and(|bytes| bytes.len() > MAX_VALUE_LENGTH) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "metadata value is too long",
            ));
        }
        let mailboxes = self.accounts.entry(account.to_owned()).or_default();
        let entries = mailboxes.entry(mailbox.to_owned()).or_default();
        if value.is_some()
            && !entries.contains_key(entry)
            && entries.len() >= MAX_ENTRIES_PER_MAILBOX
        {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "metadata entry limit reached",
            ));
        }
        append(&self.root, account, mailbox, entry, value)?;
        match value {
            Some(bytes) => {
                entries.insert(entry.to_owned(), bytes.to_vec());
            }
            None => {
                entries.remove(entry);
            }
        }
        Ok(())
    }
}

fn read(path: &Path) -> io::Result<HashMap<String, BTreeMap<String, Vec<u8>>>> {
    let bytes = fs::read(path)?;
    let mut cursor = Cursor::new(&bytes);
    let mut mailboxes: HashMap<String, BTreeMap<String, Vec<u8>>> = HashMap::new();
    while cursor.remaining() > 0 {
        let start = cursor.position();
        match decode(&mut cursor, start) {
            Ok((mailbox, entry, value)) => {
                let entries = mailboxes.entry(mailbox).or_default();
                match value {
                    Some(bytes) => {
                        entries.insert(entry, bytes);
                    }
                    None => {
                        entries.remove(&entry);
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                let file = OpenOptions::new().write(true).open(path)?;
                file.set_len(start as u64)?;
                file.sync_all()?;
                break;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(mailboxes)
}

fn append(
    root: &Path,
    account: &str,
    mailbox: &str,
    entry: &str,
    value: Option<&[u8]>,
) -> io::Result<()> {
    let mailbox_bytes = mailbox.as_bytes();
    let entry_bytes = entry.as_bytes();
    let value_bytes = value.unwrap_or_default();
    let mailbox_length = u16::try_from(mailbox_bytes.len())
        .map_err(|_| folders::invalid("metadata mailbox name limit"))?;
    let entry_length =
        u16::try_from(entry_bytes.len()).map_err(|_| folders::invalid("metadata entry limit"))?;
    let value_length =
        u32::try_from(value_bytes.len()).map_err(|_| folders::invalid("metadata value limit"))?;
    let mut frame =
        Vec::with_capacity(29 + mailbox_bytes.len() + entry_bytes.len() + value_bytes.len());
    frame.extend_from_slice(&MAGIC);
    frame.extend_from_slice(&VERSION.to_be_bytes());
    frame.push(u8::from(value.is_some()));
    frame.extend_from_slice(&mailbox_length.to_be_bytes());
    frame.extend_from_slice(mailbox_bytes);
    frame.extend_from_slice(&entry_length.to_be_bytes());
    frame.extend_from_slice(entry_bytes);
    frame.extend_from_slice(&value_length.to_be_bytes());
    frame.extend_from_slice(value_bytes);
    frame.extend_from_slice(&folders::checksum(&frame).to_be_bytes());
    frame.extend_from_slice(&COMMIT.to_be_bytes());
    let path = super::file_key::prepare(root, account, super::file_key::FileKind::Metadata)?;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    file.write_all(&frame)?;
    file.sync_all()?;
    let directory = path.parent().unwrap_or(root);
    super::file_key::sync_key_directory(root, directory)
}

fn decode(cursor: &mut Cursor<'_>, start: usize) -> io::Result<(String, String, Option<Vec<u8>>)> {
    let magic = cursor.take::<4>()?;
    let version = u16::from_be_bytes(cursor.take::<2>()?);
    let present = match u8::from_be_bytes(cursor.take::<1>()?) {
        0 => false,
        1 => true,
        _ => return Err(folders::invalid("unknown metadata operation")),
    };
    if (magic, version) != (MAGIC, VERSION) {
        return Err(folders::invalid("unsupported metadata frame"));
    }
    let mailbox_length = usize::from(u16::from_be_bytes(cursor.take::<2>()?));
    if mailbox_length > folders::MAX_NAME {
        return Err(folders::invalid("metadata mailbox name limit"));
    }
    let mailbox = std::str::from_utf8(cursor.take_slice(mailbox_length)?)
        .map_err(|_| folders::invalid("metadata mailbox is not utf8"))?
        .to_owned();
    folders::validate_name(&mailbox)?;
    let entry_length = usize::from(u16::from_be_bytes(cursor.take::<2>()?));
    if entry_length > MAX_ENTRY_LENGTH {
        return Err(folders::invalid("metadata entry limit"));
    }
    let entry = std::str::from_utf8(cursor.take_slice(entry_length)?)
        .map_err(|_| folders::invalid("metadata entry is not utf8"))?
        .to_owned();
    validate_entry(&entry)?;
    let value_length = u32::from_be_bytes(cursor.take::<4>()?) as usize;
    if value_length > MAX_VALUE_LENGTH {
        return Err(folders::invalid("metadata value limit"));
    }
    let value = cursor.take_slice(value_length)?.to_vec();
    let checksum_position = cursor.position();
    let expected = u64::from_be_bytes(cursor.take::<8>()?);
    let commit = u32::from_be_bytes(cursor.take::<4>()?);
    let protected = cursor
        .bytes
        .get(start..checksum_position)
        .ok_or_else(short)?;
    match (expected == folders::checksum(protected), commit == COMMIT) {
        (true, true) => Ok((
            mailbox,
            entry,
            match present {
                true => Some(value),
                false => None,
            },
        )),
        _ => Err(folders::invalid("invalid metadata frame trailer")),
    }
}
