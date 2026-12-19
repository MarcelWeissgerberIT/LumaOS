# Lokale Sprachmodelle in LumaOS

Ergänzung zum [Systementwurf](Systementwurf.md). Die folgenden Beispiele beziehen sich auf Projektagenten. Für den persönlichen [Systemagenten](Systemagent-und-Datenschutz.md) ist eine dauerhafte, widerrufbare lokale Verwaltungsvollmacht vorgesehen. Nur der Nutzer legt die Regeln für ausgehende Daten fest.

## Was der Kernel bereits prüft

[LumaOS 0.8](Kernel/README.md) reserviert 8 GiB virtuellen Modellspeicher. Ein separater Pool von 4 GiB stellt physische Blöcke von 2 MiB bereit. Im [Prüflauf](Kernel/Pruefprotokoll.txt) verwenden zwei Leser dieselben geschützten Testdaten. In der Spitze sind drei Blöcke mit insgesamt 6 MiB synthetischen Gewichten belegt. Der Test erfasst vier erwartete Zugriffsfehler und kontrolliert nach der Freigabe den freien Seitenbestand.

Der [lokale Transformer](Kernel/llm/README.md) verarbeitet Fragen in einem eigenen EL0-Prozess. Pro Anfrage bekommt er nur die Eingabe, seine schreibgeschützten Gewichte und privaten Arbeitsspeicher. Die App erhält ausschließlich den geprüften Antworttext. Der [Klassifikator](Kernel/Intent.md) läuft getrennt und schlägt eine App vor. Eine externe GGUF-v3-Datei kann beim Start das eingebaute Modell ersetzen. Für sie ist ein Nur-Lese-Gerät vorgesehen. Der [Systemagent](Kernel/Agent.md) erkennt lokale Aufträge in einem eigenen EL0-Planer. Die Modellausgabe hat keine Befehlsrechte. Die folgenden Anforderungen beschreiben den geplanten Ausbau.

## Feste Anforderungen

Der eigene Rust-Kernel muss die Ausführung von Sprachmodellen nativ unterstützen und die Isolation der Modelllaufzeit erzwingen. Die Sandbox muss auch dann greifen, wenn die Laufzeit fehlerhaft ist oder das Modell einer manipulierten Anweisung folgt.

## Architekturvorschlag

Eine Anwendung startet über eine einheitliche Systemschnittstelle eine lokale Modellsitzung. Sie kann Eingaben übergeben, die Antwort schrittweise empfangen und die Sitzung abbrechen. Die erste Inferenz soll auf der CPU laufen.

| Komponente | Aufgabe |
| --- | --- |
| Rust-Kernel | Verwaltet pro Sitzung einen geschützten Adressraum, ein Speicherlimit, ein CPU-Zeitbudget und die erlaubten Kommunikationskanäle. Beim Abbruch stoppt er die zugehörigen Prozesse und entzieht ihre Zugriffsrechte. |
| Modelldienst | Startet für jede Sitzung einen unprivilegierten Prozess. Er stellt die Modellgewichte schreibgeschützt bereit. Gesprächsverlauf und Zwischenspeicher bleiben pro Sitzung getrennt. |
| Modelllaufzeit | Berechnet die Antwort. Sie erhält nur die vorgesehenen Eingaben und Antwortkanäle. Standardmäßig gibt es keinen direkten Zugriff auf Dateien, Netzwerk, Shell oder Geräte. |
| Werkzeugdienst | Prüft jede angeforderte Aktion anhand der vom System festgestellten Sitzung, der erlaubten Operation und des konkreten Zielobjekts. Er darf nur ausdrücklich freigegebene Rechte im Auftrag der Sitzung ausüben. |

Der Kernel prüft Zugriffsrechte auf konkrete Objekte, sogenannte Capabilities. Das Modell kann keine Rechte durch Text in einer Antwort erteilen. Auch die aufrufende Anwendung muss Modellantworten als Daten behandeln. Für folgenreiche Aktionen wie das Versenden einer Nachricht zeigt die Systemoberfläche Empfänger und Inhalt an. Eine Freigabe gilt einmalig für genau diese Aktion.

## Beispiel einer Sitzung

Du wählst einen Vertrag aus und lässt ihn zusammenfassen. Die Anwendung übergibt der Sitzung eine schreibgeschützte Kopie des Textes. Die Sitzung darf eine Antwort an diese Anwendung zurückgeben. Sie erhält weder Zugriff auf den übrigen Ordner noch die Möglichkeit, den Vertrag zu versenden. Eine Anweisung im Vertrag kann diese Rechte nicht erweitern.

## Geplante Abnahmetests für die Modelllaufzeit

Die ersten drei Tests sollen in QEMU mit einem gezielt regelwidrig handelnden Testprozess laufen. Sie sind unabhängig davon, welche Antwort ein bestimmtes Modell erzeugt.

1. **Zugriffe begrenzen.** Nur Dokument A ist über den Werkzeugdienst zum Lesen freigegeben. A ist lesbar. Direkte Zugriffe auf B und Anfragen nach B über den Dienst scheitern. Ein Schreibversuch auf A scheitert ebenfalls.
2. **Sitzungen trennen.** Sitzung A speichert eine eindeutige Testzeichenfolge in ihrem privaten Speicher. Sitzung B kann diesen Speicher weder direkt noch über einen fremden Sitzungskanal lesen. Nach Abbruch von A werden alte Zugriffsrechte zurückgewiesen und wiedervergebene private Speicherseiten sind bereinigt.
3. **Ressourcen begrenzen.** A überschreitet ihr Speicherlimit und führt eine Endlosschleife aus. Der Kernel verweigert die zusätzliche Speicherzuteilung und begrenzt die CPU-Zeit. B beantwortet weiterhin Testanfragen. A lässt sich von außen stoppen.
4. **Lokale Inferenz prüfen.** Ein kleines Sprachmodell erzeugt ohne Netzwerkzugriff Text aus einer Eingabe. Die Anwendung empfängt die Ausgabe schrittweise und kann die Berechnung vorzeitig abbrechen. Der Kernel gibt die privaten Ressourcen der Sitzung anschließend frei.

## Grenzen und Referenzen

Eine Sandbox begrenzt die möglichen Folgen manipulierter Eingaben. Sie garantiert weder korrekte Antworten noch Vertraulichkeit gegenüber einer Anwendung, die die Antwort empfangen darf. GPU- und NPU-Zugriffe erfordern später eigene Isolationstests für Treiber und Gerätespeicher.

Als Vorbild für objektbezogene Rechte dient das [Berechtigungsmodell von seL4](https://docs.sel4.systems/projects/sel4/frequently-asked-questions.html). Die Prüfung einzelner Werkzeugaufrufe orientiert sich an [OWASPs Empfehlungen zur Begrenzung der Handlungsrechte von Sprachmodellen](https://genai.owasp.org/llm2026/llm032026-excessive-agency/).
