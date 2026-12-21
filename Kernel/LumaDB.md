# LumaDB 1.2

LumaDB is the embedded database in the experimental LumaOS ARM64 kernel. Its Rust [storage engine](vault/lumadb.rs) and [disk protocol](vault/lumadb/log.rs) use the encrypted LumaFS volume and VirtIO driver. The [command handler](agent/database.rs) serves both the desktop and the Luma prompt. Database commands bypass the planner and automatic learning. The exFAT demonstration disk has no database.

Open **System → My device** for usage or type `db stats` in Luma. The bar counts **records**, including history, app state and LumaFLY memory. To try the database, put a value, change it and read its history. **Back up the complete stopped guest image before the first desktop or terminal launch.** The launcher automatically [upgrades older encrypted images](LumaDB-Volumes.md) even if you only read data. Keep the original for use with older kernels.

![LumaDB status and System in the ARM64 guest](../Desktop/LumaDB-1.2.png)

| What to do | Where to start |
|---|---|
| Inspect local data | `db help`, `db stats`, `db list` |
| Save a form or list | [LumaScript windows](LumaDB-Apps.md) |
| Find related entries | [Bilingual search](LumaDB-Search.md) |
| Check personal memories | [LumaFLY](LumaFLY.md) |
| Keep history | `db snapshot` prevents automatic compaction until `db release`. |
| Reclaim space | Review history first. `db compact async` schedules a background copy. `db maintenance` shows progress. |

## 1.2 · Background compaction

The [maintenance worker](vault/lumadb/maintenance.rs) runs on expanded encrypted volumes. A commit or snapshot release starts a job once the current allocation is at least 75% occupied and at least 25% of its records can be reclaimed. At the logical limit even one obsolete record can trigger it. A snapshot prevents the switch. Taking a snapshot during copying or verification cancels the job. Pending DMA completes before the kernel reuses its buffers.

```text
db stats
db compact async
db maintenance
db maintenance timing
```

Use the second command to request an early pass. It returns after scheduling. `db compact` and `db compact delete KEY` retain their explicit synchronous behavior. Both refuse a conflicting job. **Compaction permanently drops obsolete versions at the starting position.** On publication the epoch changes and old change cursors expire. Use `db changes` for the new baseline. A public transaction can remain staged across publication.

| Phase | Meaning |
|---|---|
| 0 | Idle |
| 1 | Copy the live records at the start of the job |
| 2 | Flush, authenticate and index the copy. Catch up with new commits |
| 3 | Erase retired or cancelled RAM in small steps |

`scanned` counts source rows visited. `copied` counts rows packed for the destination. `target` is the current pass boundary. `epoch` changes after a successful switch.

Timing counters cover the current or most recent job. `max_us` is the longest timed worker step and `switch_us` measures final publication. They exclude the time between polls of asynchronous I/O. `replayed` counts records committed after the initial cut and included in the replacement. `read_us`, `write_us` and `flush_us` report the slowest individual synchronous VirtIO requests, including those from publication. A console command can involve several such requests.

### What keeps reads and writes available

1. CPU 0 freezes a visibility bitmap of at most 257 KiB and marks the live private records. The old bank remains authoritative. Its log keeps accepting normal durable writes, including LumaFLY and app data. A delete ahead of the scanner cannot erase its own base row from the frozen set.
2. The console and desktop event loops alternate input and maintenance. One copy step examines up to 1,024 source rows and seals up to 128 retained rows. The [VirtIO driver](storage.rs) has separate descriptors for foreground and background requests. A pending transfer can span commands. Neither copying nor verification holds a lock for the duration of a bank scan.
3. After the write barrier, the worker reads the other bank back in blocks, authenticates the chain against the final tag held in memory and builds the hash and vector indexes separately. Any later records are copied in commit order in a further pass. Short final passes get additional turns between input bytes so continuous typing or pipelined commands need no idle interval.
4. Only when the replacement includes every acknowledged write does CPU 0 check the current volume, both old heads and the new tail, then durably publish two heads and select the new memory view. A crash before publication leaves the source authoritative. Once the first valid higher-serial head is durable, recovery can use the complete new bank. The former RAM copy is erased incrementally.
5. The kernel remains a single writer. A worker step, the fixed-size head checks and two synchronous head flushes can add latency. Progress depends on the event loop, the shared device and available space. This is a cooperative background job with asynchronous block transfers. It offers no hard real-time bound. An unrelated long-running kernel operation can delay it.

