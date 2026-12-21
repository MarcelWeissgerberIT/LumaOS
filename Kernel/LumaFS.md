# LumaFS 0.6 und 0.7 · Verschlüsselte Dateien im Gast

LumaOS speichert Notizen, Ordner und Dateien auf dem verschlüsselten Laufwerk `data/LumaFS-0.6.img`. Der Rust-Kernel ver- und entschlüsselt die Inhalte im Gast und greift über VirtIO auf das Laufwerk zu. Der allgemeine Dateiimport erlaubt bis zu **120 MiB**. Die App-Installation unterstützt im erweiterten Format Programmdateien bis **384 MiB**. Das Notizfenster bearbeitet Texte bis 4096 Bytes.

**Die Passphrase lässt sich nicht zurücksetzen.** Sie wird beim ersten Start zweimal abgefragt. Für spätere Starts wird dieselbe Passphrase benötigt. Solange LumaOS läuft, sind Dateien im Gast zugänglich. Die Verschlüsselung ist für ruhende Daten gedacht. Die eigene Implementierung ist experimentell und hat kein unabhängiges Sicherheitsaudit durchlaufen.

## Umstieg auf LumaDB 1.2

**Vor dem ersten regulären Start die VM beenden und `data/LumaFS-0.6.img` vollständig sichern.** Desktop und Terminal erweitern bestehende 256- und 512-MiB-Abbilder automatisch, auch wenn du anschließend nur Daten liest. Der [Starter](launch.py) legt eine private Kopie an. Bei 256 MiB stellt der Gast außerdem die Dateisystem-Metadaten auf `LVAULT07` um. Erst nach erfolgreicher Prüfung von LumaFS und [LumaDB](LumaDB.md#deutsch) ersetzt die Kopie das alte Abbild. Bewahre die Sicherung für ältere Kernel auf.

Das [erweiterte Abbild](LumaDB-Volumes.md#deutsch) enthält den 4-KiB-Kopf des Starters, 512 MiB LumaFS und zwei zusätzliche Bereiche zu je 1 GiB ausschließlich für LumaDB. Auf Dateisystemen mit Unterstützung für Sparse-Dateien belegen unbeschriebene Bereiche zunächst wenig Platz. Eine Sicherung kann die gesamte logische Größe benötigen. Die automatische Verdichtung macht Platz innerhalb von LumaDB wiederverwendbar. Der belegte Speicher auf dem Host kann dabei gleich bleiben.

## Große Programme ab LumaOS 0.9.2

Einzelne Dateiübertragungen und App-Installationen funktionieren auch ohne die LumaDB-Erweiterung. Passt ein Programmpaket einschließlich 32-Byte-Kopf nicht in die 120-MiB-Dateigrenze eines alten 256-MiB-Laufwerks, erweitert der Starter LumaFS auf 512 MiB. Der [Codex-Test](test_codex.py) prüft den Umstieg mit einem bestehenden Text, einem fehlerhaften Paket und der unveränderten Codex CLI.

**Vor einer dauerhaften Installation die VM beenden und das vollständige Abbild sichern.** Der Starter vergrößert zunächst eine private Kopie. Der Gast prüft die alte Generation, erweitert die Blockzuordnung und schreibt die neue Generation mit der bisherigen Passphrase. Erst nach erfolgreicher Installation ersetzt der Starter das alte Abbild am selben Pfad. Für die Kopie und die Eingabedatei wird zusätzlicher freier Speicher auf dem Host benötigt. Fehlt im Gast Platz für die neuen Blöcke, wird der Import abgewiesen.

Das neue Format trägt die Gastkennung `LVAULT07`. Frühere LumaOS-Versionen können es nicht öffnen. Nach Entfernen der App bleibt das erweiterte Laufwerk bestehen. **Der normale Dateiexport schreibt Klartext**, bei `Programme/codex.lx` einschließlich des Paketkopfes. Die App selbst sieht nur ihr [flüchtiges privates Verzeichnis](linux/README.md).

## Lokales Gedächtnis von LumaFLY

Der [Kernel](agent/fly_db.rs) speichert die 4096 Bytes von LumaFLY in einer privaten Transaktion von [LumaDB](LumaDB.md). Von älteren Laufwerken liest er die bisherige Seite in den Metadaten zunächst unverändert. Die erste Änderung überträgt die Seite in elf Einträge. Beim nächsten Speichern der Dateisystem-Metadaten wird die alte Seite durch eine Versionsmarkierung ersetzt. Die folgende Tabelle zeigt die Positionen der alten Seite und der weiterhin verwendeten Zähler. Die Seite hat keinen Dateipfad. Die Dateisuche, die Projektshell und der normale Dateiexport erreichen diese Seite daher nicht. Auf einem neuen Laufwerk ist sie leer. Auf dem klassischen exFAT-Profil ist diese Funktion deaktiviert.

| Bereich innerhalb einer Metadatengeneration | LVAULT06 | LVAULT07 |
|---|---|---|
| LumaScript direkt nach der Blockzuordnung, 8192 Bytes | `0x144800` | `0x184800` |
| Zähler für Datei- und Ordner-IDs, 2048 Bytes | `0x146800` | `0x186800` |
| LumaFLY vor LumaDB, 4096 Bytes | `0x147000` | `0x187000` |
| Optionale Fensterzustände, 98.304 Bytes | `0x150000` | `0x190000` |

Die [Lernerkennung](agent/fly_learn.rs) belegt bisher freie Felder derselben Seite. Dazu zählen die Schalter für Lernen und Modellwahl, die Herkunft automatisch erkannter Einträge und bis zu acht Vergleichswerte für ausgenommene Begriffe und Routinen. Eine erledigte Einzelerinnerung kann die lokale Minute des Termins für den Vergleich mit späteren Erinnerungen behalten. Das Abschalten des Lernens löscht diese Zeitmerkmale und pausiert erkannte Routinen. Die Vergleichswerte dienen nur dem Filtern und sind keine kryptografische Anonymisierung. Mit `fly lernen zuruecksetzen` entfernst du sie.

[App-übergreifende Abläufe](LumaFLY.md#app-übergreifende-abläufe) teilen sich die acht Aufgabenplätze mit Erinnerungen und Sicherungen. Für den neuen Typ 3 belegen Ziel, Erinnerungsabstand, Dokumentnummern und Lebensdauer der Ergebnisse den hinteren Teil des bisherigen Beschriftungsfelds. Die öffentliche Beschriftung bleibt auf 23 Bytes begrenzt. Nur der Kernel kennt die Zuordnung zu den Dokumenten. Ältere Laufwerke bleiben lesbar. Ein älterer Kernel kennt Typ 3 nicht und kann LumaFLY mit solchen Einträgen nicht laden.

Beim Löschen erhöht der [Dateibaum](fs/tree.rs) den Zähler der freigegebenen ID in derselben Transaktion. So lässt sich auch nach einem Neustart erkennen, wenn ein neuer Ordner den Namen und die ID eines gelöschten Projekts übernommen hat. Umbenennen und Verschieben erhalten den Zähler. Beim Vergrößern des Laufwerks verschiebt der Kernel die Zähler und die LumaFLY-Seite vor der Erweiterung der Blockzuordnung. Die Seite endet unmittelbar vor dem reservierten Bereich für die Codex-Anmeldung.

Das LumaDB-Protokoll hat einen eigenen Bestätigungspunkt. Ein gemeinsam mit einer Aufgabe erzeugtes Dokument und der Aufgabenstatus werden getrennt gespeichert. Ein vollständiges Backup schließt den gespeicherten Zustand von LumaFLY ein. Nach dem Vergessen eines Eintrags können ältere Generationen und Sicherungskopien ihn weiterhin verschlüsselt enthalten. Verwende nach der Umstellung einen Kernel mit passender LumaDB-Unterstützung. Ältere Kernel führen die Zähler beim Löschen nicht fort und können die Seite beim Vergrößern verwerfen.

## App-Zustände von LumaScript

**Vor dem ersten Speichern eines Fensterzustands die VM beenden und das vollständige Abbild sichern.** Erst das Speichern von `window`-Daten oder das Bestätigen einer App-Erweiterung aktiviert den zusätzlichen Bereich. Frühere Kernel können das erweiterte Abbild danach auch nach dem Zurücksetzen der App nicht öffnen. Das Lesen und Prüfen alter Skripte und das Speichern klassischer `app`-Werte erhalten das bisherige Format.

Der authentisierte Gastkopf enthält bei Byte 40 die little-endian kodierte Länge der Erweiterung, entweder 0 oder `0x18000`. Pro Datei-ID stehen 384 Byte für vier Werte und acht Listenzeilen zu je 32 Byte zur Verfügung. Beim Vergrößern des Laufwerks wird dieser Bereich vor dem Ausbau des Blockindex verschoben. Die [Tests](test_script_forms.py) prüfen auch ein früheres Abbild, die Vergrößerung und das erneute Öffnen.

Ein Formular und seine Tastenaktion speichern gemeinsam. **App erweitern** legt nach einer Vorschau eine eigene Markdown-Datei mit den zuletzt gespeicherten Werten in derselben Generation an. Eine gewöhnliche Dateikopie erhält nur den Quelltext.

Eine [LumaScript-App](LumaScript.md#deutsch) setzt beim nächsten Öffnen dort fort, wo du aufgehört hast. Nach dem Drücken einer Taste speichert der [Kernel](agent/script_state.rs) den geänderten Wert standardmäßig in den verschlüsselten Metadaten von LumaFS, bevor er ihn anzeigt. Fenster mit [`database local`](LumaDB-Apps.md#deutsch) speichern Änderungen in LumaDB. Die Markdown-Datei bleibt unverändert. `fly script reset NAME` löscht den gespeicherten Zustand dieser App und öffnet sie wieder mit ihrem Anfangswert. Ein Zurücksetzen des LumaFLY-Gedächtnisses lässt deine Apps unverändert.

Mit `reset daily` zwischen `state` und `show` speichert LumaScript auch den lokalen Kalendertag der letzten Änderung. Beim ersten Öffnen nach Mitternacht beginnt die App wieder mit ihrem Anfangswert. Bleibt sie über Nacht offen, zählt der erste Tastendruck vom Anfangswert aus weiter. Hierfür verwendet der Kernel die beim Start ermittelte Zeitzone. Fehlt die Uhrzeit oder wurde das Datum zurückgestellt, bleibt der Wert erhalten. Dafür wird kein Platz im Aufgabenplaner benötigt.

Jede Datei-ID hat einen reservierten Platz von 32 Bytes. Darin stehen eine Versionskennung, der Typ, der Zahlenwert oder die Nummer der gewählten Textoption, der Lebensdauerzähler und die ersten 16 Bytes des SHA-256-Prüfwerts des vollständigen Markdown-Dokuments. Beim erneuten Öffnen ermittelt der Interpreter Anzeige und Bedingung aus dem Skript. Ein Umbenennen erhält den Zustand. Bei abweichendem Dateiinhalt gilt der Anfangswert. Wird der identische Inhalt wiederhergestellt, bevor du den Zustand änderst oder zurücksetzt, passt der bisherige Eintrag wieder. Die Kopie und das Original entwickeln sich unabhängig weiter. Das Löschen einer Datei gibt ihren Zustand in derselben Transaktion frei.

Auf älteren LumaFS-Laufwerken ist der reservierte Bereich leer. Beim Vergrößern übernimmt der Kernel die Tabelle zusammen mit den ID-Zählern und der LumaFLY-Seite. Verwende dafür einen Kernel mit Unterstützung für App-Zustände. Ein vollständiges Laufwerksabbild enthält auch die Zustände. Ein Export einzelner Markdown-Dateien enthält nur den Quelltext.

## Codex-Anmeldung

Ab 0.9.3 nutzt der [Sitzungsstarter](linux/Codex.md) bei `LVAULT07` 32 KiB der authentisierten Basismetadaten ab Offset `0x188000`. Der Blockindex endet bei `0x184800`. Hinter Kennung und Länge stehen höchstens 32.752 Bytes für eine einzige Identität. Dieser Bereich ist keinem regulären Dateipfad zugeordnet. Ein App-Export enthält keine dort gespeicherte Anmeldung. Ein vollständiges Abbild oder Backup enthält sie verschlüsselt.

Die lokale Shell erhält keinen Zugriff auf den Anmeldebereich. Im [Projektmodus](linux/Codex.md#projektshell) bekommt `lsh` ein eigenes temporäres verschlüsseltes Laufwerk. Das Projektabbild wird getrennt davon als temporäre Datei in den Gast geladen und anschließend vom Starter entfernt. Vorgeschlagene Texte bleiben zwischen Befehlen im RAM des Starters. `ask`, `edit` und `agent` verarbeiten Fragen und Antworten im Gast-RAM. Eine fehlende Anmeldedatei darf eine bestehende Identität nur bei einem ausdrücklichen `logout` löschen. Die bestätigte [Übernahme](linux/Codex.md#projektänderungen-prüfen) ersetzt die zuvor ausgewählte Datei auf dem Entwicklungsrechner.

Vor einer Deinstallation bei Bedarf `python3 -B codex.py logout` ausführen. Das Entfernen des Programmpakets behält die Identität. Eine lokale Abmeldung entfernt sie aus der aktiven Generation. Vorherige Generationen, Kopien und Backups können frühere Anmeldedaten enthalten. Das lokale Abmelden widerruft keinen API-Schlüssel beim Anbieter.

## Start und erste Datei

Im Verzeichnis `Kernel` den Desktop mit `python3 desktop.py` starten. `python3 launch.py --terminal` öffnet den Agenten im Terminal.

1. Im Desktop **Dateien** öffnen. Über **+ Ordner** etwa `Projekte` anlegen und mit der Eingabetaste öffnen.
2. **+ Datei** wählen und `Text 01` eingeben. Die App schlägt `Text 01.md` vor. Die Datei öffnen, in der Notizen-App schreiben und mit **Strg+S** oder **Speichern** sichern.
3. Auf **Gespeichert** warten. Nach dem Neustart und Entsperren dieselbe Datei erneut öffnen.

Die Pfeiltasten wechseln die Auswahl. Der Eintrag `..` führt zum übergeordneten Ordner. **Kopieren** übernimmt den gespeicherten Stand einer Datei oder eines ganzen Ordners. **Ausschneiden** bereitet das Verschieben vor. Im Zielordner **Einfuegen** wählen. Beim Kopieren lässt sich dort auch ein neuer Name eingeben. Die Kopie bleibt anschließend unabhängig vom Original. Das Löschen erfordert eine Bestätigung und funktioniert bei Ordnern nur, wenn sie leer sind. Es gibt keinen Papierkorb.

In **Meine Dateien** heißt die feste Notiz auf neuen Laufwerken `NOTE.MD`. Ältere Laufwerke behalten `NOTE.TXT`. Sie lässt sich bearbeiten, ihr Name und ihr Ort sind geschützt. Dieser Eintrag zählt zusätzlich zu den selbst angelegten Dateien.

## Dateien zwischen Host und Gast übertragen

LumaOS vor der Übertragung beenden. Im folgenden Beispiel existieren auf dem Host die Datei `messwerte.bin` und im Gast der Ordner `Projekte`. Jeder Befehl startet einen eigenen Gast, fragt die Passphrase ab und beendet den Gast anschließend.

```sh
python3 launch.py --import-file ./messwerte.bin --name Projekte/Daten.bin
python3 launch.py --export-file Projekte/Daten.bin --to ./ausgabe.bin
```

Der [Starter](launch.py) überträgt beim Import nur die gewählte Datei in einen festen Gastpuffer. Der [Kernel](transfer.rs) löst den Pfad ab dem Nutzerordner auf. Ein Import legt eine neue Datei an. Bereits vorhandene Ziele bleiben erhalten. Für den Export liest der Gast die Datei in geprüften Abschnitten. Erst nach einem vollständigen Erfolg übernimmt der Starter den freigegebenen Puffer über QMP und legt das Ziel an. **Eingabedatei und Export auf dem Host bleiben Klartext.** Die Befehlszeile kann die angegebenen Pfade enthalten.

| Eigenschaft | Grenze |
|---|---|
| Eigene Dateien und Ordner zusammen | 255 |
| Direkte Einträge je Ordner | 42 |
| Text im Notizfenster | 0 bis 4096 Bytes |
| Dateigrenze | 120 MiB bei `LVAULT06`, 384 MiB plus 32 Bytes bei `LVAULT07` mit und ohne LumaDB-Erweiterung |
| Datenbereich für Dateien über 4096 Bytes | 4.000 oder 8.096 Blöcke zu je 64 KiB, insgesamt 250 oder 506 MiB |
| Datei- und Ordnernamen | 1 bis 15 druckbare ASCII-Zeichen |
| Pfad für Import und Export | bis 128 ASCII-Zeichen einschließlich der Trennzeichen |

Namen behalten ihre Schreibweise. Innerhalb eines Ordners gelten etwa `Plan.md` und `PLAN.MD` als derselbe Name. Führende oder abschließende Leerzeichen, ein abschließender Punkt und die Zeichen `" * / : < > ? \ |` sind ausgeschlossen. Leerzeichen im Namen sind erlaubt. Der Kernel lehnt Namenskonflikte ab und verhindert, dass ein Ordner in sich selbst oder einen seiner Unterordner verschoben oder kopiert wird.

Der [Dateibaum](fs/tree.rs) behält beim Umbenennen und Verschieben die Datei-ID bei. Beim Löschen wird sie wieder frei. Vor dem Kopieren prüft der Kernel den Platz für den gesamten Teilbaum. Die [Dateischnittstelle](fs/bulk.rs) erlaubt Imports, abschnittsweises Lesen und Änderungen einzelner Bereiche. Dateien über 4096 Bytes öffnet die Notizen-App als schreibgeschützte Vorschau. Die Tasten `n` und `p` blättern vor und zurück. Jede Seite enthält bis zu 4096 Bytes. Die Vorschau zeigt nicht druckbare Zeichen außer Zeilenvorschüben als Punkte. Der Kernel verhindert das Überschreiben einer großen Datei mit einem kurzen Notiztext. Zum Bearbeiten großer Dateien auf dem Host eine Kopie exportieren und unter einem neuen Namen importieren.

## Bestehende Laufwerke und Sicherung

Fehlt `data/LumaFS-0.6.img`, prüft der Starter beim ersten regulären Start im Verzeichnis `data` zuerst `LumaFS-0.5.img`, dann `LumaFS-0.4.img`. Eine vorhandene ältere Version wird als Kopie in den Gast geladen. Der Kernel prüft alle 32 MiB des alten Profils, übernimmt die feste Notiz und den Dateibaum und schreibt die neue verschlüsselte Version. Der Import ist nur auf einem vollständig leeren Ziel möglich. Bei einer vorhandenen älteren Version vor der ersten Dateiübertragung einmal regulär starten.

**Das alte Abbild bleibt unverändert und unverschlüsselt.** Änderungen im neuen Laufwerk werden nicht zurückgeschrieben. Wenn der Gast die alte Version ablehnt, die alte Datei sichern und die Ursache prüfen. Für ein Backup der neuen Version QEMU beenden und `data/LumaFS-0.6.img` vollständig einschließlich des Kopfes kopieren. Die Passphrase getrennt aufbewahren. Das 0.6-Abbild hat ein eigenes Format. exFAT-Reparaturprogramme sind dafür ungeeignet.

## Was die Verschlüsselung schützt

Der [Starter](launch.py) legt vor dem virtuellen Laufwerk einen 4096-Byte-Kopf mit Formatkennung und 32 zufälligen Salt-Bytes an. Der [grafische Gast](account_kdf.rs) oder beim Terminalstart der Host leitet mit [PBKDF2-HMAC-SHA256](https://docs.python.org/3/library/hashlib.html#hashlib.pbkdf2_hmac) und [600.000 Durchläufen](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html#pbkdf2) einen 32-Byte-Schlüssel aus der Passphrase ab. Bei der [grafischen Anmeldung](Accounts.md#deutsch) erhält der Gast nur den Salt und 16 frische Zufallsbytes über eine anonyme Pipe. Das Passwort wird direkt im Gast eingegeben. Beim Terminalstart überträgt der Starter den abgeleiteten Schlüssel und 16 frische Zufallsbytes über die Pipe. QEMU und das Hostsystem müssen vertrauenswürdig sein. Wer den laufenden Gast oder dessen Speicher kontrolliert, kann auf entschlüsselte Daten zugreifen.

Die [Implementierung](crypto.rs) verwendet XChaCha20-Poly1305. Die zugrunde liegende Kombination von Verschlüsselung und Authentifizierung ist in [RFC 8439, Abschnitt 2.8](https://www.rfc-editor.org/rfc/rfc8439.html#section-2.8) beschrieben. Die erweiterte Nonce folgt dem [XChaCha-Entwurf, Abschnitt 2](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03#section-2). Die [Testvektoren](crypto/tests.rs) laufen im Gast. Ein Sitzungswert aus 16 Zufallsbytes und ein fortlaufender 64-Bit-Zähler ergeben die 24-Byte-Nonce je Verschlüsselung. Der Starter muss für jeden Start neue Zufallsbytes liefern. Ein bereits laufender VM-Zustand darf für weitere Schreibvorgänge nicht geklont oder zurückgespult werden.

Dateinamen, Verzeichnisse, Zuordnungen, Dateilängen, Notiz und Nutzdaten werden verschlüsselt und authentifiziert. Sichtbar bleiben unter anderem das Format, die Größe des Abbilds, der Salt, der aktive Metadatenbereich und die Nonce des letzten Schreibvorgangs. Die Belegung und Änderungen des Hostabbilds können Rückschlüsse auf Schreibmuster zulassen. Das System schützt nicht vor dem vollständigen Ersetzen durch ein älteres, gültiges Abbild. Gelöschte Dateien können als alte verschlüsselte Blöcke erhalten bleiben.

### Schreiben und Wiederöffnen

Der [VirtIO-Treiber](storage.rs) verwendet für LumaFS ein eigenes Blockgerät mit MMIO-Version 2 und Queue 0. CPU 0 sendet einen Auftrag nach dem anderen mit höchstens 128 KiB und prüft Antwortlänge, Status und Zeitlimit. Die alten Laufwerke haben 524.288 oder 1.048.576 Sektoren zu je 512 Byte. Das erweiterte Laufwerk hat 5.242.880 Sektoren (2,5 GiB). Der Starter kennzeichnet es mit `LUMADB11` ab Byte 40 des 4096-Byte-Kopfes auf dem Host. Die Gast-Offsets beginnen direkt hinter diesem Kopf.

| Gast-Offset | Inhalt |
|---|---|
| `0` | 512-Byte-Sektor mit `LVAULT06` oder `LVAULT07`, Auswahl A/B, Nonce und 16-Byte-Tag für die Metadaten |
| `0x1000` bis vor `0x200000` | [LumaDB](LumaDB.md#deutsch) mit zwei Kopfsektoren und einem unabhängigen verschlüsselten Log |
| `0x200000` und `0x400000` | Abwechselnd genutzte, verschlüsselte Metadatenbereiche zu je `0x150000` bzw. `0x190000` Bytes plus optional `0x18000` Bytes |
| `0x600000` bis vor `0x10000000` bei `LVAULT06` bzw. `0x20000000` bei `LVAULT07` | Verschlüsselte Blöcke für große Dateien |
| `0x20000000` bis vor `0x60000000` | Erweiterung der ersten LumaDB-Bank ab Eintrag 2.033 |
| `0x60000000` bis vor `0xa0000000` | Erweiterung der zweiten LumaDB-Bank ab Eintrag 2.033 |

Beim Öffnen prüft der [Kernel](vault.rs) zuerst die Authentifizierung des aktiven Metadatenbereichs einschließlich des ersten Sektors. Erst danach wertet er die enthaltenen Längen und Verweise aus. Der Bereich enthält den Verzeichnisindex, die Notiz, kleine Dateien und die Zuordnung aller großen Dateien. Jeder [Datenblock](vault/blocks.rs) hat einen eigenen Authentifizierungstag. Die Datei-ID, die logische Position und die physische Blocknummer werden mitgeprüft. Ein Datenblock wird beim Lesen geprüft. Mit `python3 launch.py --monitor` und der Taste `k` lässt sich zusätzlich eine Leseprüfung sämtlicher großer Dateien auslösen.

1. Vor dem Schreiben vergleicht der Gast den ersten Sektor und die aktiven verschlüsselten Metadaten mit seinem letzten geprüften Stand.
2. Bei Teiländerungen schreibt er nur die berührten Datenblöcke an freie Positionen. Die bisherige Version bleibt lesbar. Dafür muss Platz für die neuen Blöcke verfügbar sein.
3. Der Gast schreibt den anderen Metadatenbereich, fordert einen Flush an und prüft die geschriebenen Bytes durch erneutes Lesen.
4. Zum Schluss schreibt er den ersten Sektor mit dem neuen Tag und der Auswahl des Metadatenbereichs, fordert erneut einen Flush an und liest den Sektor zur Kontrolle zurück.

Bei einem Abbruch vor dem letzten Sektor bleibt die vorherige Generation ausgewählt. Ein nur teilweise geschriebener erster Sektor kann das gesamte Abbild unlesbar machen. Die Dauerhaftigkeit hängt davon ab, dass QEMU und der Host Flush-Anforderungen honorieren. Bei einer fehlgeschlagenen Authentifizierung verweigert der Gast den Zugriff. Es gibt keine automatische Reparatur und keine automatische Rückkehr zu einer älteren Generation.

## Klassisches Profil und Modelltest

Die [exFAT-Implementierung](exfat.rs) bleibt für den Import alter Versionen, Kompatibilitätstests und den RAM-Export erhalten. Sie orientiert sich an der [Spezifikation von Microsoft](https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification). Das klassische 32-MiB-Laufwerk ist unverschlüsselt. Seine Prüfsummen erkennen typische Beschädigungen, liefern aber keinen Echtheitsnachweis. Der Eintrag `LUMA.SYS` bestimmt die Namen im klassischen Profil. Neue Laufwerke verwenden die Kennung `LUMAMD01` und benötigen den aktualisierten Kernel. Ein vorhandenes Profil mit `LUMAST04` behält beim Speichern und beim Import in ein verschlüsseltes Laufwerk die alten Namen `README.TXT` und `NOTE.TXT`. Dadurch bleibt eine zusätzlich vom Nutzer angelegte `NOTE.MD` unabhängig von der festen Notiz. Unbekannte Kennungen werden abgewiesen.

Das aktuelle Profil enthält die folgenden Einträge.

| Eintrag | Inhalt | Im RAM-Export |
|---|---|---|
| `WEIGHTS.BIN` | Drei synthetische Gewichtsblöcke zu je 2 MiB | ja |
| `MODEL.IDX` | 144 Bytes mit logischen und physischen Positionen sowie Prüfsummen | ja |
| `README.MD` | Markdown-Beschreibung des Austauschbeispiels | ja |
| `NOTE.MD` | Feste Notiz bei Offset `0x802000` | nein |
| `LUMA.SYS` | Kennungen, Nutzlänge und Prüfsummen bei `0x803000` | nein |
| `FILES.IDX` | 16 KiB Verzeichnisindex bei `0x804000` nach Erweiterung | nein |
| `USER` | Nutzerordner bei `0x808000` nach Erweiterung | nein |

Das klassische Profil verwendet zwei Bootregionen, eine FAT, Belegungsbitmap, Großschreibungstabelle, ein Stammverzeichnis und 4-KiB-Cluster. Der Gast prüft beim Import Feldgrenzen, freie Plätze, Elternbeziehungen, Zyklen, Namenskonflikte und die Zahl der Einträge. Aus dem geprüften Index erzeugt er die erwarteten exFAT-Einträge und die Bitmap. Danach vergleicht er alle 32 MiB. Bei der Übernahme in die verschlüsselte Version bleiben die synthetischen Testgewichte im Gast-RAM.

Ein virtuelles Modellfenster kann größer sein als die Summe seiner geladenen Blöcke. Der [LumaFS-Index](lumafs.rs) verknüpft die logische Position mit dem Ort in `WEIGHTS.BIN`. Der [Modellspeicher](model.rs) stellt die Blöcke auf Anforderung bereit und kann sie mehreren Prozessen schreibgeschützt zugänglich machen. Die Beispieldaten sind unabhängig von den Gewichten des [Klassifikators](Intent.md) und des Sprachmodells.

| Logische Position im Modell | Position in WEIGHTS.BIN |
|---|---|
| Anfang | 0 |
| 4 GiB + 2 MiB | 2 MiB |
| 8 GiB − 2 MiB | 4 MiB |

Alle Felder des Modellindex sind 64-Bit-Werte in Little Endian. Der 48-Byte-Kopf besteht aus `LUMAFS01`, logischer Länge, Blockgröße, Anzahl und zwei Prüfsummen über die Tabelle. Jeder 32-Byte-Eintrag enthält logischen Offset, Dateioffset und zwei Prüfsummen über die Blockdaten. Die erste Summe addiert die Wörter, die zweite die jeweiligen Zwischenstände der ersten Summe. Beide rechnen modulo 2⁶⁴.

Eine binäre Suche ermittelt den angeforderten Block. Nur dieser Block wird vor dem Laden in den Modellpool geprüft und übertragen. Die explizite Gesamtprüfung `d` liest alle drei Blöcke. Der [EL0-Test](tasks/weights.rs) prüft unter anderem, dass ein Leser nach dem Entzug eines Blocks scheitert und ein zweiter weiter darauf zugreifen kann.

## Tests und Austausch

Nach dem Build im Verzeichnis `Kernel` ausführen. QEMU und Python 3 werden auf dem Entwicklungsrechner benötigt.

```sh
python3 test_vault.py --large
python3 -B test_db_volume.py
python3 -B test_script_state.py
python3 test_persistence.py
python3 desktop.py --check
python3 volume.py export build/LumaFS.img
python3 volume.py check build/LumaFS.img
python3 test_volume.py
```

Der [Verschlüsselungstest](test_vault.py) verwendet temporäre Rohabbilder und übergibt kurzlebige Testschlüssel wie der Starter über eine Pipe. Er prüft eine Teiländerung über eine Blockgrenze hinweg, das unabhängige Kopieren, einen Neustart auf Cortex-A53, die Ablehnung eines falschen Schlüssels und beschädigter Kopf-, Metadaten- und Datenbereiche. Er bildet einen Abbruch nach den Metadaten und vor dem ersten Sektor nach. Weitere Fälle prüfen ein fremdes Volume und den Import des 0.5-Dateibaums. Mit `--large` folgen zusätzlich eine 120-MiB-Datei, ihre Kopie, eine Teiländerung, die Platzgrenze und der bytegenaue Vergleich nach einem Neustart.

Der [Test für App-Zustände](test_script_state.py) prüft Neustarts, die Zuordnung zu Dateien, die Größenänderung des Laufwerks, das Zurücksetzen und einen abgewiesenen Schreibvorgang. Mit `--legacy-kernel /pfad/zum/kernel.elf` und einem Kernel aus `77a47cf` prüft er zusätzlich den Umstieg von der ersten LumaScript-Version.

Der [klassische Persistenztest](test_persistence.py) prüft das alte exFAT-Profil, die Übernahme der 0.4-Notiz, Verzeichnisoperationen und 19 Negativfälle. Mit `--mac` folgen unter macOS `fsck_exfat -n` und eine schreibgeschützte Prüfung beider alten Formate. Der Monitorbefehl `p` legt bei leerer Notiz die Testzeile an. Bereits vorhandener Text bleibt erhalten. Der Befehl `z` zeigt die Anzahl der eigenen Einträge in der obersten Ebene.

Die Tests [test_markdown_storage.py](test_markdown_storage.py) und [test_markdown.py](test_markdown.py) akzeptieren zusätzlich `--legacy-kernel /pfad/zum/kernel.elf`. Mit einem lokal gebauten Kernel aus dem Stand `222920c` prüfen sie auch die Übernahme älterer Laufwerke und gespeicherter LumaFLY-Ergebnisse.

Der [RAM-Exporter](volume.py) speichert mit [QMP](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html) genau 32 MiB Gast-RAM ab `0xc0000000`. Der Befehl erzeugt ausschließlich das dreiteilige Austauschbeispiel. Notiz und eigene Dateien bleiben auf dem Desktop-Abbild. Bestehende Exportziele bleiben ohne `--force` erhalten. Der Import prüft über den [QEMU-Lader](https://www.qemu.org/docs/master/system/generic-loader.html) eine Kopie. Nach der Prüfung erzeugt der Gast sein internes Beispiel neu.

Unter macOS prüft `python3 test_volume.py --mac` das RAM-Abbild, bindet es schreibgeschützt ein und vergleicht alle 786.432 Testwerte. Mit `python3 test_volume.py --mounted /pfad/zum/volume` lässt sich ein bereits eingebundenes Beispiel über das jeweilige Betriebssystem lesen. Die [frühere Linux-Prüfung](Pruefprotokoll.txt) betrifft das klassische exFAT-Profil.
