# LumaFS 0.5 · Dateien, Ordner und Modellgewichte

Der [Desktop](desktop.py) speichert die Notiz und eigene Textdateien auf einem privaten exFAT-Laufwerk. Die [Datei-App](apps/files.rs) übergibt die Auswahl und den gewünschten Namen an den [Fenstermanager](desktop/service.rs). Der Kernel prüft die Aktion und übernimmt den Zugriff auf das Laufwerk. Das separate RAM-Abbild für den Modelltest enthält ausschließlich Beispieldaten.

## Einen Text speichern und wiederfinden

1. Im Verzeichnis `Kernel` den Desktop mit `python3 desktop.py` starten und **Dateien** öffnen.
2. **+ Ordner** wählen, etwa `Projekte` eingeben und mit **OK** bestätigen. Den Ordner auswählen und mit der Eingabetaste öffnen.
3. Über **+ Datei** zum Beispiel `Text 01.txt` anlegen und öffnen. In der Notizen-App schreiben und mit **Strg+S** oder **Speichern** sichern.
4. Auf **Gespeichert** warten. Den Desktop beenden, neu starten und dieselbe Datei öffnen.

Die Pfeiltasten wechseln die Auswahl. Der Eintrag `..` führt zum übergeordneten Ordner. **Kopieren** übernimmt den gespeicherten Stand einer Datei oder eines ganzen Ordners. **Ausschneiden** bereitet das Verschieben vor. Im Zielordner **Einfuegen** wählen. Beim Kopieren lässt sich dort auch ein neuer Name eingeben. Die Kopie bleibt anschließend unabhängig vom Original. Das Löschen erfordert eine Bestätigung und funktioniert bei Ordnern nur, wenn sie leer sind. Es gibt keinen Papierkorb.

In **Meine Dateien** bleibt `NOTE.TXT` als feste Notiz erhalten. Sie lässt sich bearbeiten, ihr Name und ihr Ort sind geschützt. Dieser Eintrag zählt zusätzlich zu den selbst angelegten Dateien.

| Eigenschaft | Grenze |
|---|---|
| Eigene Dateien und Ordner zusammen | 255 |
| Direkte Einträge je Ordner | 42 |
| Text je Datei | 0 bis 4096 Bytes |
| Datei- und Ordnernamen | 1 bis 15 druckbare ASCII-Zeichen |

Namen behalten ihre Schreibweise. Innerhalb eines Ordners gelten etwa `Plan.txt` und `PLAN.TXT` als derselbe Name. Führende oder abschließende Leerzeichen, ein abschließender Punkt und die Zeichen `" * / : < > ? \ |` sind ausgeschlossen. Leerzeichen im Namen sind erlaubt. Der Kernel lehnt Namenskonflikte ab und verhindert, dass ein Ordner in sich selbst oder einen seiner Unterordner verschoben oder kopiert wird.

## Vorhandene Notizen und Sicherung

Vor dem ersten Start von 0.5 eine laufende 0.4-VM beenden. Das [Startprogramm](desktop.py) verwendet `data/LumaFS-0.5.img`. Fehlt diese Datei, übernimmt es das bisherige `data/LumaFS-0.4.img` einmalig als private Kopie. Weitere Änderungen an beiden Abbildern sind unabhängig. Ohne Vorgänger entsteht ein leeres 32-MiB-Abbild. Der Gast initialisiert ausschließlich ein vollständig mit Nullbytes gefülltes Laufwerk.

Erst beim Anlegen der ersten eigenen Datei oder des ersten Ordners ergänzt LumaOS den Index und den Nutzerordner. Die bestehende Notiz bleibt erhalten. Der ältere 0.4-Kernel kann ein erweitertes Abbild anschließend nicht mehr öffnen. **Beide Abbilder enthalten Klartext.** Vor einer Sicherung QEMU beenden und die gesamte Datei kopieren. In anderen Betriebssystemen ausschließlich Kopien schreibgeschützt öffnen. Schon zusätzliche Metadaten eines fremden Systems können dazu führen, dass der Gast das Abbild ablehnt. Bei einer Ablehnung bleibt die Datei auf dem Host erhalten. Im Gast ist die dauerhafte Speicherung dann deaktiviert.

## Aufbau des Abbilds

| Eintrag | Inhalt | Im Desktop-Abbild | Im RAM-Export |
|---|---|---|---|
| `WEIGHTS.BIN` | Drei synthetische Gewichtsblöcke zu je 2 MiB | ja | ja |
| `MODEL.IDX` | 144 Bytes mit logischen und physischen Positionen sowie Prüfsummen | ja | ja |
| `README.TXT` | Beschreibung des Austauschbeispiels aus 0.3 | ja | ja |
| `NOTE.TXT` | Feste Notiz bei Offset `0x802000` | ja | nein |
| `LUMA.SYS` | Kennungen, Nutzlänge der Notiz und Prüfsummen bei `0x803000` | ja | nein |
| `FILES.IDX` | 16 KiB Verzeichnisindex bei `0x804000` | ab Erweiterung | nein |
| `USER` | exFAT-Ordner bei `0x808000` mit eigenen Dateien und Unterordnern | ab Erweiterung | nein |

