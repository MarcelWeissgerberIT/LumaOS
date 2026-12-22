# Bildformate in Zunder

[Zunder](Browser.md) dekodiert Bilder im unprivilegierten Browserprozess. Der [Rust-Decoder](apps/browser/image.rs) verarbeitet die Bilddaten lokal. Er liest weder Dateien noch Netzwerkadressen. Der [Ressourcendienst](apps/browser/assets.rs) verwaltet die Abrufe getrennt davon. Eine Antwort mit unbekanntem Format oder einem Decoderfehler liefert keine Anzeigefläche.

## Unterstützte Formate

| Format | Merkmale | Grenzen |
|---|---|---|
| [PNG](apps/browser/image/png.rs) | Graustufen, indizierte Farben, RGB, Alpha und `tRNS`, alle fünf Zeilenfilter, Adam7 | Bis zu 2.048 Blöcke und 360 KiB entpackte Bildzeilen. Bei 16-Bit-Kanälen wird das obere Byte angezeigt. Bei APNG wird nur das Standardbild gelesen. |
| [JPEG](apps/browser/image/jpeg.rs) | 8-Bit-Baseline mit Huffman-Codes, Graustufen, YCbCr oder RGB, ganzzahlige inverse Kosinustransformation, Neustartmarken | Ein Scan in der Komponentenreihenfolge des Bildkopfs. Farbauflösung 4:4:4, 4:2:2, 4:4:0 oder 4:2:0. Kein progressives JPEG, CMYK oder EXIF-Drehen. |
| [GIF](apps/browser/image/gif.rs) | GIF87a und GIF89a mit LZW, transparentem Paletteneintrag, lokaler oder globaler Farbtabelle und Zeilensprung | Ein Einzelbild. Mehrere Bilder und eingebettete Textflächen werden abgewiesen. |
| [BMP](apps/browser/image.rs) | Unkomprimierte 24- oder 32-Bit-Raster, beide Zeilenrichtungen, Windows-Bildkopf mit 40 Byte | Das reservierte vierte Byte wird ignoriert. Keine Farbmasken oder Lauflängenkodierung. |

Pro Bild sind bis zu **256 KiB Eingabe**, **1.024 Pixel je Achse** und **65.536 Pixel insgesamt** möglich. Eine Grafik mit 512 × 128 Pixeln passt in diesen Rahmen. Bei 512 × 256 Pixeln wird sie schon vor der Ausgabe abgewiesen, auch wenn ihre komprimierte Datei klein ist. WebP, AVIF und SVG werden in dieser Version nicht dekodiert.

Der Decoder schreibt ein RGBA-Raster in einen temporären Puffer mit 256 KiB. Weitere 384 KiB dienen als Arbeitsbereich. Nach erfolgreicher Prüfung skaliert die [Bildanzeige](apps/browser/assets/images.rs) das Ergebnis für den aktuellen Tab und verrechnet transparente Pixel mit dem weißen Seitenhintergrund. Farbprofile werden nicht ausgewertet.

## Komprimierte Daten

PNG-Daten und gzip-Antworten nutzen denselben [DEFLATE-Decoder](apps/browser/image/deflate.rs). Er unterstützt unkomprimierte Blöcke, feste und dynamische Huffman-Codes, begrenzt die Ausgabe vor dem Entpacken und prüft Rückverweise gegen bereits erzeugte Bytes. Ein Strom darf höchstens 1.024 Blöcke enthalten.

- Bei PNG ergeben Bildmaße, Farbtiefe und Zeilenfolge die erwartete Datenmenge. Zunder prüft die CRC-32 jedes Blocks und den Adler-32-Wert der entpackten Daten.
- Bei gzip unterstützt Zunder ein einzelnes, nicht leeres Element mit höchstens 256 KiB Eingabe. Bei Bildern und weiteren Ressourcen beträgt die Obergrenze für die Ausgabe ebenfalls 256 KiB. Für HTML-Dokumente stehen nach dem Entpacken bis zu 1 MiB zur Verfügung. Die angegebene Größe muss zur tatsächlich entpackten Antwort und zum verfügbaren Platz passen. Der Decoder prüft die CRC-32 der Antwort und gegebenenfalls die Prüfsumme des Kopfes. Zusätzliche Daten nach dem letzten Block oder nach dem Element werden abgelehnt.

Die technischen Formate sind in der [PNG-Spezifikation](https://www.w3.org/TR/png-3/), [ITU-T T.81](https://www.w3.org/Graphics/JPEG/itu-t81.pdf), [GIF89a](https://www.w3.org/Graphics/GIF/spec-gif89a.txt), [RFC 1950](https://www.rfc-editor.org/rfc/rfc1950), [RFC 1951](https://www.rfc-editor.org/rfc/rfc1951) und [RFC 1952](https://www.rfc-editor.org/rfc/rfc1952) beschrieben.

## Lokaler Test

Im Verzeichnis `Kernel` führt `python3 -B test_image.py` den [Decodertest](test_image.py) ohne Netzwerkzugriff aus. Er baut denselben Rust-Code mit einem Speicheradapter für den Entwicklungsrechner. Der Hostcompiler ist über `HOST_RUSTC` auswählbar. Python erzeugt die Testdaten mit seiner Standardbibliothek und vergleicht erwartete Ausgabewerte über das Rust-Testprogramm. In den Gast gelangen nur die eigenen Rust-Decoder.
