# Lokale App-Werkstatt

„Bau mir einen Zähler für bestandene Tests. Ich möchte ihn per Mausklick oder im Terminal erhöhen und morgen beim letzten Stand weitermachen.“

Aus diesem Auftrag soll ein lokales Modell eine eigenständig startbare App erstellen. Nach der Installation funktioniert der Zähler auch bei beendetem Modell und ohne Netzwerk. Die folgenden Schritte beschreiben das Entwicklungsziel.

In 0.9.1 gibt es bereits einen separaten Weg für selbst kompilierte [ARM64-Konsolenprogramme](Kernel/linux/README.md). Der lokale Agent erstellt und installiert solche Binärdateien nicht automatisch.

## Vom Auftrag zur App

1. **Entwurf.** Das Modell erzeugt lesbaren, deklarativen Quelltext und ein Manifest. Der Quelltext beschreibt Daten, Ansichten und erlaubte Zustandsänderungen. Im Manifest stehen Name, Version, benötigte Laufzeitversion, Speicherbedarf und angeforderte Rechte.
2. **Prüfung.** Ein eigener Prüfdienst vergleicht Quelltext und Manifest. Er verwirft unbekannte Operationen, versteckte Pakete, ausführbare Anhänge und Verweise auf nachzuladenden Code. Der Kernel setzt die tatsächlich gewährten Grenzen durch. Ein Eintrag im Manifest gewährt der App keine Rechte.
3. **Isolierte Tests.** In einem neuen Schutzraum prüft das System die App mit Testdaten. Es misst den Speicherverbrauch und begrenzt Rechenzeit und Speicher. Unabhängige Systemtests bleiben verpflichtend, auch wenn das Modell eigene Tests liefert.
4. **Vorschau.** Grafik und Terminal verwenden dieselbe Logik und denselben Testzustand. Die Werkstatt zeigt Quelltext, angeforderte Rechte und gemessenen Bedarf an. Beim Beenden verwirft sie die Testdaten.
5. **Installation.** Auf Nutzerauftrag registriert das System genau die geprüfte Fassung mit eigener App-Kennung, privatem Speicher, Eintrag im Desktop und Terminalbefehl. Jede spätere Änderung durchläuft die Prüfung erneut.

## Eigene Laufzeit und klare Grenzen

Der von Grund auf entwickelte Rust-Kernel und die eigene App-Laufzeit sollen ohne externe Bibliotheken und ohne Dienste eines anderen Betriebssystems auskommen. Die Laufzeit wertet die App-Beschreibung im Benutzermodus aus. Modellinhalte dürfen weder Kernelcode noch Treiber oder privilegierte Erweiterungen laden. Modellinstanz, Agent, Werkzeuge und App erhalten [getrennte Schutzräume](Schutzraeume-und-Agentenkonsole.md).

Für den Zähler genügt ein privater Zahlenwert. Der Befehl `tests add` und die Schaltfläche „Bestanden“ sollen denselben Wert jeweils um eins erhöhen. Bei einem Zahlenüberlauf bleibt der letzte gültige Stand erhalten. Der Zähler benötigt keinen Zugriff auf Projektdateien, Netzwerk oder andere Apps.

**Updates.** Die Werkstatt zeigt Änderungen an Quelltext, Datenformat und Rechten. Neue Rechte benötigen eine passende Nutzerregel. Eine neue Version erprobt die Datenübernahme an einer privaten Kopie. Erst bei Erfolg wechselt das System Version und Daten gemeinsam. Bei einem Fehler bleiben die bisherige App und ihr Datenstand erhalten.

## Heute ausprobierbar

Die [Agentenkonsole](Agentenkonsole.html) für LumaOS simuliert den Ablauf auf dem Entwicklungsrechner mit einer festen Zählervorlage. Nur der Name ist frei wählbar. Die Befehle funktionieren im Reiter „Terminal“ und in der [selbst gebauten Terminalfassung](Labor/Konsole/README.md).

```text
app new Tests
app preview
app add
app install
app open
app add
app close
app open
app status
```

In der Vorschau steigt der Stand auf 1. Die simulierte Installation beginnt bei 0. Nach dem nächsten Erhöhen und Wiederöffnen steht er auf 1. Mit `app remove` verschwindet die App. Beim Ende der Sitzung gehen alle Daten verloren. Die Demo verwendet keine KI und installiert keine echte App im Betriebssystem.
