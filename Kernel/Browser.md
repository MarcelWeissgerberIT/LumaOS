# Web · Der Textbrowser in LumaOS 0.7

**F9** oder **Web** im Dock öffnet die Startseite. Im Luma-Fenster funktioniert auch `oeffne Web`. Die Adresszeile ist direkt bereit für Texteingaben. Ein Klick in die Zeile verwirft die laufende Eingabe oder die Linkvorschau und zeigt wieder die geladene Adresse. Das nächste Zeichen ersetzt die bisherige Adresse.

| Funktion | Bedienung |
|---|---|
| Interne Seiten | `luma://start`, `luma://agent`, `luma://modelle` und `luma://hilfe` sind offline verfügbar. |
| Lokale Datei öffnen | F4 drücken und eine Datei mit der Endung `.html` oder `.htm` öffnen. Der Dateidienst übergibt den Inhalt an Web. Die Anzeige `luma://dokument` ist kein Dateipfad. |
| Link auswählen | Auf den unterstrichenen Text klicken. Interne Anleitungen öffnen sofort. Ein externes Ziel erscheint zuerst zur Prüfung. |
| Adresse abrufen | Enter oder **Los** löst genau einen HTTP-Abruf aus. Lange Linkziele können das Vergrößern des Fensters erfordern. |
| Verlauf | Die linke Pfeiltaste oder **<** wählt die vorige Adresse. HTTP erfordert erneut eine Bestätigung. Maximal fünf Adressen bleiben im Arbeitsspeicher. Lokale Dateien erneut über F4 öffnen. |
| Lesen | Mit den Pfeiltasten nach oben und unten scrollen. Die Breite des Fensters bestimmt den Textumbruch. |
| Terminal | Im Agenten `ende` eingeben, im Kernelmonitor `f` drücken und eine Adresse mit Enter bestätigen. Die Konsole zeigt den Status und den ersten Bildschirmausschnitt als Text. |

## Anschluss und Grenzen

Ohne Startoption ist das Netzwerk aus. Für ein Testnetz kann man [VirtIO-Ethernet](Netzwerk.md) oder das [serielle WLAN-Modul](wifi/README.md) auswählen. Nur unverschlüsseltes `http://` wird unterstützt. Der Browser weist `https://` ab, ohne auf HTTP zu wechseln. Die Adresse einschließlich Suchparametern kann persönliche Informationen enthalten. Keine vertraulichen URLs oder Zugangsdaten eingeben. Im Terminal bleiben eingegebene Adressen und die angezeigte Antwort im Verlauf des Host-Terminals sichtbar.

Der [eigene Parser](apps/browser.rs) unterstützt Überschriften, Absätze, einfache Listen, Zeilenumbrüche, ausgewählte HTML-Zeichenreferenzen und Links. Er erkennt absolute Ziele sowie einfache relative Pfade ab dem aktuellen Verzeichnis oder dem Serverstamm. Die Zeichenausgabe ist auf druckbares ASCII ausgelegt. Eine Adresse ist auf 512 Bytes begrenzt, der Dokumentinhalt auf 8.192 Bytes. Stylesheets, JavaScript, Bilder, eingebettete Medien, Formulare, Cookies und automatische Weiterleitungen werden nicht ausgeführt oder geladen. Der Parser bildet nur einen kleinen Teil der [HTML-Spezifikation](https://html.spec.whatwg.org/multipage/) ab. Fehlerhaftes HTML kann unvollständig oder als Text erscheinen.

## Ausführung

Web ist eine eigene EL0-Instanz mit ASID 137. Das Fenster hat die logische ID 6 und der Programmaufruf die ID 10. Das vermeidet einen Konflikt mit dem Sprachmodell. Die erste Seite enthält die Ereignisse. Seite 1 enthält Layoutzustand und Linkpositionen, Seite 2 die Adresse und den kurzen Verlauf. Die Seiten 3 und 4 bilden das Dokument im virtuellen Speicher des Browsers. Die letzten drei Seiten enthalten höchstens 96 Zeichenaufträge.

Der [Fensterdienst](desktop/service.rs) prüft den Absender und das Eingabeereignis. Der [Browserdienst](browser.rs) prüft die Adressgrenzen und kopiert das Dokument seitenweise. Nur die Dateien-App kann ein lokales Dokument zum Lesen auswählen. Die Seiteninhalte werden im Browserprozess ausgewertet und können keine Agentenbefehle starten. Alle Seiten derselben Browsersitzung teilen sich eine Browserinstanz. Eine eigene Isolation je Website und eine unabhängige Sicherheitsprüfung stehen aus. Während eines Abrufs wartet die Oberfläche auf die Antwort oder das Zeitlimit.

Der [Integrationstest](test_browser.py) vergleicht den angezeigten Text, prüft die Grenze zwischen den Dokumentseiten und verarbeitet einen abgebrochenen Tag. Im Desktop prüft er über Tastatur, Maus und Bildschirmausschnitte den Verlauf, relative Links, das Verwerfen einer Vorschau und den Abruf erst nach Bestätigung. Anschließend öffnet er eine lokale HTML-Datei und prüft, dass die Agentenwache ohne weitere HTTP-Anfrage im Hintergrund arbeitet. Die einzige HTTP-Gegenstelle ist ein temporärer Server auf dem lokalen Rechner.
