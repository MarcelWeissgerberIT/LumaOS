# LumaOS 0.9 · Lokale App-Vorschläge

Das Modell ordnet kurze deutsche Eingaben einer von vier Apps zu. Die Wahl bleibt beim Nutzer. Web ist über F9 oder den Auftrag `oeffne Web` erreichbar. Der Klassifikator kann weder Texte erzeugen noch Befehle ausführen. Er ist kein LLM.

| Eingabe | Ergebnis | ID |
| --- | --- | --- |
| Schreib eine Notiz | Notizen | 1 |
| Wie viel Speicher ist frei | System | 2 |
| Was kann ich tun | Hilfe | 3 |
| Zeig mir meine Dateien | Dateien | 4 |
| wie wird das wetter morgen | kein Vorschlag | 0 |

Im Grafikfenster öffnet F5 die Luma-App. F7 zeigt den Vorschlag. Erneutes Drücken von F7 öffnet die vorgeschlagene Anwendung. Enter übergibt den Text dem [Systemagenten](Agent.md), der freie Fragen mit dem [Sprachmodell](llm/README.md) beantwortet. Im seriellen Modus liest die Taste `c` nach `READY` eine Zeile ein, die mit Enter endet. Dort erscheint nur der Vorschlag. In die serielle Konsole eingegebener Text wird dort angezeigt. Der Desktop schreibt seine Anfragetexte und Notizinhalte nicht auf die serielle Schnittstelle.

## Schutzraum

[Die Rust-Schnittstelle](tasks/intent.rs) nimmt auf CPU 0 einen vom Aufrufer gehaltenen Kernelpuffer an. Sie prüft Adressbereich, Länge und Zeichensatz. In den privaten Datenbereich des neuen EL0-Prozesses kopiert sie nur Länge und Text. Zulässig sind 1 bis 64 druckbare ASCII-Zeichen. Für Umlaute eignet sich die Schreibweise `ae`, `oe` und `ue`.

Der Kernel lädt die Gewichte in einen 2-MiB-Block des [Modellpools](model.rs), versiegelt ihn und gibt dem Prozess nur Lesezugriff. Das [AArch64-Programm](intent.inc) berechnet die Klasse mit ganzzahliger Arithmetik. Der Prozess bekommt keinen IPC-Endpunkt. Er hat ein Budget von 32 Scheduler-Aufrufen. Der Kernel akzeptiert das Ergebnis erst nach regulärem Ende und nur im Bereich 0 bis 4. Ungültige Eingaben, fehlende Ressourcen und ausbleibende Ergebnisse führen ebenfalls zu 0.

Je Anfrage werden zusätzlich 17 Seiten zu 4 KiB für Prozess, Scheduler und Tabellen belegt. Nach der Anfrage entfernt der Kernel die Abbildung, invalidiert die TLB-Einträge und löscht die freigegebenen Seiten und den Modellblock. Der ursprüngliche Text bleibt im Puffer der Oberfläche. Der Prototyp lädt das Modell für jede Anfrage neu. Die Luma-App arbeitet in ihrem eigenen EL0-Adressraum. Der Fenstermanager vermittelt den Aufruf in EL1.

## Training und Grenzen

[Das Training](intent_train.py) verwendet 160 eigene Beispielsätze. Je 32 stehen für die vier Apps und für einen Hintergrund aus anderen Themen. Für jedes Wort mit mindestens zwei Buchstaben erzeugt es Dreierfolgen aus den Kleinbuchstaben und je einer Markierung am Wortanfang und -ende. Jede Folge zählt im Training höchstens einmal pro Satz. Folgen aus dem Hintergrund oder mit weniger als zwei Treffern in der stärksten Klasse entfallen.

Für die stärkste Klasse einer Folge gilt das ganzzahlige Gewicht `32 × (höchste − zweithöchste Trefferzahl) / (alle Treffer + 2)`, abgerundet. [Die eingebettete Tabelle](intent_weights.inc) speichert 222 von null verschiedene Einträge in 1.776 Bytes. Bei der Inferenz zählt jedes Vorkommen. Ein Vorschlag erfordert mindestens 32 Punkte und das Doppelte des zweithöchsten Wertes.

Auf 40 getrennten Entwicklungsbeispielen stimmten 38 Vorschläge mit der erwarteten Klasse überein. „ich suche die Dokumentation“ ergab Dateien statt Hilfe. „welche laufwerke sind verbunden“ blieb ohne Vorschlag. Die kleine, selbst erstellte Auswahl liefert keine belastbare Trefferquote für freie Sprache.

## Nachprüfen

Im Verzeichnis `Kernel` mit der [beschriebenen Werkzeugkette](README.md) ausführen.

```sh
python3 -B intent_train.py
sh build.sh
python3 -B verify.py --boot
python3 -B intent_check.py
```

Der erste Aufruf vergleicht die trainierten Gewichte mit der eingecheckten Tabelle. Nur die Option `--write` erzeugt diese neu. Das Betriebssystem selbst benötigt weder Python noch eine externe Modellbibliothek.

Der Starttest und der Monitorbefehl `g` prüfen die fünf Beispiele aus der Tabelle. Ein weiterer EL0-Prozess versucht absichtlich, in den versiegelten Block zu schreiben. Der Test prüft die Fehlerart, die betroffene Adresse und die Zahl der freien Seiten. Bei einem regulären Start ohne Grafik ergibt sich folgende Meldung.

```text
INTENT PASS classes=4 el0=4 unknown=1 readonly=1 restored=0x7dfc
```

[Der erweiterte Vergleich](intent_check.py) erstellt eine temporäre Testkopie und ergänzt dort die Eingaben und Sollwerte der Python-Referenz. In QEMU stimmten auf Cortex-A53 und Cortex-A72 je 214 Ergebnisse überein. Das umfasst 160 Trainingssätze, 40 Entwicklungsbeispiele und 14 Grenzfälle einschließlich ungültiger Eingaben. Dieser Test prüft die Übereinstimmung der Implementierungen. Auch die beiden bekannten Fehleinschätzungen werden reproduziert.