Die [exFAT-Implementierung](exfat.rs) orientiert sich an der [Spezifikation von Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification). Das Profil verwendet zwei Bootregionen, eine FAT, Belegungsbitmap, Großschreibungstabelle, ein Stammverzeichnis und 4-KiB-Cluster. Die erste Datei startet bei 2 MiB. Ohne Echtzeituhr erhalten Dateien den Platzhalter 1. Januar 1980.

Der [Dateibaum](fs/tree.rs) nutzt 256 Indexsätze zu je 64 Bytes. Satz 0 bleibt genullt und steht für `USER`. Die übrigen Sätze enthalten Typ, Eltern-ID, Dateilänge und Namenslänge als vier 64-Bit-Werte in Little Endian, danach den ASCII-Namen und Nullbytes. Die ID bleibt beim Umbenennen und Verschieben erhalten. Nach dem Löschen ist sie wieder frei. Vor dem Kopieren prüft der Kernel, ob der gesamte Teilbaum Platz hat.

Jede ID hat einen festen Platz bei `0x808000 + ID × 4096`. Ein Ordner erhält einen ganzen Cluster und enthält bis zu 42 exFAT-Verzeichnissätze mit je 96 Bytes. Eine nicht leere Datei belegt einen Cluster, eine leere Datei hat Länge und Startcluster null. Nur die alte feste Notiz verwendet bei leerem Inhalt weiterhin ein einzelnes Zeilenvorschubzeichen bei Nutzlänge null. So bleibt das Format der 0.4-Notiz erhalten.

## Prüfung und Schreibvorgang

Der [Rust-Treiber](storage.rs) verwendet auf QEMUs virt-Board genau ein VirtIO-Blockgerät mit MMIO-Version 2, Queue 0 und 65.536 Sektoren zu je 512 Bytes. Er handelt das Merkmal `VIRTIO_BLK_F_FLUSH` aus. Die [gemeinsame VirtIO-Schicht](virtio.rs) stellt den Ring und die Speicherbarrieren bereit. Die Anfragen folgen [OASIS VirtIO 1.2, Abschnitt 5.2](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html). CPU 0 sendet jeweils einen Auftrag mit höchstens 128 KiB und prüft Antwortlänge, Status und Zeitlimit. Queue, DMA-Puffer und Cache liegen im privilegierten Adressbereich `0xc3000000` bis einschließlich `0xc3d07fff`.

1. Beim ersten Start prüft der Treiber jeden Sektor auf Nullbytes. Er schreibt den Haupt-Bootsektor zuletzt und liest das Ergebnis zurück.
2. Beim Öffnen prüft der Kernel die Kennungen und Summen, alle Feldgrenzen, freie Plätze, Elternbeziehungen, Zyklen, Namenskonflikte und die Anzahl der Verzeichniseinträge. Aus dem geprüften Index erzeugt er im Cache die erwarteten exFAT-Einträge und die Bitmap. Danach vergleicht er alle 32 MiB einschließlich der unbelegten Bereiche. Fremde Inhalte, ein gesetztes `VolumeDirty`, fehlende Flush-Unterstützung oder Schreibschutz führen zur Ablehnung.
3. Vor jeder Änderung vergleicht der Treiber das Medium erneut mit dem zuletzt geprüften Zustand. Er setzt `VolumeDirty` und fordert einen Flush an. Danach schreibt er die betroffenen Bereiche und fordert einen zweiten Flush an. Zuletzt löscht er `VolumeDirty`, fordert einen dritten Flush an und prüft das Abbild durch erneutes Lesen. Bei einem Fehler deaktiviert er die dauerhafte Speicherung für diesen Start.

Die Prüfungen erkennen typische Beschädigungen. Sie liefern keinen Echtheitsnachweis. Ein Abbruch zwischen zwei Schreibvorgängen kann das Abbild unbrauchbar machen. Eine automatische Reparatur oder Rückkehr zur vorherigen Version gibt es noch nicht. Die Dauerhaftigkeit hängt zusätzlich davon ab, dass QEMU und das Hostsystem Flush-Anforderungen honorieren. Das Profil unterstützt weder das freie Bearbeiten fremder exFAT-Abbilder noch Fragmentierung, Verschlüsselung oder physische NVMe- und SATA-Treiber.

## Modellindex

