# LumaDB 1.0

LumaDB is the embedded database in the experimental LumaOS ARM64 kernel. Its Rust [storage engine](vault/lumadb.rs) and [disk protocol](vault/lumadb/log.rs) use the encrypted LumaFS volume and VirtIO driver. The [command handler](agent/database.rs) serves both the desktop and the Luma prompt. Database commands bypass the planner and automatic learning. The exFAT demonstration disk has no database.

Open **System → My device** for usage or type `db stats` in Luma. The bar counts **records**, including history, app state and LumaFLY memory. To try the database, put a value, change it and read its history. Before upgrading a volume, shut down the guest and back up the complete image. Older kernels cannot safely update a volume written by this release.

![LumaDB status and System in the ARM64 guest](../Desktop/LumaDB-1.0.png)

| What to do | Where to start |
|---|---|
| Inspect local data | `db help`, `db stats`, `db list` |
| Save a form or list | [LumaScript windows](LumaDB-Apps.md) |
| Find related entries | [Bilingual search](LumaDB-Search.md) |
| Check personal memories | [LumaFLY](LumaFLY.md) |
| Reclaim space | Review history first. `db compact` permanently drops previous versions. |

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

Keys are case sensitive. Use 1–32 ASCII letters, digits, dots, hyphens or underscores. Values contain 1–96 printable ASCII bytes, including internal spaces. The entire command must fit 128 bytes. One space separates the key from the value. `db list * 2` shows the next six live keys. `db history Atlas.status 2` pages through older values, two per page. Deleting a key appends a tombstone. Old values remain in history. Do not enter credentials in a visible console.

Each 512-byte encrypted record holds one mutation. The active bank has room for 2,032 records, including updates and deletions. The in-memory index uses 8,192 open-addressed slots, FNV-1a for bucket selection and exact byte comparison. Every record links to the previous version of its key in RAM. Boot reconstructs these links in log order. Reads perform no device writes.

### Commit and recovery

The two head sectors are at guest offsets `0x1000` and `0x2000`. The first data bank starts at `0x3000`. The region ends before the first LumaFS metadata slot at `0x200000` on both volume sizes. The launcher adds its own 4 KiB prefix. No regular file can name this area. Database writes use [LumaFS encryption](LumaFS.md) and its shared nonce allocator. Record type and position are authenticated. Every record contains the preceding record’s authentication tag. Each head binds the committed length to the last tag.

1. Check the mounted volume, saved heads, tail and destination. Append the new data and request a flush. Verify by reading it back.
2. Write, flush and verify the older head first. Then update the other copy. A complete first head can make an operation visible after a crash even if the caller never received its acknowledgement. Check the current value before retrying.
3. Publish the change to the RAM index and acknowledge it. When restarting, choose the newest valid head, verify the entire committed chain and ignore an interrupted suffix. Reuse an unpublished slot only after checking its contents.
4. A damaged committed record disables the database. It cannot silently revert to an earlier value. Independent files remain accessible if the block device is healthy. A transport failure stops device access.

The protocol assumes reliable flushes, a single writer and failures confined to the sectors being written. It cannot detect replacement of the whole volume with an earlier valid backup. Deletion does not erase older physical copies. Keep a backup of the complete stopped guest image. The filesystem and database have independent commit points.

![LumaDB history in the German ARM64 guest](../Desktop/LumaDB-History.png)

## Deutsch

Unter **System → Mein Gerät** siehst du die Belegung der Datenbank. Die Anzeige zählt alle Einträge einschließlich des Verlaufs, der App-Zustände und der Erinnerungen von LumaFLY. `db stats` zeigt zusätzlich die Anzahl der aktuellen öffentlichen Schlüssel. Sichere vor dem Umstieg das vollständige Laufwerksabbild bei ausgeschalteter VM. Verwende für dieses Abbild nach dem ersten Speichern nur noch kompatible Kernel.

Gib die Befehle oben direkt in Luma ein. `db put` speichert einen Wert, `db get` liest ihn und `db list` zeigt aktuelle Schlüssel. Groß- und Kleinschreibung zählen. `db delete` hängt eine Löschmarkierung an. Die alten Werte sind unter `db history` weiter lesbar. Ein Schlüssel hat maximal 32 Zeichen, ein Wert 96 druckbare ASCII-Zeichen und die ganze Eingabe 128 Zeichen. Die aktive Bank bietet 2.032 Einträgen Platz.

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

A 256-byte bitmap identifies the latest live public records. Listing, searching and compaction can scan in log order without probing the key table for each entry. The database reserves private kernel RAM starting at `0xce800000` for the index, cache and compaction workspace. The [vector cache](LumaDB-Search.md) starts at `0xcec00000`. The System app receives just a state code and the used and maximum record counts. It cannot reach the database through the display interface.

### Handling a full log

All writers share 2,032 record slots. An assistant update may require up to eleven free slots, even if a single public put still fits. Failed capacity checks leave committed values readable. Review your history and save a backup before freeing space. Release a snapshot and close any public transaction first. Use `db compact` to discard history and obsolete versions. If every record is live, **`db compact delete KEY` removes the specified public key and all previous versions of every key** in one bank swap. It also invalidates old change cursors. There is no automatic deletion.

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

The [upgrade test](test_db_upgrade.py) uses one disposable volume and exercises all five previous storage versions. Build each revision in its own checkout with the same toolchain, keep its `Kernel/build/kernel.elf` and pass those files in the order shown. Run the test from the 1.0 checkout after building its current kernel.

| Input | Git revision | What is exercised |
|---|---|---|
| 0.1 | `da3b1d3` | First records, legacy assistant memory, independent file |
| 0.2 | `58cb75e` | Snapshot, two-key commit |
| 0.3 | `6df1cc4` | Private form submission |
| 0.4 | `1410808` | Assistant import, new fact, public change cursor |
| 0.5 | `be65b1c` | Bilingual public and personal searches |
| 1.0 | Current | Snapshot history, bank switch, new indexes and read-only reboot |

```sh
python3 -B test_db_upgrade.py v01.elf v02.elf v03.elf v04.elf v05.elf
```

A damaged database blocks assistant memory, scheduling and DB-backed window state. Existing Markdown source checks and windows that use only LumaFS remain available on a healthy file volume. See [the refusal tests](test_lumadb_apps.py).
