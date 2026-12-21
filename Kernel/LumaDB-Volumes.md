# LumaDB 1.2 volumes

## English

Before upgrading, shut down LumaOS and save a backup of the complete encrypted disk image. The first regular desktop or terminal launch upgrades an existing 256 or 512 MiB image. Keep the backup if you still need an older kernel.

The [launcher](launch.py) creates a **private working copy** in the same directory. It preserves the original salt and guest data, skips empty chunks and reserves the extension with a sparse file. The guest verifies LumaFS and the existing [LumaDB log](LumaDB.md) before the launcher publishes the copy. A 256 MiB filesystem also needs a guest metadata conversion to the 512 MiB layout. A rejected unlock, damaged database during migration or interrupted startup before publication leaves the original in place. The first successful launch can upgrade the file even when you issue only read commands.

### One image, two storage areas

| Region | Logical size | Purpose |
|---|---:|---|
| Host prefix | 4 KiB | Volume salt and layout identifier |
| Encrypted LumaFS | 512 MiB | Files, metadata and the original portions of both database banks |
| First extension | 1 GiB | Extra records in the first bank |
| Second extension | 1 GiB | Extra records in the alternate bank |

The operating system presents a 2.5 GiB block device to the guest. The host file also contains the 4 KiB prefix. On a filesystem supporting sparse files, unused regions can consume very little physical storage. Check available host space before adding data. Both banks can eventually use space, and copying the image with a tool that fills holes can allocate the entire file. Compaction makes slots reusable inside LumaDB. It does not promise to return disk blocks to the host.

The host prefix marks expanded volumes with `LUMADB11` at byte 40. This layout check helps detect a truncated copy. The kernel authenticates encrypted data separately. Back up or move the **entire** image while the guest is stopped. Copying individual Markdown files excludes database history, LumaFLY memories and private app state.

The [ARM64 launcher](boot.py) provides 12 GiB of virtual RAM by default, up to 19 GiB with an external model. A 4 GiB kernel-only window holds two independently indexed banks of 2 GiB each above the model. During compaction both copies can be resident at once. Pages are touched as needed. Dedicated file transfers and app installation can still operate on older disks. They also recognize already expanded disks. The low-level host test helper keeps the legacy profile by default. Pass `expand=True` to `launch.volume` to create or upgrade a test disk.

The 1.2 worker uses the existing 1.1 image layout. Each 1 GiB extension can hold 2,097,152 records in addition to the 2,032 original slots in that bank. The last 2,032 physical slots are reserved for temporary writes when reclaimable versions exist. If an authenticated head points into that reserve, a 1.1 kernel cannot read the log. On a 1.2 restart the committed tail is replayed first. An unpinned job then restarts once the device is online.

## Deutsch

Beende LumaOS vor der Umstellung und sichere das vollständige verschlüsselte Laufwerksabbild. Beim nächsten regulären Start von Desktop oder Terminal erstellt der Starter für ältere 256- oder 512-MiB-Abbilder eine private Arbeitskopie. Der Gast prüft Dateisystem und Datenbank. Erst nach erfolgreichem Start ersetzt die neue Datei das bisherige Abbild. Auch ein Start ohne anschließende Schreibbefehle kann die Umstellung abschließen. Bewahre für ältere Kernel die Sicherung auf.

Die Datei enthält 4 KiB Startdaten, 512 MiB LumaFS und zwei Erweiterungen von je 1 GiB für LumaDB. Auf Dateisystemen mit Unterstützung für Sparse-Dateien belegen ungenutzte Bereiche anfangs wenig Platz. Halte genügend freien Speicher für beide Datenbankbereiche bereit. Eine Kopie kann die volle Dateigröße benötigen. Die Verdichtung gibt Platz innerhalb der Datenbank zur Wiederverwendung frei. Der belegte Speicher auf dem Host kann dabei gleich bleiben.

Das erweiterte Abbild aus 1.1 bleibt gleich groß. LumaDB 1.2 kann bei Platzbedarf die letzten 2.032 physischen Plätze einer Bank vorübergehend für bestätigte Schreibvorgänge nutzen. Ein Kernel aus 1.1 kann diesen Stand während der Reservenutzung nicht öffnen. Verwende für ältere Versionen die Sicherung. Der Gast bekommt standardmäßig 12 GiB virtuellen Arbeitsspeicher, mit großem Modell bis zu 19 GiB. Während der Verdichtung können beide Datenbankkopien gleichzeitig im Speicher liegen.

## Offline checks

From `Kernel`, use disposable ARM64 guests. The [test](test_db_volume.py) covers publication, transfers, coexistence with a synthetic GGUF model, truncation detection, refusal of damaged legacy logs and recovery of a pinned snapshot after both migrations.

```sh
sh build.sh
python3 -B test_db_volume.py
```

Pass `--v10 /path/to/kernel.elf` to seed both original images with the kernel from revision `2d451e1`.
