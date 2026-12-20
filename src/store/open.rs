//! Открытие store и восстановление всех долговечных индексов.

use super::{platform_writer_lock::open_writer_lock, *};

impl Store {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        Self::open_with_quota(root.as_ref(), crate::limits::current().blob_quota)
    }

    /// Открывает store с явным budget для граничных тестов квоты.
    pub(super) fn open_with_quota(root: &Path, quota_limit: u64) -> io::Result<Self> {
        let root = root.to_path_buf();
        fs::create_dir_all(&root)?;
        format::ensure(&root)?;
        for directory in [
            "blobs",
            "mailboxes",
            "journal",
            "folders",
            "subscriptions",
            "metadata",
            "sieve",
        ] {
            fs::create_dir_all(root.join(directory))?;
        }
        durability::sync_directory(&root)?;
        let lock = open_writer_lock(&root.join("writer.lock"))?;
        recovery::recover(&root)?;
        let committed = commit_log::committed(&root.join("journal/transactions.log"))?;
        let smtp_dsn_envelopes = smtp_dsn_journal::load(&root, &committed.ids)?;
        let dsn_report_transactions = dsn_report_journal::load(&root, &committed.ids)?;
        let dsn_success_report_transactions =
            dsn_success_report_journal::load(&root, &committed.ids)?;
        let mut dsn_success_notices = dsn_success_journal::load(&root, &committed.ids)?;
        dsn_success_notices.retain(|notice| {
            let report_key = crate::queue::DsnSuccessReportKey {
                source_transaction_id: notice.transaction_id,
                recipient_index: notice.recipient_index,
            };
            !dsn_success_report_transactions.contains_key(&report_key)
        });
        sieve_diagnostics::recover(&root)?;
        vacation_suppression::recover(&root)?;
        let vacation_history = vacation_suppression::load(&root, &committed.ids)?;
        let queue = crate::queue::Queue::open(root.join("queue"))?;
        let outbound_transactions = queue.owned_transaction_ids()?;
        let recovered = mailbox_state::load(&root, &committed, &outbound_transactions)?;
        let mut entries = recovered.entries;
        let flags = flags::load(&root, &entries)?;
        expunges::load(&root, &mut entries, &committed)?;
        let recent = recent::load(&root, &committed)?;
        let blob_quota = Quota::load(&root.join("blobs"), quota_limit)?;
        let folders = folders::FolderCatalog::load(&root)?;
        let subscriptions = subscriptions::SubscriptionCatalog::load(&root)?;
        let metadata = metadata::MetadataCatalog::load(&root)?;
        let sieve_scripts = sieve_scripts::SieveCatalog::load(&root)?;
        let next_transaction_id = recovered
            .maximum_transaction_id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("transaction id exhausted"))?;
        Ok(Self {
            root,
            _writer_lock: lock,
            next_uids: recovered.next_uids,
            entries,
            flags,
            recent,
            folders,
            subscriptions,
            metadata,
            sieve_scripts,
            vacation_history,
            queue,
            smtp_dsn_envelopes,
            dsn_report_transactions,
            dsn_success_notices,
            dsn_success_report_transactions,
            committed_transactions: committed.ids,
            next_transaction_id,
            blob_quota,
            usage_cache: HashMap::new(),
            write_state: WriteState::Writable,
            #[cfg(test)]
            failpoint: None,
        })
    }
}
