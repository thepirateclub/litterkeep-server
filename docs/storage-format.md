# Storage format

> **About this document.** Filesystem storage format: journals, blob publication, UIDs and crash recovery.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

The root directory is marked `litterkeep-store-v2`. An unknown or unmarked
directory containing mail data is rejected; there is no automatic guessing of an
older format.

The registry lives next to the store in `<data-dir>/registry/` and is not part of
the Store journals. Each record is a strict versioned file: header
`litterkeep-registry v1`, kind extension `.domain`, `.account` or `.alias`, a
hex-encoded record key and a checksum, at most 4096 bytes. Publication goes
through a temporary file, sync, atomic rename and a directory sync. An unknown
field, a duplicate or a broken checksum rejects the whole file. The registry is
edited offline, so a running server keeps its snapshot.

An immutable message blob is published through a temporary file, `fsync`, an
atomic rename and a directory sync. Mailbox links, flags, folders, subscriptions,
Recent, Sieve, diagnostics, the queue and global transaction commits use framed
append-only journals. A fully invalid frame counts as corruption; an incomplete
tail is safely truncated. A mailbox link becomes visible only after the global
commit.

RFC 5464 metadata entries live under `metadata/` of the store root, one
append-only journal per account with magic `LKMD`, version 1 and a commit
record. Entry names are limited to 255 octets under `/private/` or `/shared/`,
values to 4096 octets, and a mailbox keeps at most 64 entries in the journal,
including deleted ones. Maildir and mailcow imports keep their resume journals
in `<data-dir>/imports/<id>.journal`.

A UID is monotonic within a mailbox and is never reused after EXPUNGE. COPY
shares an immutable blob; MOVE publishes the destination and the source tombstone
in one transaction. A pending outbound delivery stays the owner of the blob until
the terminal transition.

`check` takes the exclusive Store lock, performs recovery and reads every
referenced blob. Orphans are only counted. `backup` requires a stopped writer,
excludes the runtime lock and locator, syncs the copy and runs the checker.
`restore` writes a backup into a missing or empty destination only and runs the
checker on the result.

---

[Documentation navigation](README.md) · [Project status](../STATUS.md) · [README](../README.md)
