# LumaOS 0.5 · Ein kleines deutsches Sprachmodell

In der seriellen Konsole öffnet **e** die Texteingabe. Eine Frage eingeben und mit Enter abschließen. Jede Anfrage beginnt ohne Gesprächsverlauf. Der [separate App-Klassifikator](../Intent.md) bleibt über **c** erreichbar.

| Eingabe | Generierte Ausgabe |
| --- | --- |
| Was ist ein Kernel? | Der Kernel verwaltet Speicher, Prozesse und Geraete. |
| Erklaere mir den Kernel bitte kurz. | Der Kernel verwaltet Speicher und Prozesse. |
| Wie funktioniert eine Sandbox? | Eine Sandbox begrenzt die Rechte eines Programms. |
| Wozu dient F6 auf dem Desktop? | Mit F6 wechselst du die Arbeitsflaeche. |

Das Modell kennt wenige Themen zu Betriebssystemen und zum Desktop. Es kann Wörter falsch kombinieren und eine Frage missverstehen. Mit **65.760 Parametern** ist es eine kleine Transformer-Demo. Es liest keinen aktuellen Systemzustand aus und führt keine Befehle aus.

## Vom Prompt zum nächsten Token

[Der Rust-Decoder](main.rs) läuft als eigenes, freistehendes ARM64-Programm in EL0. Er zerlegt die Eingabe in Folgen aus ASCII-Buchstaben und Ziffern, wandelt sie in Kleinbuchstaben um und überspringt unbekannte Wörter. Anschließend setzt er ein Startzeichen für die Antwort.

1. Das Modell addiert die gelernten Vektoren für Wort und Position.
2. Pro Schicht berechnet es Query, Key und Value. Ein Attention-Kopf gewichtet nur aktuelle und vorherige Positionen. Bereits berechnete Keys und Values liegen im privaten Speicher des Prozesses.
3. Auf die Attention-Projektion folgen ein Restpfad mit RMS-Normalisierung, ein zweischichtiges Netz mit ReLU und ein zweiter normalisierter Restpfad.
4. Eine gelernte Matrix liefert für jedes Token einen Wert. Der Decoder wählt den größten Wert und verwendet das erzeugte Token als nächste Eingabe. Das Endzeichen beendet die Antwort.

Der [Kernel](../language.rs) kopiert bis zu 128 druckbare ASCII-Zeichen in einen [neuen Schutzraum](../program.rs). Die Modellseiten sind schreibgeschützt und nicht ausführbar. Der Decoder nutzt FP32, benötigt keine Laufzeitbibliothek und ruft keinen externen Dienst auf. Bei einer gültigen Antwort liefert er bis zu 256 druckbare ASCII-Zeichen. Er bricht nach höchstens 64 Vorhersagen oder am Kontextende ab. Ohne reguläres Endzeichen, bei ungültigem Modellaufbau oder ohne bekanntes Eingabewort meldet er Länge null. Der Kernel entfernt nach dem Aufruf den Adressraum.

## Training

[Der eigene Korpus](corpus.txt) enthält 577 unterschiedliche Fragen und Formulierungen zu 52 kurzen Antworttexten. Jede Zeile beginnt mit einem Zieltext. Danach folgen die zugehörigen Eingaben, getrennt durch `|`. Der [C11-Trainer](train.c) lernt aus den richtigen vorherigen Tokens und minimiert die Kreuzentropie für jedes Antworttoken einschließlich des Endzeichens. Er verwendet Adam mit Gruppen von höchstens acht Beispielen, einen festen Startwert und 40 Epochen. Die mittlere Verlustfunktion pro Zieltoken fiel im Prüflauf von 2,835533 auf 0,000818.

Der normale Build bettet nur das [Vokabular und die Gewichte](model.bin) sowie den kompilierten Decoder ein. Korpus, Trainer und Prüfprogramme laufen ausschließlich auf dem Entwicklungsrechner. Im Verzeichnis `Kernel` lässt sich mit einer separaten Ausgabedatei nachtrainieren.

```sh
mkdir -p build
clang -std=c11 -O3 -ffp-contract=off llm/train.c -lm -o build/train
build/train llm/corpus.txt build/model.bin
cmp build/model.bin llm/model.bin
```

Der Trainer benötigt einen Little-Endian-Rechner mit IEEE-754-Float32 und der C-Standardbibliothek. Die geprüfte Werkzeugkette auf ARM64 reproduzierte alle 278.112 Bytes. Andere mathematische Standardbibliotheken können bei Gleitkommarechnungen abweichen.

## Format und Ressourcen

