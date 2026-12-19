# LumaOS 0.5 · Desktop

![Zwei Fenster auf der Arbeitsfläche Studio. Luma erklärt den Kernel und Dateien zeigt einen Ausschnitt aus dem Testlaufwerk.](LumaOS-0.5.png)

Diese Aufnahme stammt aus dem RAM-Framebuffer des laufenden ARM64-Gasts. Der [Higgsfield-Entwurf aus 0.3](LumaOS-Desktop.png) liefert den Landschaftsausschnitt und die Symbole. Der [Renderer](../Kernel/paint.rs) setzt den Hintergrund, die Fenster, die eigene 5×7-Schrift und den Mauszeiger im Gast zusammen. Der Code-Lizenzhinweis im Hauptverzeichnis bezieht sich auf Programmcode. Die ursprüngliche Grafik ist ein gesonderter Higgsfield-Entwurf.

## Erster Start

Im Verzeichnis `Kernel` erst `sh build.sh`, dann `python3 desktop.py` ausführen. QEMU öffnet ein Grafikfenster. Die serielle Ausgabe im Terminal zeigt auch die absichtlich provozierten Schutzfehler der Starttests.

1. **Was ist ein Kernel?** eintippen und Enter drücken. Das [Sprachmodell](../Kernel/llm/README.md) erzeugt die Antwort im Gast. Über **Leeren** eine neue Frage beginnen.
2. **Schreib eine Notiz** eingeben. **F7** oder **App suchen** fragt den [Klassifikator](../Kernel/Intent.md) nach einer passenden App. Noch einmal F7 oder **App starten** öffnet die vorgeschlagene Anwendung.
3. Text eingeben und **Strg+S** oder **Speichern** wählen. Warten, bis **Gespeichert** erscheint. Nach einem Neustart öffnet **F2** die feste Notiz.
4. Über **F4** eigene Ordner und Dateien auf dem [LumaFS-Laufwerk](../Kernel/LumaFS.md) verwalten. Beim ersten Start übernimmt der Starter ein vorhandenes 0.4-Abbild als Kopie. Dateien liegen im Klartext vor.

Der Desktop verwendet die deutsche QWERTZ-Belegung. Umlaute erscheinen als `ae`, `oe` und `ue`, das scharfe S als `ss`. Der Editor verarbeitet ASCII. Eine Textdatei umfasst bis zu 4.096 Bytes einschließlich Zeilenumbrüchen. Pfeiltasten und Mausklick positionieren die Einfügemarke. Luma akzeptiert für Fragen bis zu 128 Zeichen und für App-Vorschläge bis zu 64.

## Fenster

| Aktion | Wirkung |
|---|---|
| Titelleiste ziehen | Fenster bewegen |
| Gepunkteten Griff unten rechts ziehen | Breite und Höhe ändern. Text und Dateiliste passen sich an. |
| `<` und `>` in der Titelleiste | Fenster links oder rechts anordnen |
| `+`, `-` oder F11 | Maximieren oder die vorherige Größe und Position wiederherstellen |
| Klick auf ein Fenster oder Tab | Fokus wechseln und Fenster nach vorn holen |
| `x` oder Esc | Fenster ausblenden. Bei aktivem Dateidialog bricht Esc zuerst den Dialog ab. |
| F1 bis F5 | Hilfe, Notizen, System, Dateien oder Luma öffnen |
| F6 oder Klick auf eine Arbeitsfläche | Zwischen Studio, Code und Modelle wechseln |

Jede App hat ein Fenster. Das Öffnen auf einer anderen Arbeitsfläche holt es dorthin. Fensterpositionen, Stapelreihenfolge und ungespeicherte Eingaben bleiben bis zum Ende der Sitzung im RAM.

## Dateien

| Taste | Aktion |
|---|---|
| Pfeil auf oder ab, Enter | Auswählen und öffnen |
| Rücktaste oder `..` | Zum übergeordneten Ordner wechseln |
| F oder **Suche** | Einen Teil des Namens eingeben und mit Enter suchen. F und Enter wählen den nächsten Treffer im aktuellen Ordner. |
| N oder O | Datei oder Ordner anlegen |
| R | Umbenennen |
| C oder X | Kopieren oder Ausschneiden vormerken |
| V | Ins aktuelle Verzeichnis einfügen. Beim Kopieren den Namen bestätigen oder ändern. |
| Entf | Datei oder leeren Ordner löschen. Enter bestätigt, Esc bricht ab. |

Die Schaltflächen bieten dieselben Aktionen. Ordner werden samt Inhalt kopiert. Ein belegter Name verhindert das Einfügen. Beim Wechsel der Datei schützt der Editor ungespeicherte Änderungen. Die feste Notiz `NOTE.TXT` lässt sich bearbeiten und behält ihren Platz. Bei abgewiesenem Datenträger zeigt der Desktop **Nur im RAM** an.

## Wie die Eingabe zum Bild kommt

- [VirtIO-MMIO](../Kernel/virtio.rs) sucht die Geräte auf dem [virtuellen ARM64-Board](https://www.qemu.org/docs/master/system/arm/virt.html). Der [Eingabetreiber](../Kernel/input.rs) nimmt Tastencodes und Zeigerdaten über getrennte Warteschlangen mit je 64 Puffern entgegen. Die Implementierung folgt den Abschnitten 2.7, 4.2 und 5.8 der [VirtIO-Spezifikation](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html).
- Die Standardkonfiguration verwendet die absolute Mausposition eines virtuellen Tablets. Für relative Bewegungen unterstützt der Treiber auch eine VirtIO-Maus. CPU 0 bearbeitet in einer Runde bis zu 32 Eingaben. Im Leerlauf wartet sie über `WFI` auf den lokalen Timer.
- Der [Fenstermanager](../Kernel/desktop.rs) verarbeitet die Ereignisse. Eine reine Mausbewegung aktualisiert nur den Bereich des Zeigers. Andere Veränderungen werden zunächst in einen zweiten Bildpuffer gezeichnet und danach in den sichtbaren Speicher kopiert.
- Das [Startprogramm](../Kernel/desktop.py) dekodiert auf dem Entwicklungsrechner die PNG-Textur und legt sie bei `0xc4000000` ab. Der [Treiber](../Kernel/display.rs) konfiguriert über [fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html) das Bild mit 1.360 × 768 Pixeln bei `0xc6000000`. Der Zeichenpuffer liegt bei `0xc6800000`, der Hintergrund bei `0xc7000000`. Diese Adressen sind für EL0 gesperrt.

Die fünf [Desktop-Apps](../Kernel/apps/main.rs) verarbeiten Eingaben und entwerfen ihren Fensterinhalt in eigenen EL0-Adressräumen. Der [Fenstermanager](../Kernel/desktop/service.rs) in EL1 prüft die Zeichenbefehle und die angeforderten Aktionen. Die [grafische HTML-Demo](../Agentenkonsole.html) ist ein separates Hostexperiment.

## Automatischer Test

`python3 -B desktop.py --check` startet drei QEMU-Prozesse ohne sichtbares Fenster. Der [Prüfstand](../Kernel/guest.py) sendet über QMP Eingaben an virtuelle Geräte und vergleicht Bildausschnitte. Er prüft Textgenerierung, App-Auswahl, Fenstergrößen, Arbeitsflächen, Dateioperationen, das Wiederöffnen gespeicherter Texte nach einem Neustart und das Verhalten bei einem beschädigten Abbild. Alle Testdaten liegen in einem temporären Verzeichnis.
