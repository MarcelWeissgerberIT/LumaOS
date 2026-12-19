# Der erste LumaOS-Desktop

![LumaOS mit Arbeitsflächenumschalter, App-Leiste und Agentenkonsole](LumaOS-Desktop.png)

Die Bedienung gruppiert sich an drei Stellen. Oben wechselt man zwischen Studio, Code und Modelle. Links sind die häufig genutzten Apps erreichbar. Unten öffnet sich die Agentenkonsole mit dem lokalen Betriebszustand und einem Wechsel ins Terminal. Die Bildmitte bleibt für die Arbeit frei.

Dieser Entwurf entstand als eine zusammenhängende Grafik mit Higgsfield, einschließlich Hintergrund, Symbolen und UI. Die PNG-Datei misst 2.720 × 1.530 Pixel. Sie illustriert das geplante Erscheinungsbild. Die einzelnen Steuerelemente sind in diesem Bild noch nicht bedienbar. Der Code-Lizenzhinweis im Hauptverzeichnis bezieht sich auf Programmcode. Die Grafik wird gesondert als Entwurf ausgewiesen.

## Bild in der VM anzeigen

Im Ordner `Kernel` zeigt `python3 desktop.py` den Entwurf direkt im Grafikfenster von QEMU an. Das [Hostwerkzeug](../Kernel/pixels.py) wandelt die PNG-Pixel verlustfrei in XRGB8888 um. Der QEMU-Lader legt diese Pixeldaten bei `0xc4000000` ab. Der eigene [ARM64-Treiber](../Kernel/display.rs) ermittelt den Eintrag `etc/ramfb` über [fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html) und richtet den Framebuffer per DMA ein.

`python3 desktop.py --check` startet diesen Pfad ohne sichtbares Fenster, liest das tatsächliche Bildschirmbild über QMP und vergleicht jeden der 4.161.600 Pixel mit dem PNG. Die serielle Oberfläche bleibt separat bedienbar. Es gibt bisher keinen Fenstermanager und keine Maussteuerung.
