# LumaFS 0.3 · Modellblöcke auf einem austauschbaren RAM-Laufwerk

LumaFS verbindet eine eigene [exFAT-Implementierung](exfat.rs) mit einem [Index für Modellgewichte](lumafs.rs). Das Laufwerk bleibt für andere Betriebssysteme als gewöhnliches exFAT-Volume mit drei Dateien lesbar. Die Bedeutung des Modellindex ist LumaOS-spezifisch.

## Was ein Modell davon hat

Ein Modell kann in einem großen virtuellen Fenster liegen, obwohl einzelne Gewichtsblöcke fehlen oder gerade nicht benötigt werden. Die Testdatei enthält drei Blöcke von jeweils 2 MiB. Ihr logischer Abstand muss auf dem Datenträger keinen Platz belegen. Eine binäre Suche ermittelt den angeforderten Block. Nur dieser Block wird vor dem Laden geprüft und in den Modellpool übertragen. Die explizite Gesamtprüfung `d` liest dagegen alle drei Blöcke.

| Logische Position im Modell | Position in WEIGHTS.BIN |
|---|---|
| Anfang | 0 |
| 4 GiB + 2 MiB | 2 MiB |
| 8 GiB − 2 MiB | 4 MiB |

Die beiden Prozesse aus dem [Modelltest](tasks/weights.rs) verwenden gemeinsame schreibgeschützte Abbildungen. Wird nur einem Leser das Recht für einen Block entzogen, kann der andere den Block weiterhin lesen. Die drei Blöcke sind synthetische Testdaten. Ein vollständig belegtes 8-GiB-Modell benötigt entsprechend mehr Speicher und einen größeren Datenträger.

## Export und Prüfung

Im Verzeichnis `Kernel` nach dem Build ausführen. QEMU und Python 3 sind auf dem Entwicklungsrechner erforderlich.

```sh
python3 volume.py export build/LumaFS.img
python3 volume.py check build/LumaFS.img
python3 test_volume.py
```

Der [Exporter](volume.py) speichert mit [QMP](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html) genau 32 MiB Gast-RAM ab `0xc0000000`. Bestehende Ziele bleiben ohne `--force` erhalten. Der Import prüft über den [QEMU-Lader](https://www.qemu.org/docs/master/system/generic-loader.html) eine Kopie. Die Eingabedatei wird nie als beschreibbares Laufwerk angeschlossen. Nach dem Importtest erzeugt der Gast sein internes Beispiel neu. Es gibt keine dauerhafte Rückschreibung auf die Hostdatei.

Unter macOS prüft `python3 test_volume.py --mac` zusätzlich ein eigens erzeugtes Abbild mit `fsck_exfat -n`, bindet es schreibgeschützt ein, vergleicht alle 786.432 Testwerte und hängt es wieder aus. Die [aufgezeichnete Prüfung](Pruefprotokoll.txt) war erfolgreich. Sechs beschädigte Kopien wurden abgewiesen.

Wenn das unveränderte Beispiel bereits eingebunden ist, prüft `python3 test_volume.py --mounted /pfad/zum/volume` den Dateiinhalt direkt über das jeweilige Betriebssystem. Dieser Modus benötigt weder QEMU noch Administratorrechte. Er liest nur die drei Beispieldateien.

## Format und Kompatibilität

Der Formatierer orientiert sich an der [exFAT-Spezifikation von Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification). Das Austauschformat wird von [macOS](https://support.apple.com/guide/disk-utility/file-system-formats-dsku19ed921c/mac), Windows und dem [Linux-exFAT-Treiber](https://www.kernel.org/doc/html/latest/filesystems/exfat.html) unterstützt. Die Treiber von macOS und Linux konnten das konkrete Testabbild schreibgeschützt lesen. Der Linux-Test lief unter Alpine Linux in einer eigenen ARM64-VM mit dem Dateisystemtreiber des Linux-Kernels. Der Inhalt aller drei Dateien stimmte dort bytegenau mit den erwarteten Daten überein. Unter Windows steht die Prüfung noch aus. Eine Rohdatei ohne Partitionstabelle benötigt je nach System ein geeignetes virtuelles Blockgerät.

- **Profil** – 512-Byte-Sektoren, 4-KiB-Cluster, zwei Bootregionen, FAT, Belegungsbitmap, Großschreibungstabelle und ein Stammverzeichnis. Die erste Datei startet bei 2 MiB. Maximal 30 MiB Nutzdaten, 41 zusammenhängende Dateien und Namen im ASCII-8.3-Format mit Großbuchstaben. Ohne Echtzeituhr erhalten Dateien den Platzhalter 1. Januar 1980.
- **Dateien** – `README.TXT` beschreibt das Beispiel. `WEIGHTS.BIN` enthält die Nutzdaten. `MODEL.IDX` speichert die Zuordnungen. Alle Zahlen sind 64-Bit-Werte in Little Endian. Der 48-Byte-Kopf besteht aus `LUMAFS01`, logischer Länge, Blockgröße, Anzahl und zwei Prüfsummen über die Tabelle. Jeder 32-Byte-Eintrag enthält logischen Offset, Dateioffset und zwei Prüfsummen über die Blockdaten.
- **Änderungserkennung** – Für jedes 64-Bit-Wort wird die erste Summe um den Wert und die zweite um die neue erste Summe erhöht, jeweils modulo 2⁶⁴. Diese Summen erkennen typische Beschädigungen. Gegen gezielte Manipulation schützen sie nicht. Für echte Modellpakete ist ein gesonderter Herkunftsnachweis erforderlich.
- **Einschränkungen** – Die Implementierung liest das eigene, eng festgelegte Profil. Änderungen durch andere Betriebssysteme können neue Verzeichnisse, fragmentierte Dateien oder weitere Metadaten erzeugen, die der Import ablehnt. Allgemeiner exFAT-Schreibzugriff, Verzeichnisse, Löschen, Wiederherstellung nach Stromausfall und native Laufwerkstreiber stehen noch aus.
