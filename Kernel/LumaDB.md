# LumaDB

LumaDB runs on CPU 0 in LumaOS. Its Rust [storage engine](vault/lumadb.rs) and [disk protocol](vault/lumadb/log.rs) use the existing LumaFS volume and VirtIO driver. The [command handler](agent/database.rs) serves both the desktop and the Luma prompt. Input stays out of the model, planner and automatic learning. The default exFAT demonstration disk has no database.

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
