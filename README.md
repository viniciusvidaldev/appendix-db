# appendix

A small append-only key-value store in Rust. Bitcask-style: writes go to the
end of a log, an in-memory hash index maps keys to value offsets, and reads
seek straight to the offset. Built as a learning project.

## Quick start

```rust
use appendix::Appendix;

let db = Appendix::open("data/my.db")?;

db.set("user", b"alice")?;
let value = db.get("user");          // Some(b"alice".to_vec())
db.delete("user")?;
db.compact()?;                       // optional; runs automatically too
```

## API

```rust
Appendix::open(path) -> Result<Appendix>
db.get(key: &str)         -> Option<Vec<u8>>
db.set(key: &str, value: &[u8]) -> Result<()>
db.delete(key: &str)      -> Result<()>
db.compact()              -> Result<()>
```

Limits: keys up to 65535 bytes, values up to 4 GiB.

## Examples

```
cargo run --example basic
cargo run --example persistence
cargo run --example concurrent
cargo run --example compaction
```

## On-disk format

Each record is appended as:

```
[crc32c 4][type 1][key_len 2][value_len 4][key][value]
```

`type` is `0x01` for a set and `0x02` for a tombstone. The CRC covers
everything after itself. `sync_data` is called after every user-facing
append; batch paths like compaction amortize one fsync across the whole
rewrite.

## Design notes

**Open.** The file is replayed from the start. Each valid record updates the
in-memory index; the first record that fails CRC, runs past EOF, or has an
unknown type marks the end of the good prefix. The writer is truncated to
that offset, so a torn tail from a previous crash is discarded.

**Reads.** `JournalReader` uses positional reads (`pread` on Unix via
`read_exact_at`), so concurrent readers don't share a seek cursor. The
index and the reader handle each live behind an `RwLock`, so `get` calls
proceed in parallel under the read guard; compaction takes the write side
briefly to swap the reader over to the freshly-rewritten file.

**Writes.** A single `Mutex<JournalWriter>` serializes appends. Lock order is
always writer → index, which matches `compact()` so the two can't deadlock.

**Compaction.** Sorts the live index by source offset so reads walk the
source file sequentially, copies each value into `<path>.compact`, fsyncs
the new file once at the end, renames over the original, and fsyncs the
parent directory so the rename is durable. Auto-triggered after a write
when the file is at least 1 MiB and live bytes are less than 50% of file
size.

## Non-goals

No transactions, no range scans, no concurrent writers, no networking. The
index is fully in memory, so total key size has to fit in RAM.
