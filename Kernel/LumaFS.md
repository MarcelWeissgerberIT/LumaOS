# LumaFS 0.4 · Gespeicherte Notiz und Modellgewichte

Der [Desktop](desktop.py) verwendet ein privates exFAT-Abbild. Der [Klassifikator](Intent.md) verwendet seine eigenen eingebetteten Gewichte. Die drei Gewichtsblöcke des Dateisystemtests enthalten weiterhin synthetische Daten. Darin bleibt die Notiz nach dem Beenden von QEMU erhalten. Für die automatischen Modelltests und den Austausch gibt es weiterhin ein separates Laufwerk im Gast-RAM.

## Eine Notiz speichern

Im Verzeichnis `Kernel` startet `python3 desktop.py` den Desktop. Beim ersten Start legt das Programm das 32-MiB-Abbild `data/LumaFS-0.4.img` an. Der Gast prüft das Abbild und initialisiert ein vollständig mit Nullbytes gefülltes Laufwerk.

1. Notizen öffnen, Text eingeben und **Strg+S** oder **Speichern** wählen.
2. Auf die Anzeige **Gespeichert** warten. Bis dahin kann die letzte Änderung beim Schließen verloren gehen.
3. QEMU beenden, denselben Desktop erneut starten und Notizen öffnen.

Auf dem Laufwerk liegt eine Notiz mit bis zu 4096 Bytes. Die Datei enthält Klartext. Bei leerem Inhalt enthält `NOTE.TXT` ein einzelnes Zeilenvorschubzeichen, die Nutzlänge in `LUMA.SYS` beträgt null. Die exFAT-Variante für zusammenhängende Dateien ohne FAT-Kette erfordert eine positive Dateilänge.

**Sicherung.** QEMU vor dem Kopieren der Datei `data/LumaFS-0.4.img` beenden. Nur Kopien schreibgeschützt in anderen Betriebssystemen öffnen. Auch ein Betriebssystem, das beim Einbinden zusätzliche Dateien erzeugt, kann das Abbild für dieses eng definierte Profil unbrauchbar machen. Bei einer Ablehnung bleibt die bestehende Datei erhalten. Vor einem Neuanfang die alte Datei sichern und unter einem anderen Namen ablegen.

## Welche Daten wo liegen

| Datei | Inhalt | Im Desktop-Abbild | Im RAM-Export |
|---|---|---|---|
| `WEIGHTS.BIN` | Drei synthetische Gewichtsblöcke zu je 2 MiB | ja | ja |
| `MODEL.IDX` | 144 Bytes mit logischen und physischen Positionen sowie Prüfsummen | ja | ja |
| `README.TXT` | Beschreibung des Austauschbeispiels aus 0.3 | ja | ja |
| `NOTE.TXT` | Aktueller Text, ab Dateisystem-Offset `0x802000` | ja | nein |
| `LUMA.SYS` | Formatkennung, Nutzlänge und Prüfsummen der Notiz | ja | nein |

Der [Rust-Treiber](storage.rs) verwendet auf QEMUs virt-Board genau ein VirtIO-Blockgerät mit MMIO-Version 2, Queue 0 und 65.536 Sektoren zu je 512 Bytes. Er handelt das Merkmal `VIRTIO_BLK_F_FLUSH` aus. Die [gemeinsame VirtIO-Schicht](virtio.rs) stellt den Ring und die Speicherbarrieren bereit. Die Anfragen folgen [OASIS VirtIO 1.2, Abschnitt 5.2](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html). CPU 0 sendet jeweils einen Auftrag mit höchstens 128 KiB und prüft Antwortlänge, Status und Zeitlimit. Queue, DMA-Puffer und Cache liegen im privilegierten Adressbereich `0xc3000000` bis einschließlich `0xc3c03fff`.

1. Beim ersten Start prüft der Treiber jeden Sektor auf Nullbytes. Er schreibt den Haupt-Bootsektor zuletzt und liest das Ergebnis zurück.
2. Beim Öffnen eines bestehenden Abbilds rekonstruiert der Kernel aus den begrenzten Textdaten und der bekannten Vorlage den erwarteten Zustand. Er vergleicht alle 32 MiB einschließlich der unbelegten Bereiche. Fremde Dateien, ungültige Längen, ein gesetztes `VolumeDirty`, beschädigte Daten, fehlende Flush-Unterstützung und schreibgeschützte Geräte führen zur Ablehnung. Der Desktop kann dann mit einer Notiz im Arbeitsspeicher weiterlaufen.
3. Vor dem Speichern vergleicht der Treiber das Medium erneut mit dem zuletzt geprüften Zustand. Er setzt `VolumeDirty` und fordert einen Flush an. Danach schreibt er die Notiz, ihren Prüfsummensatz und den ersten Verzeichnissektor. Ein zweiter Flush sichert diese Änderungen. Zuletzt löscht er `VolumeDirty`, fordert einen dritten Flush an und prüft das Abbild durch erneutes Lesen. Bei einem Fehler deaktiviert er die dauerhafte Speicherung für diesen Start.

