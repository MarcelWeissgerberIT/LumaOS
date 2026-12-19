# LumaOS 0.4 · Desktop

![Luma schlägt das Systemfenster vor, daneben die gespeicherte Notiz](LumaOS-0.4.png)

Diese Aufnahme stammt aus dem RAM-Framebuffer des laufenden ARM64-Gasts. Der [Higgsfield-Entwurf aus 0.3](LumaOS-Desktop.png) liefert den Landschaftsausschnitt und die Symbole. Der [Renderer](../Kernel/paint.rs) setzt den Hintergrund, die Fenster, die eigene 5×7-Schrift und den Mauszeiger im Gast zusammen. Der Code-Lizenzhinweis im Hauptverzeichnis bezieht sich auf Programmcode. Die ursprüngliche Grafik ist ein gesonderter Higgsfield-Entwurf.

## Erster Start

Im Verzeichnis `Kernel` erst `sh build.sh`, dann `python3 desktop.py` ausführen. QEMU öffnet ein Grafikfenster. Die serielle Ausgabe im Terminal zeigt auch die absichtlich provozierten Schutzfehler der Starttests.

1. Im Grafikfenster „Schreib eine Notiz“ eingeben und Enter drücken. [Das lokale Modell](../Kernel/Intent.md) schlägt **Notizen** vor.
2. Erneut Enter drücken oder **App starten** anklicken. Ein zweites Fenster öffnet sich.
3. Text eingeben und **Strg+S** oder **Speichern** wählen. Warten, bis **Gespeichert** erscheint.
4. QEMU beenden. Im selben Verzeichnis wieder `python3 desktop.py` starten. **F2** öffnet die gespeicherte Notiz.

Der Desktop verwendet die deutsche QWERTZ-Belegung. Umlaute erscheinen als `ae`, `oe` und `ue`, das scharfe S als `ss`. Der Editor verarbeitet ASCII. Eine Notiz umfasst bis zu 4.096 Bytes einschließlich Zeilenumbrüchen. Die Pfeiltasten bewegen die Einfügemarke. Ein Klick in den Text positioniert sie direkt. Die Eingabe bei Luma ist auf 64 Zeichen begrenzt.

## Bedienung

| Aktion | Wirkung |
|---|---|
| Titelleiste ziehen | Fenster bewegen |
| `<` und `>` in der Titelleiste | Fenster links oder rechts anordnen |
| Klick auf ein Fenster oder Tab | Fokus wechseln und Fenster nach vorn holen |
| `x` oder Esc | Fenster ausblenden. Der Text bleibt bis zum Ende der Sitzung im RAM. |
| F1 bis F5 | Hilfe, Notizen, System, Dateien oder Luma öffnen |
| F6 oder Klick auf eine Arbeitsfläche | Zwischen Studio, Code und Modelle wechseln |
| Enter in Dateien | `NOTE.TXT` im Notizfenster öffnen |
| Strg+S in Notizen | Daten auf dem [LumaFS-Laufwerk](../Kernel/LumaFS.md) sichern |

Jedes der fünf Fenster existiert einmal und hat eine feste Größe. Das Öffnen auf einer anderen Arbeitsfläche holt es dorthin. Pro Sitzung bleiben Fensterpositionen, Stapelreihenfolge und Eingaben im RAM. Nur die ausdrücklich gespeicherte Notiz bleibt nach dem Beenden erhalten. Die Dateiansicht liest die Größen der Dateien aus dem exFAT-Verzeichnis. Sie kann nur die Notiz bearbeiten. Auf einem abgelehnten Datenträger zeigt der Desktop **Nur im RAM** an.

## Wie die Eingabe zum Bild kommt

- [VirtIO-MMIO](../Kernel/virtio.rs) sucht die Geräte auf dem [virtuellen ARM64-Board](https://www.qemu.org/docs/master/system/arm/virt.html). Der [Eingabetreiber](../Kernel/input.rs) nimmt Tastencodes und Zeigerdaten über getrennte Warteschlangen mit je 64 Puffern entgegen. Die Implementierung folgt den Abschnitten 2.7, 4.2 und 5.8 der [VirtIO-Spezifikation](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html).
- Die Standardkonfiguration verwendet die absolute Mausposition eines virtuellen Tablets. Für relative Bewegungen unterstützt der Treiber auch eine VirtIO-Maus. CPU 0 bearbeitet in einer Runde bis zu 32 Eingaben. Im Leerlauf wartet sie über `WFI` auf den lokalen Timer.
- Der [Fenstermanager](../Kernel/desktop.rs) verarbeitet die Ereignisse. Eine reine Mausbewegung aktualisiert nur den Bereich des Zeigers. Andere Veränderungen werden zunächst in einen zweiten Bildpuffer gezeichnet und danach in den sichtbaren Speicher kopiert.
- Das [Startprogramm](../Kernel/desktop.py) dekodiert auf dem Entwicklungsrechner die PNG-Textur und legt sie bei `0xc4000000` ab. Der [Treiber](../Kernel/display.rs) konfiguriert über [fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html) das Bild mit 1.360 × 768 Pixeln bei `0xc6000000`. Der Zeichenpuffer liegt bei `0xc6800000`, der Hintergrund bei `0xc7000000`. Diese Adressen sind für EL0 gesperrt.

Der Fenstermanager und seine eingebauten Ansichten laufen in EL1. Die Klassifikation findet in einem eigenen EL0-Prozess statt. Auf dem Desktop stehen keine extern ladbaren Apps zur Verfügung. Die [grafische HTML-Demo](../Agentenkonsole.html) ist ein separates Hostexperiment.

## Automatischer Test

`python3 desktop.py --check` startet drei QEMU-Prozesse ohne sichtbares Fenster. Der [Prüfstand](../Kernel/guest.py) sendet über QMP Eingaben an die virtuellen Geräte und vergleicht Bildausschnitte. Er prüft unter anderem die App-Auswahl, Fensterposition, Arbeitsflächen, Text nach einem Neustart und das Verhalten bei einem beschädigten Abbild. Alle Testdaten liegen in einem temporären Verzeichnis. Das persönliche Desktop-Abbild bleibt unberührt.