Die ersten 64 Bytes tragen die Kennung `LUMALM01` und sieben vorzeichenlose 64-Bit-Werte in Little Endian. Danach folgen die Token in jeweils 32 nullaufgefüllten Bytes. IDs 0, 1 und 2 stehen für unbekannt, Antwortbeginn und Ende. Alle Matrizen sind zeilenweise als FP32 abgelegt.

| Feld | Beispiel | Grenze des Decoders |
| --- | ---: | ---: |
| Vokabular V | 469 | 131.072 |
| Vektorbreite D | 48 | 4.096 |
| Innere Breite H | 96 | 16.384 |
| Schichten L | 1 | 64 |
| Kontext C einschließlich Prompt und Antwort | 48 | 8.192 |
| Tokenfeld in Bytes | 32 | fest 32 |
| Reserviert | 0 | fest 0 |

Die Matrizen folgen in dieser Reihenfolge aufeinander. Zuerst kommen Tokenvektoren `V×D` und Positionsvektoren `C×D`. Je Schicht folgen vier Projektionen `D×D` für Query, Key, Value und Attention-Ausgabe sowie `H×D` und `D×H` für das zweite Netz. Den Abschluss bildet die Ausgabeprojektion `V×D`.

Die fünf Argumente von `generate` sind Modelladresse, exakte Dateigröße, Adresse der Datenseite, Adresse des Arbeitsspeichers und dessen Kapazität in Bytes. Die Datenseite enthält bei Offset 0 die Länge als u64, bei 8 den Prompt und bei 136 die Ausgabe. Die drei Bereiche müssen getrennt und auf acht Bytes ausgerichtet sein.

Der Decoder braucht `4 × (4D + H + C + 2LCD)` Bytes für Zwischenergebnisse und den KV-Cache. Beim eingebetteten Modell sind das 19.776 Bytes. Der Gast begrenzt Gewichte auf 512 MiB und den Arbeitsbereich auf 64 MiB. Zusätzlich gelten die verfügbare Seitenzahl und die Laufzeitgrenze. Größere kompatible Modelle müssen beim Build eingebettet werden. Andere Modellformate und ein Laden zur Laufzeit sind noch nicht implementiert.

## Reproduzierbare Prüfungen

Im Verzeichnis `Kernel` mit der [Werkzeugkette des Kernels](../README.md) ausführen. Der erste Aufruf kompiliert den Decoder zusätzlich für einen ARM64-Entwicklungsrechner. Die Gasttests verwenden QEMU.

```sh
python3 -B llm/check.py
sh build.sh
python3 -B verify.py --boot
python3 -B llm/check.py --guest
python3 -B llm/check.py --shape-guest
```

[Das Prüfprogramm](check.py) lieferte folgende Ergebnisse.

- Auf dem ARM64-Host stimmte die Trainingsdatei bytegenau überein. Fehlerhafte Dateigrößen, ein ungültiger Header, ungültige Zeichen und ein um ein Byte zu kleiner Arbeitsbereich wurden abgewiesen. Markierungen hinter den Puffern blieben intakt. Bei genullter Ausgabeprojektion erzeugte der Decoder keine Antwort.
- Im Gast liefen auf Cortex-A53 und Cortex-A72 jeweils 609 Anfragen nacheinander. Nach jeder Anfrage meldete die Konsole wieder 32.252 freie Seiten. Alle 577 Trainingseingaben ergaben den Zieltext.
- Bei 32 weiteren Formulierungen prüfte der Test nach der Tokenisierung, dass keine im Training vorkam. Alle 32 Ausgaben stimmten auf beiden CPU-Modellen und dem Host mit einer separaten Python-Rechnung ohne KV-Cache und mit doppelter Genauigkeit überein. **30 von 32** trafen den vorgesehenen Zieltext. Das ist eine kleine Entwicklungsstichprobe.
- Auf „Was macht der Kernel mit dem Speicher?“ antwortete das Modell mit einer Erklärung des Arbeitsspeichers. Bei „Wie finde ich den freien RAM?“ entstand der fehlerhafte Satz „Mit Der Arbeitsspeicher haelt Daten laufender Programme bereit.“
- Der letzte Aufruf ergänzt in einer temporären Kopie 26 Schichten mit Nullmatrizen. Die resultierenden 27 Schichten belegen als Datei 2.195.040 Bytes und benötigen 499.008 Bytes Arbeitsbereich. Beide Gasttypen bestanden damit fünf Generierungen und drei Ablehnungen. Dieser Test prüft die Adressierung über die 2-MiB-Grenze und die variablen Dimensionen. Er erlaubt keine Aussage zur Qualität eines größer trainierten Modells.