Ein virtuelles Modellfenster kann größer sein als die Summe seiner geladenen Blöcke. Der [LumaFS-Index](lumafs.rs) verknüpft die logische Position mit dem Ort in `WEIGHTS.BIN`. Der [Modellspeicher](model.rs) stellt die Blöcke auf Anforderung bereit und kann sie mehreren Prozessen schreibgeschützt zugänglich machen. Die synthetischen Testblöcke sind unabhängig von den in den [Klassifikator](Intent.md) und ins Sprachmodell eingebetteten Gewichten.

| Logische Position im Modell | Position in WEIGHTS.BIN |
|---|---|
| Anfang | 0 |
| 4 GiB + 2 MiB | 2 MiB |
| 8 GiB − 2 MiB | 4 MiB |

Alle Felder des Index sind 64-Bit-Werte in Little Endian. Der 48-Byte-Kopf besteht aus `LUMAFS01`, logischer Länge, Blockgröße, Anzahl und zwei Prüfsummen über die Tabelle. Jeder 32-Byte-Eintrag enthält logischen Offset, Dateioffset und zwei Prüfsummen über die Blockdaten. Die erste Summe addiert die Wörter, die zweite die jeweiligen Zwischenstände der ersten Summe. Beide rechnen modulo 2⁶⁴.

Eine binäre Suche ermittelt den angeforderten Block. Nur dieser Block wird vor dem Laden in den Modellpool geprüft und übertragen. Die explizite Gesamtprüfung `d` liest alle drei Blöcke. Der [EL0-Test](tasks/weights.rs) prüft unter anderem, dass ein Leser nach dem Entzug eines Blocks scheitert und ein zweiter weiter darauf zugreifen kann.

## Tests und Austausch

Nach dem Build im Verzeichnis `Kernel` ausführen. QEMU und Python 3 werden auf dem Entwicklungsrechner benötigt.

```sh
python3 test_persistence.py
python3 desktop.py --check
python3 volume.py export build/LumaFS.img
python3 volume.py check build/LumaFS.img
python3 test_volume.py
```

Der [Persistenztest](test_persistence.py) verwendet ausschließlich temporäre Abbilder. Er speichert die Testnotiz in einem Cortex-A72-Gast und öffnet das Abbild in einem zweiten QEMU-Prozess mit Cortex-A53. Anschließend prüft er die Erweiterung, einen vollen 4096-Byte-Text, das Kürzen bis auf null Bytes, Ordner und Unterordner, Umbenennen, Verschieben, Löschen, die Kopie eines Teilbaums und einen erneuten Neustart. Auf dem Host verfolgt er die exFAT-Verzeichniseinträge unabhängig vom Index. 19 Negativfälle müssen unverändert bleiben, darunter fünf Strukturfehler mit neu berechneten Prüfsummen.

Mit `python3 test_persistence.py --mac` folgen unter macOS `fsck_exfat -n` und eine schreibgeschützte Prüfung beider Formate. Der Monitorbefehl `p` legt bei leerer Notiz die Testzeile an. Bereits vorhandener Text bleibt erhalten. Der Befehl `z` zeigt die Anzahl der eigenen Einträge in der obersten Ebene. Die schreibende [Dateiprobe](fs/probe.rs) erfordert zusätzlich ein vom Testprogramm gesetztes Startsignal und die bekannte Testnotiz.

Der [RAM-Exporter](volume.py) speichert mit [QMP](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html) genau 32 MiB Gast-RAM ab `0xc0000000`. Der Befehl erzeugt ausschließlich das dreiteilige Austauschbeispiel. Notiz und eigene Dateien bleiben auf dem Desktop-Abbild. Bestehende Exportziele bleiben ohne `--force` erhalten. Der Import prüft über den [QEMU-Lader](https://www.qemu.org/docs/master/system/generic-loader.html) eine Kopie. Nach der Prüfung erzeugt der Gast sein internes Beispiel neu.

Unter macOS prüft `python3 test_volume.py --mac` das RAM-Abbild, bindet es schreibgeschützt ein und vergleicht alle 786.432 Testwerte. Mit `python3 test_volume.py --mounted /pfad/zum/volume` lässt sich ein bereits eingebundenes Beispiel über das jeweilige Betriebssystem lesen.

Das aus einer 0.4-Testkopie erweiterte Abbild bestand die schreibgeschützten Lesetests unter macOS und mit dem [Linux-exFAT-Treiber](https://www.kernel.org/doc/html/latest/filesystems/exfat.html) in einer Alpine-Linux-VM. Linux prüfte alle neun Dateien einschließlich der leeren Datei und zweier unterschiedlicher Textfassungen in verschachtelten Ordnern. Die Prüfsumme des gesamten Abbilds blieb beim Linux-Test unverändert. Das [Prüfprotokoll](Pruefprotokoll.txt) dokumentiert die Ergebnisse. Eine Prüfung unter Windows steht aus.
