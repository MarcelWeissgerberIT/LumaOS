# Speicher und Threading in LumaOS

## Stand in Version 0.8

Im [ARM64-Kernel](Kernel/README.md) teilen sich vier virtuelle CPUs die Arbeit. Jede führt einen eigenen Scheduler mit lokaler Warteschlange und Timer aus. Der Mehrkerntest startet vier Prozesse mit je vier Threads pro CPU. Der [Prüflauf](Kernel/Pruefprotokoll.txt) erfasst die CPU-Kennungen und die Timer-Interrupts pro Kern. Die Lastverteilung ist vorgegeben. Automatisches Verschieben von Aufgaben zwischen Kernen ist ein Entwicklungsziel.

Der Kernel trennt die Prozessspeicher über die MMU. Er verwaltet 4-KiB-Seiten und prüft beim Freigeben den Besitzer. Die Tests erschöpfen den Seitenvorrat vorübergehend und kontrollieren anschließend die Freigabe und Bereinigung. Der Modellspeicher nutzt einen getrennten Pool von 4 GiB für 2-MiB-Blöcke. Der [Speichertest](LLM-Sandbox.md) reserviert 8 GiB virtuell und belegt davon höchstens 6 MiB mit synthetischen Gewichten.

Der [Decoder](Kernel/llm/README.md) nutzt für eine einzelne GGUF-Anfrage vier Threads in einem gemeinsamen Modellprozess. Auf getrennten Stacks berechnen sie unterschiedliche Zeilen derselben Matrix. CPU 0 prüft nach jeder Rückkehr die Ergebnisse und gibt die gemeinsamen Seiten erst frei, wenn alle Threads angehalten sind.

Die folgenden Abschnitte beschreiben den Zielzustand für alle unterstützten Geräte.

## Ein gemeinsames Budget für Speicher und Rechenzeit

Der Kernel führt für jede Anwendung ein Ressourcenbudget. Es umfasst CPU-Zeit, gleichzeitig aktive Threads, privaten Speicher und ausstehende Geräteaufträge. Er rechnet auch delegierte Arbeit und Kindprozesse auf das Budget des Auftraggebers an. Zusätzliche Threads oder Hilfsprozesse erhöhen das Budget der Anwendung damit nicht.

Beim Start ermittelt der Kernel verfügbare Kerne, gemeinsam genutzte Caches, Seitengrößen, Speicherbereiche und isolierbare Geräte. Fehlen Angaben zur Topologie, beginnt er mit einer einfachen fairen Verteilung. Die konkrete Zahl aktiver Threads hängt von der Aufgabe und der gemessenen Last ab.

## Speicherverwaltung

- **Kurze Wege.** Kleine Zuteilungen bedient der Kernel aus begrenzten lokalen Vorräten pro Kern. Er füllt sie gebündelt auf und gibt Überschüsse bei Speicherdruck zurück. Auf Systemen mit mehreren Speicherbereichen bevorzugt er Speicher nahe den ausführenden Kernen.
- **Kopien gezielt sparen.** Große, unveränderliche Daten dürfen autorisierte Prozesse schreibgeschützt gemeinsam einblenden. Der Kernel schließt schreibbare Parallelzugriffe aus und zählt die physische Belegung einmal. Veränderliche Daten bleiben privat. Für große Puffer kann ein Prozess das alleinige Eigentum übertragen, sobald alle bisherigen Zugriffe beendet sind.
- **Speicherdruck beherrschen.** Eine Reserve bleibt für Kernel, Eingabe und Abbruch verfügbar. Zuerst werden ungenutzte, rekonstruierbare Daten freigegeben. Danach verzögert der Kernel neue Hintergrundarbeit oder verweigert Zuteilungen oberhalb des Budgets. Vertrauliche Sitzungsdaten dürfen nicht ungeschützt auf Datenträger gelangen.
- **Sicher wiederverwenden.** Vor einem Wechsel des Schutzraums beendet der Kernel ausstehende Zugriffe, entfernt alte CPU- und Gerätezuordnungen und bereinigt private Seiten. Ist die Geräteisolation ungeklärt, bleibt der direkte Zugriff gesperrt.

## Threading unter wechselnder Last

Die Anwendung zerlegt parallele Arbeit in kleine Aufgaben. Ihre Laufzeit verteilt sie auf eine begrenzte Zahl wiederverwendbarer Threads. Der Kernel kann jeden Thread unterbrechen. Er bevorzugt kurze interaktive Arbeit innerhalb ihres Budgets und sichert Hintergrundaufgaben regelmäßig Rechenzeit zu.

Freie Threads übernehmen zunächst Aufgaben aus derselben Cache-Gruppe innerhalb ihres Schutzraums. Bei längeren Wartezeiten dürfen sie Arbeit aus anderen Gruppen desselben Schutzraums übernehmen. Wartende Threads schlafen. Wenn mehrere speicherintensive Aufgaben gleichzeitig laufen, berücksichtigt der Scheduler ihre gemeinsame Last.

**Vorschlag für die Kalibrierung.** Die Laufzeit wählt je Gerät und Arbeitslast die kleinste Threadzahl, die mindestens 95 % des besten gemessenen Mediandurchsatzes erreicht und die vorgegebenen Antwortzeiten einhält. Ändern sich Last, Temperatur oder Energieprofil, prüft sie benachbarte Einstellungen über mehrere Messfenster. Sie wechselt erst bei stabiler Verbesserung. Verfehlt das System das Latenzziel, reduziert der Scheduler zunächst konkurrierende Hintergrundarbeit. Die 95 % sind ein zu prüfender Startwert.

