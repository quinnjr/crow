# Encrypted key-value store for web storage

Date: 2026-12-12. Branch: `feature/kv-store-spike`.

## Question

Can `localStorage` and `sessionStorage` move from SQLite to a faster key-value
store that is encrypted at rest with post-quantum cryptography, stays small on
disk, and needs no SQLite compatibility? Is an existing store good enough, or
does a multi-process browser call for our own?

## Answer

Yes, with an existing engine: [redb](https://github.com/cberner/redb), under a
small layer of ours (`src/storage/kv`) that batches and encrypts.

A custom engine would not pay off, because the access pattern is simple:

- Only the main process opens the store. Content processes send messages to the
  one `WebStorageManager` thread, so there is no contention between processes.
- Reads never reach the store after an origin is first loaded: the manager
  keeps each origin in memory.
- `sessionStorage` is only ever in memory, before and after this change.

What is left is loading an origin once and saving changes. Crash recovery is the
hard part of that, and redb has it. If content processes should one day read the
store directly, redb 5 also has multi-process modes (`SingleWriter`, `MultiWriter`).

## Measurements

Release build, tmpfs, medians in microseconds, on a machine under heavy load
from other work, so only large differences mean anything. "SQLite" is the
engine that this replaces. The other engines write once per `setItem`.

| Engine | `set`, 100 B | `set`, 4 KiB | 2000 × 100 B on disk | 64 KiB value rewritten 2000 times |
|---|---|---|---|---|
| SQLite, plaintext | 31 | 34 | 484 KiB | 140 KiB |
| fjall 3.1, AES-256-GCM | 0.8 | 3.3 | 392 KiB | 128 MiB |
| redb 5.0, XChaCha20, fsync each | 21 | 28 | 564 KiB | not run |
| **This design** (redb, batched) | **0.07** | **0.6** | **408 KiB** | **44 KiB** |

1000 values of 4 KiB take 8.1 MiB of random text (SQLite: 8.3 MiB) and 1.0 MiB of
JSON-like text, because of compression.

On the ext4 disk, with other jobs saturating it, an fsync per write cost 83 ms at
the median, and SQLite's 99th percentile for 4 KiB values was 72 ms.

Loading is the one thing that is slower: 0.9 ms with opening the store, against
0.5 ms, for 2000 entries of 100 bytes. It happens once per origin and session.

fjall was rejected because it only rotates its journal past 64 MB, which is a
constant in its source. A page that saves its state often would cost a profile
over 64 MB. Its native cost per write is lower than redb's, but batching makes
that irrelevant. heed (LMDB) and RocksDB were not measured: both
add C or C++ to the build, and LMDB needs a fixed maximum size.

## Design

`setItem` updates the manager's memory and records the change. A writer thread
takes all changes about once a second, compresses (LZ4) and encrypts them, and
commits them in one transaction that is synced to the disk. Closing the store
commits the rest, and compacts the file if it is over four times the size of
what it holds, plus 1 MiB. A lower bar would compact on almost every close:
values a little over half a page still take a page each, and the first commit
after a compaction grows the file to about twice its size again.

A crash can therefore lose about a second of changes, but never leaves the store
inconsistent. Chrome and Firefox also delay `localStorage` writes.

### Encryption

```
OS credential store: ML-KEM-768 private key
  └─ opens kv/key.pq: random 256-bit data key (ML-KEM-768 + AES-256-GCM)
       └─ HKDF-SHA256, per origin: entry key, tag key, origin tag
            └─ kv/store.redb: origin tag | hash of key → nonce | AES-256-GCM(entry)
```

- ML-KEM wraps one data key, not each entry. A KEM ciphertext per entry would add
  1088 bytes to each and gain nothing: AES-256 is itself considered safe against
  quantum computers, and an entry is only as safe as the private key either way.
- It seals the key with the same code as the cookie jar
  (`cookie_jar_crypto::seal_for`), under a keyring entry of its own. That
  entry is named by a random id in `kv/key.id`, not by the profile's path as
  the cookie jar's is, so a profile that is moved keeps its storage. A
  copy of a profile is told from a moved one by `kv/key.owner`, the path the
  key was claimed for: when that profile still exists with the same id, the
  copy gets an id and key of its own when it is first opened, so that deleting
  one profile does not take the other's key (but see below).
- Only one process opens the store: it holds a lock on `kv.lock`, beside the
  `kv` directory so that the directory can be moved aside on Windows, for as long
  as it has it open. Where the file system has no locks, the store is not
  opened and `localStorage` lasts only for the session. redb would go on
  without a lock there, and two processes writing the store at once could ruin
  it, which is worse than not keeping it. A lock of our own without the file
  system's help (a directory naming its owner) was tried, but taking over one
  left by a process that stopped can't be made safe without more machinery
  than such file systems are worth.
- A copy of a profile is only told apart while the profile it was copied from
  is where it was. If that one is moved before the copy is first opened, both
  keep the same key, and deleting either with `delete_key` takes it from the
  other. The same goes for deleting the original before the copy is first
  opened.
- The store's private keys are read from the credential store when it is
  opened, and kept in memory while it is, as the data key is. Requests to clear
  sites that another process queues are read with them, so the storage thread
  never waits on the credential store, which may be locked by then.
- AES-256-GCM was about three times as fast as XChaCha20-Poly1305 here. Its
  96-bit random nonces are safe for 2³² writes per key, and each origin has its
  own key, so a hostile origin can only wear out its own.
- The disk key is authenticated, so entries can't be swapped.

Not hidden: the number of entries, their compressed sizes, and which belong to
the same origin. Compression lets someone who can both watch file sizes and
choose part of a value learn about the rest of that value. Not prevented, by
someone who can write to the profile: restoring an older copy of the whole
store, or of single entries, and removing entries. Each entry is bound to its
namespace and key, not to the rest of the store.

### When the key is not available

As for the cookie jar: without a credential store, or if it is locked,
`localStorage` lasts for the session and what is on disk is left alone. The
store starts opening when the storage thread starts, and the first use of
`localStorage` waits for it, until five seconds after the start. If it has not
opened by then, as while the user is asked to unlock their keyring, it is not
used for the rest of the session even if it opens later: what pages wrote
meanwhile can't be merged with what is on disk without overwriting values they
never read, or going over the quota. A store
that can never be read again (no key for it, corrupt) is moved aside to
`kv.unreadable-*`.

Clearing a site's data still has to work then. The store keeps the public half
of its ML-KEM key in `kv/public.key`, and a request to clear sites is sealed to
it in `kv/pending/`, which needs no keyring. The next session that opens the
store carries the requests out before anything is read or written, and removes them once
that is on the disk. A request is recorded as carried out in the same commit as
its clear, so it is never carried out twice.

When it is another process that holds the store, that process carries out the
new request before it handles its next storage message. What it wrote to those
sites before it saw the request is cleared too. The request is carried out as
soon as it is seen, and only once, so values are not stamped with the time
they were set: an earlier version did that, to keep what was written after a
request that was carried out late, and the bookkeeping it needed was the source
of most of the bugs found in review.

A store whose previous key (that of the profile it was copied from) is locked
is not opened until it can be read, since requests sealed to that key would
otherwise be lost.

If an origin's entries can't be read, the origin counts as unread, not as
empty: it is read again on next use, and `setItem` fails as if over quota
until then, so the quota can't be bypassed.

## Not covered

- **IndexedDB** still uses SQLite. It needs ordered key ranges and indexes, which
  hashed keys can't give. It could use redb with its keys encrypted by page
  instead of by entry, through redb's `StorageBackend` trait.
- The **client storage registry** is relational and stays on SQLite.