Die Prüfungen erkennen typische Beschädigungen. Sie liefern keinen Echtheitsnachweis. Ein Abbruch zwischen zwei Schreibvorgängen kann das Abbild unbrauchbar machen. Eine automatische Reparatur oder Rückkehr zur vorherigen Version gibt es noch nicht. Die Dauerhaftigkeit hängt zusätzlich davon ab, dass QEMU und das Hostsystem Flush-Anforderungen honorieren.

## Modellindex

Ein virtuelles Modellfenster kann größer sein als die Summe seiner geladenen Blöcke. Der [LumaFS-Index](lumafs.rs) verknüpft die logische Position mit dem Ort in `WEIGHTS.BIN`. Der [Modellspeicher](model.rs) stellt die Blöcke auf Anforderung bereit und kann sie mehreren Prozessen schreibgeschützt zugänglich machen.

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

Der [Persistenztest](test_persistence.py) schreibt in einem Cortex-A72-Gast die kurze Testnotiz, öffnet das Abbild in einem zweiten QEMU-Prozess mit Cortex-A53 und prüft die exFAT-Verzeichniseinträge auf dem Host. Zehn Negativfälle müssen unverändert bleiben. Die Tests verwenden ausschließlich temporäre Abbilder. Mit `python3 test_persistence.py --mac` folgen unter macOS `fsck_exfat -n` und eine schreibgeschützte Prüfung beider Notizdateien. Der serielle Monitorbefehl `p` legt auf einem angeschlossenen Testlaufwerk bei leerer Notiz die Testzeile an. Bereits vorhandener Text bleibt erhalten.

Der [RAM-Exporter](volume.py) speichert mit [QMP](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html) genau 32 MiB Gast-RAM ab `0xc0000000`. Der Befehl erzeugt ausschließlich das dreiteilige Austauschbeispiel. Die persönliche Notiz bleibt auf dem Desktop-Abbild. Bestehende Exportziele bleiben ohne `--force` erhalten. Der Import prüft über den [QEMU-Lader](https://www.qemu.org/docs/master/system/generic-loader.html) eine Kopie. Nach der Prüfung erzeugt der Gast sein internes Beispiel neu.

Unter macOS prüft `python3 test_volume.py --mac` das RAM-Abbild, bindet es schreibgeschützt ein und vergleicht alle 786.432 Testwerte. Mit `python3 test_volume.py --mounted /pfad/zum/volume` lässt sich ein bereits eingebundenes Beispiel über das jeweilige Betriebssystem lesen. Das Austauschabbild wurde schreibgeschützt mit macOS und dem [Linux-exFAT-Treiber](https://www.kernel.org/doc/html/latest/filesystems/exfat.html) in einer Alpine-Linux-VM geprüft. Das persistente Abbild bestand zusätzlich den Linux-Lesetest mit allen fünf Dateien. Das [Prüfprotokoll](Pruefprotokoll.txt) dokumentiert den Bytevergleich und die Prüfsummen. Die Prüfung unter Windows steht aus.

## Grenzen des Dateisystems

Die [eigene Implementierung](exfat.rs) orientiert sich an der [exFAT-Spezifikation von Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification). Das Profil verwendet zwei Bootregionen, eine FAT, Belegungsbitmap, Großschreibungstabelle, ein Stammverzeichnis und 4-KiB-Cluster. Die erste Datei startet bei 2 MiB. Das Profil erlaubt bis zu 30 MiB Nutzdaten und 41 zusammenhängende Dateien mit ASCII-Namen im 8.3-Format in Großbuchstaben. Ohne Echtzeituhr erhalten Dateien den Platzhalter 1. Januar 1980. Das persistente Profil akzeptiert die oben genannten fünf Dateien in ihrer festgelegten Reihenfolge. Das Betriebssystem unterstützt noch keine freie Verzeichnisverwaltung, Fragmentierung, Verschlüsselung oder physischen NVMe- und SATA-Treiber.