## Beispiel einer lokalen KI-Sitzung

Jeder Agent, jede Modellinstanz pro Sitzung und jedes Werkzeug erhält einen eigenen **Schutzraum** mit eigenem Adressraum und ausdrücklich vergebenen Rechten. Eine Datei lesen zu dürfen, verleiht weder Schreib- noch Netzwerkrechte. Ein Vermittlungsdienst prüft jeden Auftrag gegen die ursprüngliche Freigabe. Die [LLM-Sandbox](LLM-Sandbox.md) und die [Agentenkonsole](Schutzraeume-und-Agentenkonsole.md) beschreiben die Schnittstellen und Negativtests.

Zwei Sitzungen können dieselben freigegebenen Modellgewichte schreibgeschützt verwenden. Eingaben, Gesprächsverlauf und Zwischenspeicher für die Textgenerierung bleiben getrennt. Der Scheduler kalibriert die Verarbeitung langer Eingaben und die schrittweise Textausgabe getrennt. Während der Nutzer tippt, darf eine laufende Modellberechnung weniger Threads belegen.

## Was der erste Test am Mac zeigt

In der [separaten Messreihe auf dem Entwicklungsrechner](Labor/Messung/README.md) unter macOS 27.2 im Akkubetrieb berechnete ein CPU-Test Matrix-Vektor-Produkte mit 1 bis 18 Threads. Pro Kombination gab es 27 Messungen. Der [M5 Max](https://www.apple.com/de/macbook-pro/proled-xdr-display/specs/) dieses Geräts hat sechs Super- und zwölf Performance-Kerne sowie 128 GiB gemeinsamen Speicher. Die von Apple genannten 614 GB/s sind ein Spitzenwert für den Chip. Der Test misst die Zeit für die gesamte Berechnung einschließlich Aufwecken und Synchronisation.

| Dynamische Verteilung | Erste Reihe mit 64 Zeilen pro Block | Dieselbe Threadzahl in der zweiten Reihe mit 16 Zeilen pro Block | Neue Wahl nach der 95-%-Regel |
|---|---:|---:|---:|
| 8 MiB Matrix | 4 Threads | 100,00 % des dortigen Bestwerts | 3 Threads |
| 512 MiB Matrix | 13 Threads | 92,38 % des dortigen Bestwerts | 9 Threads |

Bei 512 MiB verfehlte die übernommene Einstellung das Ziel. Auch der statische Vergleich schwankte zwischen den Reihen, obwohl dort die Blockgröße keine Rolle spielt. Die Ursache bleibt offen. Das spricht dafür, die Wahl im Betrieb zu überprüfen. Ein Geschwindigkeitsvorteil gegenüber macOS ist damit nicht belegt.

## Abnahme auf jedem unterstützten Gerät

| Prüfung | Kriterium |
|---|---|
| Interaktive Last | Unter paralleler Rechen- und Speicherlast die Zeit von der Eingabe bis zur sichtbaren Reaktion oder Antwort des Dienstes messen. Mindestens 99 % der Zeiten müssen das vorab festgelegte Ziel der Anwendung einhalten. |
| Durchsatz und Dauerlast | Mit gleichen Daten und korrekten Ergebnissen die adaptive Verteilung gegen feste Threadzahlen testen. In unabhängigen Läufen prüfen, ob sie den 95-%-Zielwert unter Einhaltung des Latenzziels erreicht. Energieverbrauch und Temperatur mitprotokollieren, soweit messbar. |
| Faire Zuteilung | Ein Prozess startet viele Threads und fordert Speicher über seinem Limit an. Sein Gesamtbudget bleibt begrenzt, eine zweite Anwendung macht weiter Fortschritt und der Benutzer kann die erste beenden. |
| Isolation und Abbruch | Fremde Adressräume und entzogene Rechte bleiben gesperrt. Wiedervergebene Seiten enthalten keine alten Nutzdaten. Dieselben Tests gelten für Geräte mit direktem Speicherzugriff. |
| Portierbarkeit | Auf jedem unterstützten Gerät mit geringer und hoher Speicherauslastung prüfen. Zusätzlich mit einem Kern, ohne Topologieinformationen und ohne Beschleuniger testen. Fehlende Funktionen dürfen die Schutzgrenzen nicht lockern. |

Virtuelle Maschinen eignen sich für Funktionsprüfungen. Für einen Geschwindigkeitsvergleich mit dem bisherigen Betriebssystem müssen beide Systeme nativ auf demselben Gerät bei vergleichbarer Energieversorgung, Temperatur und Last laufen. Als Referenz dienen die optimierten Verfahren der jeweiligen Plattform, auf dem Mac etwa [Apples Priorisierung und dynamische Arbeitsverteilung](https://developer.apple.com/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon/). Die [M5-Unterstützung bei Asahi Linux](https://asahilinux.org/docs/platform/feature-support/m5/) zeigt, dass für den M5 Max unter anderem die freien Treiber für GPU, Geräteisolation (DART) und Neural Engine noch ausstehen.
