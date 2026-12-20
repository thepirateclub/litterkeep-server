//! Суммарный размер сообщений одной учётной записи для персональной квоты.

use super::{Store, folders};
use std::fs;
use std::io;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

impl Store {
    /// Складывает октетные размеры всех сообщений всех папок учётной записи.
    ///
    /// Квота считается по владельцу, а не по папке: сообщение, разложенное
    /// Sieve в несколько папок, учитывается в каждой из них. Размеры blob-ов
    /// неизменяемы, поэтому сумма кэшируется по отпечатку набора записей и
    /// пересчитывается только когда набор записей ящика изменился.
    pub fn account_usage(&mut self, account: &str) -> io::Result<u64> {
        let names = self.folders.list(account)?;
        let mut fingerprint = FNV_OFFSET;
        let mut blobs = Vec::new();
        for folder in names {
            let mailbox = folders::storage_key(account, &folder);
            let Some(records) = self.entries.get(&mailbox) else {
                continue;
            };
            for record in records {
                fingerprint = mix(fingerprint, &mailbox);
                fingerprint = mix(fingerprint, &record.name);
                blobs.push(record.name.clone());
            }
        }
        if let Some((cached, usage)) = self.usage_cache.get(account)
            && *cached == fingerprint
        {
            return Ok(*usage);
        }
        let mut total = 0_u64;
        for name in &blobs {
            let length = fs::metadata(self.root.join("blobs").join(name))?.len();
            total = total
                .checked_add(length)
                .ok_or_else(|| io::Error::other("account usage overflow"))?;
        }
        self.usage_cache
            .insert(account.to_owned(), (fingerprint, total));
        Ok(total)
    }
}

/// Смешивает строку в отпечаток FNV-1a 64.
fn mix(mut state: u64, value: &str) -> u64 {
    for byte in value.as_bytes() {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV_PRIME);
    }
    state ^ 0xff
}