### Growth and reserve

The [sparse disk](LumaDB-Volumes.md) starts at 2,032 records, grows to 4,096 and doubles to a logical quota of 2,097,152. Each bank has an additional 2,032 physical slots for acknowledged writes that will fit after reclamation. These use the existing disk layout. During reserve use `db stats` can show up to 2,099,184 physical slots while the logical maximum stays unchanged. After a crash the kernel reads the committed tail and reschedules an unpinned job. A write can fail if all physical slots are occupied, a snapshot prevents reclamation or the live data plus the requested batch exceed the quota. See [handling a full log](#handling-a-full-log).

Expanded banks address a sparse hash table sized for the final quota, avoiding a foreground rehash at each growth boundary. Slots pair a 42-bit fingerprint with a 22-bit record number. A possible hit still needs an exact key comparison. Both banks have [independent vector indexes](LumaDB-Search.md). A prefix directory speeds up word lookup and short queries clear only their used scratch space.

### Reproduce the large-volume tests

Use disposable images with enough free space for both banks. The fixture build adds only test commands. It generates short `row.N` keys in the guest and submits up to 4,096 rows at a time through the encrypted log. Ordinary console transactions still accept up to 16 distinct keys. The linear build is an exhaustive reference using the same scorer. The last build restores the ordinary kernel.

```sh
LUMADB_BENCH=1 sh build.sh
cp build/kernel.elf build/bench.elf
LUMADB_LINEAR=1 sh build.sh
cp build/kernel.elf build/linear.elf
sh build.sh
python3 -Bu test_db_online.py --writer build/bench.elf
python3 -Bu test_db_background.py --writer build/bench.elf --pipeline
python3 -Bu test_db_scale.py --writer build/bench.elf --reference build/linear.elf --min-speedup 5
python3 -Bu test_db_scale.py --writer build/bench.elf --ceiling
python3 -B test_db_growth.py
python3 -B test_db_volume.py
```

[Growth and recovery](test_db_growth.py) checks transactions crossing the old boundary, interrupted publication, damaged extensions, snapshot protection and private state across automatic compaction. [Volume checks](test_db_volume.py) cover migration and refusal. Both tests accept `--v10 v10.elf` to seed old data using version 1.0.

### Foreground latency

The [online test](test_db_online.py) started with 2,000,000 encrypted records, including 500,000 obsolete versions of one key. The ordinary kernel released the snapshot in 7.807 ms and compacted automatically. The client deleted one key, then ran 6,500 cycles of four checked commands through the console. It overwrote one key each cycle, read it back, searched for the new value and checked progress. These timings include the host, UART and reply. The client issues one request at a time.

| Command | Median | 95th percentile | Maximum |
|---|---:|---:|---:|
| Durable write | 3.761 ms | 10.470 ms | 1,193.938 ms |
| Read | 1.134 ms | 2.333 ms | 64.371 ms |
| Search | 1.530 ms | 3.502 ms | 77.104 ms |
| Progress | 1.276 ms | 2.704 ms | 35.796 ms |

The worker caught up with 6,196 new records before publication. The switch took 1.580 ms. The longest timed step took 14.774 ms. Including retirement of the old copy, the job ran for 63.61 s under traffic. The resulting 1,506,501 records, last write and deletion survived reboot. The [separate queued test](test_db_background.py) published while the client sent 2,340 writes in groups of 60 on a 250,000-row image.

**The optional 500 ms per-command target failed on the large image.** A synchronous device flush took 1,190.210 ms. The maximum synchronous block read took 68.688 ms and the maximum block write took 22.524 ms. A previous run before adding the device counters also saw one write take 1,558.702 ms. Flushes still precede acknowledgements. A slow device can stall the single writer and other commands queued behind it. Use `--max-ms 500` on the online test to enforce this additional latency limit after the recovery checks.

These are measurements from a four-vCPU Cortex-A72 guest under QEMU TCG. Host scheduling, storage latency, key distribution and the workload affect them. They give no bound for physical hardware.

### Lookup and search performance

The [scale test](test_db_scale.py) loaded 2,000,000 distinct short keys in 15.79 s using batches of up to 4,096 records. On reboot, unlocking and reaching the prompt took 4.09 s, including 3.058 s to verify records and rebuild indexes. An explicit synchronous compaction of 2,000,000 live rows without foreground traffic took 8.45 s. The online test above includes application traffic, history reclamation and gradual RAM cleanup.

| First console query on the same image | Indexed | Exhaustive |
|---|---:|---:|
| `Einkaufsliste` | 1.477 ms | 1,095.291 ms |
| `2000000` | 0.582 ms | 895.902 ms |
| `row.2000000` | 1.005 ms | 967.693 ms |

These are individual first queries after index construction, with no matching cached answer. Both 1.2 builds returned identical rows, order and scores. The workload is selective. Broad searches can still scan every row. The same run measured 40 individual console reads at 0.410 ms median and 0.473 ms p95, and 40 durable writes at 1.269 ms median and 3.505 ms p95.

To compare versions on the same data, build the benchmark kernel at revision `193dec8` with `LUMADB_BENCH=1 sh build.sh` in a separate checkout. Save that ELF as `bench-v11.elf` and run the following command from the current kernel directory.

```sh
python3 -Bu test_db_scale.py --writer build/bench.elf --compare-v11 bench-v11.elf
```

The paired test used the same encrypted image with 2,000,000 distinct keys across four boots in the order 1.1, 1.2, 1.2, 1.1. It checked the image digest before and after the read-only runs. Each boot measured five passes. The table shows the median of the two per-boot medians of the guest's per-operation times, including validation of every returned ID. Key generation, serial I/O and disk access are outside the timed interval.

| Work per pass | 1.1 | 1.2 |
|---|---:|---:|
| 100,000 in-memory key hits | 498.5 ns | 492.0 ns |
| 4,096 different selective numeric searches | 3,117.5 ns | 1,856.5 ns |

The selective searches took about 40% less time in this comparison. The small key lookup difference is within normal run-to-run variation.

### LumaDB 1.1 measurements for comparison

The previous 1.1 release used four Cortex-A72 vCPUs on QEMU `virt` with multithreaded TCG. The workload consists of short generated keys and values. These numbers include emulation and are specific to this run. They do not predict native hardware performance.

| Operation | Measured time |
|---|---:|
| 2,000,000 encrypted fixture inserts in batches, including generation and sample checks | 14.99 s |
| In-memory key lookup, 100,000 checked hits per pass | 590 ns |
| Selective vector search, 4,096 different numeric queries per pass | 3.439 µs |
| Unlock to console prompt after reboot with 2,000,001 keys | 5.46 s |
| Verification and both indexes within that boot, excluding disk reads | 3.826 s |
| Stream and verify 2,000,000 live records during compaction | 11.66 s |

The two in-memory numbers are medians of five per-operation averages from the guest counter in the fixture build. They include checking the expected record ID. They exclude key generation, serial I/O and disk access. The initial sparse image occupied about 3.6 MiB on the host. It occupied about 979 MiB after the two million inserts and before the first bank swap.

The ordinary kernel then served console commands. Each duration below includes the host, serial round trip and reply. The console uses a bounded extra poll after each byte to avoid sleeping between characters. Idle polling returns to its usual budget. Across 40 reads the median was 0.973 ms and p95 was 11.326 ms. For 40 individually acknowledged writes the median was 3.413 ms and p95 was 8.629 ms.

| Query | First indexed | First exhaustive | Indexed median of three repeats |
|---|---:|---:|---:|
| `Einkaufsliste` | 16.907 ms | 1130.181 ms | 11.007 ms |
| `2000000` | 5.108 ms | 1359.854 ms | 0.890 ms |
| `row.2000000` | 6.799 ms | 1561.201 ms | 1.273 ms |

All three first queries used a prepared index with no matching cached answer. Both builds returned identical rows, order and scores. The measured gain is relative to the exhaustive 1.1 scorer on the same image. It excludes index construction. On small datasets the serial round trip can dominate. To check for regressions, add `--min-speedup 5` to the two-million-key reference test. It checks every first query individually and ignores repeats.

## 0.1 · Log and index

Try these commands in Luma on an unlocked encrypted volume.

```text
db put Atlas.status Draft
db put Atlas.status Ready for review
db get Atlas.status
db list Atlas.
db history Atlas.status
db delete Atlas.status
db stats
```

Keys are case sensitive. Use 1–32 ASCII letters, digits, dots, hyphens or underscores. Values contain 1–96 printable ASCII bytes, including internal spaces. The entire command must fit 128 bytes. One space separates the key from the value. `db list * 2` shows the next six live keys. `db history Atlas.status 2` pages through older values, two per page. Deleting a key appends a tombstone. Old values remain in history until compaction. Do not enter credentials in a visible console.

Each 512-byte encrypted record holds one mutation. A legacy bank has room for 2,032 records, including updates and deletions. Its index uses 8,192 open-addressed slots, FNV-1a for bucket selection and exact byte comparison. Every record links to the previous version of its key in RAM. Boot reconstructs these links in log order. Reads perform no device writes.

### Commit and recovery

The two head sectors are at guest offsets `0x1000` and `0x2000`. The first data bank starts at `0x3000`. The original portions of both banks end before the first LumaFS metadata slot at `0x200000`. Expanded banks continue at guest offsets 512 MiB and 1,536 MiB. The authenticated head stores current capacity at byte 88. Legacy heads leave this field zero. The launcher adds its own 4 KiB prefix. No regular file can name this area. Database writes use [LumaFS encryption](LumaFS.md) and its shared nonce allocator. Record type and position are authenticated. Every record contains the preceding record’s authentication tag. Each head binds the committed length to the last tag.

1. Check the mounted volume, saved heads, tail and destination. Append the new data and request a flush. Verify by reading it back.
2. Write, flush and verify the older head first. Then update the other copy. A complete first head can make an operation visible after a crash even if the caller never received its acknowledgement. Check the current value before retrying.
3. Publish the change to the RAM index and acknowledge it. When restarting, choose the newest valid head, verify the entire committed chain and ignore an interrupted suffix. Reuse an unpublished slot only after checking its contents.
4. A damaged committed record disables the database. It cannot silently revert to an earlier value. Independent files remain accessible if the block device is healthy. A transport failure stops device access.

The protocol assumes reliable flushes, a single writer and failures confined to the sectors being written. It cannot detect replacement of the whole volume with an earlier valid backup. Deletion does not erase older physical copies. Keep a backup of the complete stopped guest image. The filesystem and database have independent commit points.

![LumaDB history in the German ARM64 guest](../Desktop/LumaDB-History.png)

## Deutsch

Unter **System → Mein Gerät** siehst du die Belegung der Datenbank. Die Anzeige zählt alle Einträge einschließlich des Verlaufs, der App-Zustände und der Erinnerungen von LumaFLY. `db stats` zeigt zusätzlich die Anzahl der aktuellen öffentlichen Schlüssel. **Sichere vor dem ersten Start das vollständige Laufwerksabbild bei ausgeschalteter VM.** Desktop und Terminal [stellen ältere Abbilder automatisch um](LumaDB-Volumes.md#deutsch). Bewahre die Sicherung für ältere Kernel auf.

Gib die Befehle oben direkt in Luma ein. `db put` speichert einen Wert, `db get` liest ihn und `db list` zeigt aktuelle Schlüssel. Groß- und Kleinschreibung zählen. `db delete` hängt eine Löschmarkierung an. Die alten Werte sind unter `db history` weiter lesbar. Ein Schlüssel hat maximal 32 Zeichen, ein Wert 96 druckbare ASCII-Zeichen und die ganze Eingabe 128 Zeichen. Die aktive Bank wächst von 2.032 auf 4.096 Einträge und verdoppelt sich anschließend bis zur Grenze von **2.097.152 Einträgen**.

LumaDB startet die automatische Verdichtung, sobald die aktuelle Kapazität zu mindestens 75 % belegt ist und mindestens ein Viertel der Einträge veraltet ist. An der Obergrenze genügt ein veralteter Eintrag. Mit `db compact async` kannst du die Verdichtung früher anstoßen. `db maintenance` zeigt den Fortschritt und `db maintenance timing` die Dauer des längsten Arbeitsschritts und des Wechsels in Mikrosekunden. Der ausdrückliche Befehl `db compact` bleibt synchron.

Während der Kopie und Prüfung nimmt die bisherige Bank weiter Lese- und Schreibbefehle an. Vor dem Wechsel übernimmt die neue Bank auch alle inzwischen bestätigten Änderungen. Der Wechsel selbst prüft und speichert zwei kurze Kopfdatenblöcke. Das kann einzelne Antworten verzögern. Die 2.032 Reserveplätze überbrücken Schreibspitzen und sichern bestätigte Änderungen auch bei einem Absturz. Bei ausgeschöpftem Speicher können weitere Schreibvorgänge scheitern.

**Beim Wechsel verfallen ältere Versionen und Änderungscursor.** Mit `db snapshot` schützt du den aktuellen Stand. Ein Snapshot während der Kopie oder Prüfung bricht den Wechsel ab. Mit `db release` gibst du ihn wieder frei. Die [Messungen unter Last](#foreground-latency) zeigen die Antwortzeiten während der automatischen Verdichtung.

Bei zwei Millionen Einträgen dauerten 95 % der Lesezugriffe höchstens 2,333 ms und 95 % der Schreibzugriffe höchstens 10,470 ms. Der Wechsel dauerte 1,58 ms. Ein einzelner Schreibbefehl brauchte 1,19 Sekunden. Die längste gemessene Wartezeit auf die dauerhafte Speicherung lag ebenfalls bei 1,19 Sekunden. Das zusätzliche Testziel von höchstens 500 ms pro Befehl wurde damit verfehlt. Diese Werte stammen aus der ARM64-Emulation.

Im [direkten Vergleich mit 1.1](#lookup-and-search-performance) brauchten gezielte numerische Suchanfragen auf demselben Abbild rund 40 % weniger Zeit. Beim direkten Schlüsselzugriff war der Unterschied kleiner als die üblichen Schwankungen.

LumaDB prüft beim Start das bestätigte Log und baut den Index im Arbeitsspeicher neu auf. Zwei getrennte Kopien des letzten bestätigten Stands schützen vor unterbrochenen Schreibvorgängen. Nach einem Abbruch ohne Rückmeldung zuerst den Wert prüfen. Eine beschädigte bestätigte Änderung sperrt die Datenbank. Das übrige Laufwerk bleibt bei intaktem Blockgerät nutzbar. Die Datenbank benötigt ein verschlüsseltes LumaFS-Laufwerk.

## Guest checks

From `Kernel`, use disposable offline guests. The crash test kills QEMU after acknowledgement and also reproduces interrupted writes by combining actual disk sectors from consecutive commits.

```sh
sh build.sh
python3 -B verify.py --boot
python3 -B test_lumadb.py --full
python3 -B test_lumadb_crash.py
python3 -B test_db_desktop.py
```

## 0.2 · Transactions, snapshots and compaction

```text
db snapshot
db begin
db put Atlas.status Published
db put Atlas.version 2
db commit
db at Atlas.status
db release
db compact
```

One console transaction can stage 1–16 distinct public keys. Reads see only committed values. A rejected operation leaves previously staged entries intact. Use `db rollback` to discard them. Losing power before commit drops staged entries. Each batch shares one pair of heads. Replay chooses the greatest valid publication serial, including changes to metadata alone. A durable snapshot pins a single committed position. Read a public key there with `db at KEY`. A snapshot can outlive a reboot and blocks compaction until released.

Explicit compaction copies live entries in last-write order to the alternate bank at `0x102000` or `0x3000`. It re-encrypts them, flushes and checks the new bank and then publishes both heads with a new epoch. History, tombstones and old record numbers expire. The previous bank can remain on disk until reused. If every record is live, ordinary compaction cannot reclaim space. Version 0.2 reads 0.1 volumes.

Mit `db begin` und `db commit` lassen sich bis zu 16 verschiedene Schlüssel gemeinsam speichern. `db rollback` verwirft vorgemerkte Änderungen. `db snapshot` merkt sich einen Stand, den man auch nach dem Neustart mit `db at SCHLUESSEL` lesen kann. Nach `db release` gibt `db compact` den Platz älterer Versionen frei. Dabei geht der Verlauf verloren.

Run `python3 -B test_db_transactions.py` to check interrupted batches, persistent snapshots and interrupted bank switches. Pass `--v01 /path/to/kernel.elf` to seed a volume with a 0.1 kernel.

## 0.3 · Private app state

[Create a window backed by LumaDB](LumaDB-Apps.md) with `fly script new Tasks list db` or opt in with `database local`. App records are part of the same encrypted log. They have a separate direct index by file ID. Lifetime and source checks protect against accidental reuse. Public lookups, history, snapshots and lists cannot read these records. The record counter includes private writes. The key counter only counts live public keys. Losing both head sectors is beyond the recovery model. In particular, if both are zeroed, a short initial log can look like an unpublished first batch.

Mit `database local` speichert ein LumaScript-Fenster seinen Zustand in LumaDB. Die [Anleitung mit Beispiel](LumaDB-Apps.md#deutsch) zeigt, wie man Formulare und Listen erstellt. Die öffentliche Schlüsselliste enthält keine App-Daten.

## 0.4 · LumaFLY memory and change stream

[LumaFLY](LumaFLY.md) persists its 4 KiB page in eleven private slots. The first accepted write imports the current page, including any previous LumaFS preferences, tasks and learning exclusions. Subsequent commits append only changed chunks as one batch. The next filesystem metadata commit retires the legacy page. Earlier records and backup images can retain forgotten data. Changes to documents and the assistant have separate commit points.

```text
db cursor
db put Atlas.status Reviewed
db changes
```

Save the output of `db cursor` before making changes and run that command to read just the newer events. Each poll yields up to four public mutations, in commit order, followed by the command to resume. A page may end inside an already committed batch. Empty polls leave your previous cursor usable. A cursor belongs to one volume and epoch. After compaction start again with `db changes` to enumerate the new baseline. Private entries cause gaps in sequence numbers. No names or values from those entries are returned.

LumaFLY übernimmt Erinnerungen und Aufgaben beim ersten Speichern. Anschließend schreibt es nur die geänderten Teile. Mit `db cursor` erhältst du den Befehl für die nächste Abfrage. `db changes` zeigt bis zu vier öffentliche Änderungen pro Seite. Nach einer Verdichtung beginnst du erneut mit `db changes`.

Run `python3 -B test_db_changes.py` and `python3 -B test_db_fly.py`. The latter accepts `--legacy-kernel /path/to/kernel.elf` to test importing a previous installation.

## 0.5 · Local semantic search

Try `db put grocery Buy bread and milk` followed by `db search Einkaufsliste`. Try `fly remember drink coffee` and `fly recall Getraenk` for personal memory. These are separate search scopes. Each query returns up to three complete results, ranked by cosine similarity. The percentages describe vector similarity. They do not predict accuracy.

The [model, training corpus and limitations](LumaDB-Search.md) are public. The kernel uses a small, fixed German and English vocabulary with lexical matching. It searches locally without network access. The six interface languages do not imply six trained search languages.

Mit `db search Einkaufsliste` findest du auch einen englischen Eintrag wie `Buy bread and milk`. Für eigene Erinnerungen heißt der Befehl in der deutschen Oberfläche `fly aehnlich Getraenk`. Die Suche verwendet ein kleines lokales Modell für 80 Themen auf Deutsch und Englisch. Die Prozentzahl gibt die Ähnlichkeit zum Suchbegriff an.

## 1.0 · Parallel replay and desktop integration

After reading the active bank, the kernel checks and decrypts one range per worker. Fewer than 32 records use CPU 0. Larger logs use all four CPUs. Workers read the common volume key and immutable tags, and write disjoint record bodies and result slots. CPU 0 waits for all results, checks the final tag and publishes the index in order. Only CPU 0 writes the log. This is a single-writer database. App, assistant and public batches commit independently.

A bitmap starting at 256 bytes identifies the latest live public records. Listing, searching and compaction can scan in log order without probing the key table for each entry. The small log uses private kernel RAM at `0xce800000` and vector scratch space at `0xcec00000`. Expanded volumes also use a 4 GiB kernel-only window at virtual address `0x600000000` for records and indexes. The System app receives just a state code and the used and maximum record counts. It cannot reach the database through the display interface.

### Handling a full log

All writers share the same record slots. Unexpanded volumes retain the 2,032-record limit. An assistant update may require up to eleven free slots, even if a single public put still fits. Failed capacity checks leave committed values readable. Review your history and save a backup before freeing space. Release a snapshot and close any public transaction first. Use `db compact` to discard history and obsolete versions. If every record is live, **`db compact delete KEY` removes the specified public key and all previous versions of every key** in one bank swap. It also invalidates old change cursors. Automatic compaction never evicts a live public key.

Bei vollem Log bleiben die bestätigten Werte lesbar. Auch die nächste Änderung an LumaFLY braucht Platz, im Einzelfall bis zu elf Einträge. Lege vor der Verdichtung eine Sicherung an. Beende offene Transaktionen und gib den Snapshot frei. `db compact` verwirft den Verlauf. Belegen ausschließlich aktuelle Werte den Speicher, kannst du mit **`db compact delete SCHLUESSEL`** zusätzlich einen öffentlichen Schlüssel löschen. Die Änderung lässt sich nur aus einer Sicherung rückgängig machen.

### Reproduce the checks

These are disposable guest tests. The optional serial build still boots four CPUs and limits only LumaDB replay to one. The benchmark records five paired boots on the same volume. The time shown by `db stats` covers record verification, decryption, worker coordination and reconstruction of the index. It excludes device reads and guest startup.

```sh
LUMADB_SERIAL=1 sh build.sh
cp build/kernel.elf build/serial.elf
sh build.sh
python3 -B verify.py --boot
python3 -B test_db_replay.py --serial build/serial.elf
python3 -B test_lumadb.py --full
python3 -B test_lumadb_crash.py
python3 -B test_db_transactions.py
python3 -B test_lumadb_apps.py
python3 -B test_db_fly.py
python3 -B test_db_changes.py
python3 -B test_lumadb_search.py
python3 -B test_fly_recall.py
python3 -B test_db_desktop.py
python3 -B test_db_status.py
```

QEMU timings depend on the host and emulator load. The tests exercise the ARM64 virtual machine. They do not measure throughput on native Apple Silicon or establish power-loss behavior on physical drives.

One 1.0 verification run used QEMU `virt`, Cortex-A72, four virtual CPUs and multithreaded TCG. The 513-record test volume stayed byte-identical across the ten timed boots. The table shows guest microseconds for the replay phase only.

| Workers | Five samples (µs) | Median (µs) |
|---|---|---|
| 1 | 1490, 1646, 1498, 1509, 1506 | 1506 |
| 4 | 876, 724, 779, 820, 941 | 820 |

The same suite checked the switch from one to four workers at 32 records. A damaged sector in each of the four ranges, tested separately, disabled database access without changing the volume. The ordinary kernel for this run had SHA-256 `fa466e2beeed90e680c1a54c803bcb6ca3d69bcd3fe2a298a251d67c20dfaaed`.

### Upgrade test

The [upgrade test](test_db_upgrade.py) uses one disposable volume and exercises the earlier storage versions. Build each revision in its own checkout with the same toolchain, keep its `Kernel/build/kernel.elf` and pass those files in the order shown. Run the test from the 1.2 checkout after building its current kernel.

| Input | Git revision | What is exercised |
|---|---|---|
| 0.1 | `da3b1d3` | First records, legacy assistant memory, independent file |
| 0.2 | `58cb75e` | Snapshot, two-key commit |
| 0.3 | `6df1cc4` | Private form submission |
| 0.4 | `1410808` | Assistant import, new fact, public change cursor |
| 0.5 | `be65b1c` | Bilingual public and personal searches |
| 1.0 | `2d451e1` | Read the prior snapshot |
| 1.1 | `193dec8` | Expanded disk, prior snapshot |
| 1.2 | Current | Snapshot history, bank switch, new indexes and read-only reboot |

```sh
python3 -B test_db_upgrade.py --v11 v11.elf --v10 v10.elf v01.elf v02.elf v03.elf v04.elf v05.elf
```

A damaged database blocks assistant memory, scheduling and DB-backed window state. Existing Markdown source checks and windows that use only LumaFS remain available on a healthy file volume. See [the refusal tests](test_lumadb_apps.py).
