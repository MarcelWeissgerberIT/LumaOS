# Tastatur des MacBook Air M4

Der [Empfänger](../keyboard.rs) verarbeitet vollständige MTP-Nachrichten in Rust. Er benötigt weder einen Heap noch externe Laufzeitbibliotheken. Der [öffentliche Gerätebaum des J713](https://github.com/aurora-silicon/adt-collection/blob/main/live/27.2/t8132-j713.txt#L4392-L4538) führt die interne Tastatur unter `/arm-io/dockchannel-mtp/mtp-transport/keyboard`. Dort sind auch ein MTP-Coprozessor und ein DART für dessen Speicherzugriff verzeichnet.

**Die Tests verwenden synthetische Nachrichten.** Auf dem M4 Air müssen die Firmware des Coprozessors, der Zugriff auf den Gerätespeicher über DART, die ASC- und RTKit-Kommunikation, die Aktivierung der Schnittstelle und der laufende Empfang über den DockChannel noch zusammen funktionieren. Ein im Gerätebaum gefundener Eintrag allein bestätigt keine Eingabe am Gerät.

## Start und Übernahme

Der [Treiber](../mtp.rs) prüft die Elternknoten, deren Eindeutigkeit und Status, den MTP-Coprozessor, das RTKit-Gerät sowie DART und dessen Mapper für Stream 0. Die sechs Gerätebereiche müssen sich über genau ein Busfenster an die erwarteten Adressen übersetzen lassen. Für die [Datenregister des DockChannel](https://github.com/aurora-silicon/linux/blob/integration/aurora/arch/arm64/boot/dts/apple/t8132.dtsi#L707-L736) ist die physische Adresse `0x394b34000` vorgesehen. Die Werte für FIFO-Größe und Stream folgen dieser Hardwarebeschreibung. Im veröffentlichten Apple-Gerätebaum sind einige Werte unkenntlich gemacht. Ein Abgleich mit der tatsächlich ausgelieferten Firmware steht aus.

**Ein übereinstimmender Gerätebaum genügt nur zur Erkennung.** Der Zugriff auf Register setzt zusätzlich die LumaOS-eigene Eigenschaft `/chosen/luma,mtp-rx-v1` eines vertrauenswürdigen Vorladers voraus. Die Apple-Firmware liefert sie nicht. LumaOS 0.9.8 enthält keinen Vorlader zum Start der MTP-Firmware. Der Test stellt die Eigenschaft in QEMU bereit. Der 32-Byte-Eintrag hat vier Little-Endian-Felder von je 64 Bit.

| Offset | Wert | Bedeutung |
| --- | --- | --- |
| 0 | 1 | Protokollversion |
| 8 | `0x394b34000` | Feste Adresse der Registerseite für Daten |
| 16 | 2048 | FIFO-Kapazität in Bytes |
| 24 | 7 | Die drei Zustände sind gemeinsam erforderlich |

Bit 0 bestätigt einen laufenden MTP mit eingerichtetem DART. Bit 1 übergibt den Empfangskanal exklusiv an LumaOS. Bit 2 garantiert, dass Anmeldung und Bereitschaftsmeldung für diesen Empfänger bereitstehen oder eintreffen. Das Feld ist eine Zustandszusage des Vorladers. Es bewirkt keine Geräteinitialisierung. Unzutreffende Angaben können den Start auf echter Hardware unterbrechen.

Nur EL1 erhält die dedizierte 16-KiB-Seite, ausschließlich lesbar, nicht ausführbar und mit dem Speichertyp Device-nGnRnE. Die [Empfangsregister](https://lore-kernel.gnuweeb.org/linux-input/20260925-apple-mtp-keyboard-final-v4-10-304c267518f4%40gmail.com/T/) liegen bei `+0x2c` für die Bytezahl und `+0x28` für das nächste Datenwort. Ein Lesezugriff auf das Datenregister entnimmt ein Wort. Der Treiber schreibt keine Register. Er verarbeitet höchstens 64 Wörter pro Abfrage. Bleiben die beiden Anmeldemeldungen länger als zwei Sekunden aus oder bleibt ein angefangenes Paket länger als eine Sekunde unvollständig, stoppt der Empfänger. Ein ungültiger Rahmen oder ein Überlauf stoppt ihn ebenfalls. Uhr und Dienste laufen weiter. Der Empfangspuffer wird nach jedem Paket und beim Abbruch gelöscht.

## Vom Paket zum Tastenzustand

1. Der Aufrufer übergibt genau ein vollständiges Paket in einem stabilen, lesbaren Speicherbereich an `Keyboard::feed`. Der Empfänger prüft 24 bis 4.096 Bytes einschließlich beider Kopfbereiche und der Prüfsumme. Die Gesamtlänge muss durch vier teilbar sein. Er prüft den Berichtskanal `0x12`, beide Längen, Nullfüllung und die Summe der Little-Endian-Wörter. Diese Summe erkennt Übertragungsfehler und ist kein Identitätsnachweis.
2. Auf der Steuerschnittstelle 0 muss eine vollständige Anmeldung `0xf0` für `keyboard` eintreffen. Der Empfänger übernimmt die Schnittstellennummer 1 bis 15 und liest den HID-Deskriptor. Erst die zugehörige Meldung `0xf1` setzt `ready()`. Der Aufrufer ist für die Reihenfolge der Pakete zuständig und muss den Zustand nach Verbindungsverlust mit `Keyboard::new()` zurücksetzen.
3. Der HID-Deskriptor bestimmt Berichts-ID, Länge und Feldpositionen. Die erste Eingabesammlung muss eine Tastatur mit acht Modifikatorbits und einem bis acht byteweise codierten Tastenslots sein. Es gibt höchstens acht Sammlungsebenen und 512 Eingabebits im Tastaturbericht. Ein zusätzlicher Medien- oder Herstellerbereich zählt zur Länge. Dessen Bits werden nicht als Tastendrücke ausgewertet. Für Ausgaben und Funktionsberichte gelten eigene Feldpositionen.
4. Ein gültiger Bericht ersetzt die Menge gedrückter Tasten. `pressed()` meldet, ob mindestens eine Taste gehalten wird. `count()` zählt aktive Tasten einschließlich Modifikatoren. `down(usage)` prüft einen einzelnen HID-Tastencode. Der Empfänger führt keine Eingabehistorie und schreibt keine Tastencodes in ein Protokoll.

| Ergebnis von `feed` | Bedeutung |
| --- | --- |
| 0 | Nachricht abgewiesen, bisheriger Zustand bleibt erhalten |
| 1 | Steuernachricht angenommen oder gleiche Tastenmenge |
| 2 | Mindestens eine neue Taste, auch bei gleichzeitigem Loslassen |
| 3 | Nur Tasten losgelassen |

Eine fragmentierte Anmeldung, HID-Langelemente, globale Push/Pop-Elemente, mehrere Tastaturberichte und beliebige Bitfelder für Einzeltasten sind außerhalb dieses ersten Profils. Auch Landeslayout, Textkomposition und die Belegung der Funktionstasten stehen aus.

## Tests

Im Verzeichnis `Kernel` mit einem stabilen Rust-Compiler ausführen.

```sh
mkdir -p build/apple
rustc --edition 2021 -Dwarnings --test apple/keyboard.rs -o build/apple/test-keyboard
./build/apple/test-keyboard
sh apple/build.sh
python3 -Bu apple/test_mtp_tree.py
python3 -Bu apple/test_mtp.py
```

Die [Tests](tests.rs) erzeugen die Pakete im Speicher. Sie prüfen unter anderem wechselnde Schnittstellennummern, Berichte mit und ohne ID, gleichzeitige Tasten, Loslassen, die Paketgrößengrenze und unveränderten Zustand bei einem fehlerhaften Paket.

Der [Baumtest](../test_mtp_tree.py) startet das Abbild mit einer gültigen Topologie ohne Übergabe und mit 55 fehlerhaften Varianten jeweils mit und ohne Übergabe. Der [FIFO-Test](../test_mtp.py) prüft weitere sechs ungültige Übergaben und führt das unveränderte Mach-O mit zwei simulierten Registern aus. Dafür belegt QEMU einen dünn besetzten virtuellen Adressbereich von 14 GiB und verwendet seinen lokalen Debugger über einen temporären Unix-Socket. Es gibt keinen Netzwerkport. Bei den Registerlesezugriffen liefert der Test die nächsten vier Bytes. Das Testprogramm prüft auch den Wechsel mit Enter und Esc, ignorierte Eingaben vor der Anmeldung, eine defekte Prüfsumme, Wiederholungen, Freigaben, Überlauf, ungültige Länge und fehlende Nachrichten. Das [Bild](../Keyboard-QEMU.png) zeigt den Zustand nach der simulierten Anmeldung.

Für den Paketaufbau dienten die [MTP-Protokollbeschreibung in m1n1](https://github.com/AsahiLinux/m1n1/blob/main/proxyclient/m1n1/fw/mtp.py) und der [veröffentlichte Linux-Entwurf für DockChannel HID](https://lore-kernel.gnuweeb.org/asahi/20260918-apple-mtp-keyboard-final-v3-8-e356464e454b%40gmail.com/) als Schnittstellenreferenzen. Die HID-Felder folgen der [USB-HID-Spezifikation 1.11, Abschnitte 6.2.2 und B.1](https://www.usb.org/sites/default/files/hid1_11.pdf). Die Paketbeispiele sind eigenständig konstruiert. Der tatsächliche Deskriptor des M4 Air bleibt am Gerät zu prüfen.
