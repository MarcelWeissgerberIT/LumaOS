# LumaOS 0.6 · Lokale Sprachmodelle in EL0

Ohne Modellpfad startet LumaOS mit einem kleinen deutschen Modell. Eine einzelne lokale **GGUF-v3-Datei** kann es beim Start ersetzen. Der [Rust-Decoder](main.rs) erkennt beide Formate. Er läuft für jede Anfrage in einem eigenen EL0-Adressraum. Die Ausgabe ist Text und hat keine Befehlsrechte. Die Beispiele unten verwenden das Verzeichnis `Kernel` und die [Werkzeugkette des Kernels](../README.md).

## Externes Modell starten

```sh
sh build.sh
python3 -B launch.py --monitor --model tinyllama.Q4_0.gguf --tokens 2
```

Den Dateinamen durch den lokalen Pfad ersetzen. Im Monitor **e** drücken, `The capital of France is` eingeben und Enter drücken. Beim getesteten TinyLlama entstand die Fortsetzung `Paris.`. Das Beispiel nutzt rohe Textfortsetzung. Der Decoder wertet keine Chat-Vorlagen aus. Jeder Aufruf beginnt ohne Verlauf. Ein Modellwechsel erfordert einen neuen Start. Die externen Beispieldateien sind im Repository nicht enthalten.

[Der Starter](../boot.py) prüft den Dateikopf und öffnet die Datei schreibgeschützt. VirtIO-Block überträgt volle Sektoren in den Gast. Bis zu 511 Restbytes übernimmt der QEMU-Lader. Der [Prozessdienst](../program.rs) stellt die Gewichte nur lesbar und ohne Ausführungsrecht bereit. Die Quelldatei sollte während des Starts unverändert bleiben.

## Unterstützter GGUF-Ausschnitt

- [Formatleser](gguf/format.rs) für [GGUF v3 in Little Endian](https://github.com/ggml-org/ggml/blob/master/docs/gguf.md). Metadaten, Dimensionen, Tensorbereiche und überlappende Gewichte werden vor der Berechnung geprüft. Der Starter akzeptiert eine einzelne reguläre Datei von 512 Bytes bis 8 GiB. Ein gültiger Dateikopf allein garantiert keine kompatible Architektur.
- [Rechenweg](gguf/layers.rs) für dichte [Llama-Decoder](https://github.com/ggml-org/llama.cpp/blob/master/src/models/llama.cpp) mit gewichteter RMS-Normalisierung, klassischem RoPE, kausaler Attention, optional geteilten Key- und Value-Köpfen (GQA) und SwiGLU. Fehlt die separate Ausgabeprojektion, dienen die Tokenvektoren auch als Ausgabegewichte. Unterstützt sind F32, F16, Q4_0, Q8_0, Q4_K, Q5_K und Q6_K. Normalisierungsvektoren benötigen F32 oder F16. Die [Quantisierungsblöcke](https://github.com/ggml-org/llama.cpp/blob/master/ggml/src/ggml-common.h) werden beim Lesen verrechnet. Die Matrixprodukte quantisierter Gewichte nutzen ARM NEON. Eine zweite, vollständig entpackte Modellkopie entfällt.
- [Tokenisierung](gguf/tokens.rs) für `tokenizer.ggml.model = llama` mit [SentencePiece-Wortgrenzen](https://github.com/ggml-org/llama.cpp/blob/master/src/llama-vocab.cpp), Scores und Byte-Fallback. Bei einer eingebetteten Merge-Liste zählen deren Ränge. Der Decoder wählt jeweils das Token mit dem höchsten Ausgabewert. Andere Tokenizer, geteilte Modelldateien, Expertenmodelle, Zusatz-Biases und spezielle RoPE-Skalierung werden nicht unterstützt. Der Zusatz `.gguf` oder die Angabe `Q4` allein genügt daher nicht.
- 1 bis 128 druckbare ASCII-Zeichen als Eingabe, maximal 256 druckbare ASCII-Zeichen als Ausgabe. Die Ausgabe ersetzt Zeilenumbrüche durch Leerzeichen und nicht darstellbare Zeichen durch `?`. Ein Limit von 1 bis 64 neuen Tokens ist wählbar, voreingestellt sind 8. Das Ende kann mitten im Wort liegen.
- Bis zu 128 Schichten, 131.072 Vokabulareinträge und 192 Kontextpositionen einschließlich Eingabe. Die vom Modell vorgegebene Kontextlänge und der freie Arbeitsbereich können die Grenze weiter senken. Pro Anfrage stehen 48 MiB für die Tabellen, Zwischenergebnisse und den KV-Cache zur Verfügung. Der Cache benötigt pro Position `8 × Schichten × KV-Köpfe × Kopfbreite` Bytes. Das Zeitlimit im Gast beträgt 600 Sekunden für ein externes Modell. Große Modelle können unter QEMU bereits für wenige Tokens lange benötigen.

## GGUF prüfen

[Der Testgenerator](gguf_fixture.py) erstellt reproduzierbare synthetische Gewichte für zwei Schichten mit acht Query-Köpfen, zwei KV-Köpfen und allen sieben unterstützten Datentypen. Die Farbwörter dienen dem Vergleich mit einer separaten Python-Rechnung. Der Generator legt nur neue Dateien an.

```sh
sh build.sh
python3 -B llm/gguf_check.py --fixture build/test.gguf
python3 -B test_gguf.py build/test.gguf Hi --tokens 2 --expect 'gelb gelb'
python3 -B llm/gguf_check.py --fixture build/test-4g.gguf --offset4g
python3 -B test_gguf.py build/test-4g.gguf Hi --tokens 2 --expect 'gelb gelb'
```

Beide Gasttests lieferten `gelb gelb` und nach der Freigabe wieder 32.252 freie Kernel-Seiten. Die erste Datei umfasst 988.704 Bytes. Die zweite verschiebt dieselben Tensoren um 4 GiB. Ihre logische Größe beträgt 4.295.956.000 Bytes. Damit sind die 64-Bit-Offsets bis in den Gast geprüft. Das ist ein Test der Adressierung. Die Lücke enthält keine zusätzlichen Parameter. Auf Dateisystemen mit Unterstützung für Sparse-Dateien beansprucht die Lücke kaum Plattenplatz, im Gast muss der große Bereich dennoch in den RAM passen.

[Der optionale Hosttest](gguf_check.py) läuft auf ARM64 direkt im Testprozess. Er prüfte vier Fortsetzungen gegen die Python-Referenz und wies 14 ungültige Dateien, einen zu kleinen Arbeitsbereich und ein Steuerzeichen ab. Der direkte Hosttest umgeht die Gastisolation. Die zweite Zeile verwendet die selbst erstellte Testdatei.

```sh
python3 -B llm/gguf_check.py
python3 -B llm/gguf_check.py build/test.gguf Hi --tokens 8
```

Auch [Stories15M](https://huggingface.co/ggml-org/tiny-llamas/blob/main/stories15M-q8_0.gguf) und zwei [TinyLlama-Quantisierungen](https://huggingface.co/TheBloke/TinyLlama-1.1B-Chat-v1.0-GGUF/tree/main) liefen im ARM64-Gast. Die folgenden Befehle dokumentieren die getesteten Fortsetzungen. Die Beispiele belegen die jeweiligen Ausführungspfade. Sie erlauben keine allgemeine Bewertung der Sprachqualität.

```sh
python3 -B test_gguf.py stories15M-q8_0.gguf 'Once upon a time' --tokens 8 --expect ', there was a little girl named L'
python3 -B test_gguf.py tinyllama.Q4_0.gguf 'The capital of France is' --tokens 2 --expect 'Paris.'
python3 -B test_gguf.py tinyllama.Q4_K_M.gguf 'The capital of France is' --tokens 2 --expect 'Paris.'
```

| Lokale Testdatei | Bytes | Verwendete Tensorformate |
| --- | ---: | --- |
| stories15M-q8_0.gguf | 26.671.328 | Q8_0 und F32 |
| tinyllama.Q4_0.gguf | 637.699.456 | Q4_0, Q6_K und F32 |
| tinyllama.Q4_K_M.gguf | 668.788.096 | Q4_K, Q6_K und F32 |

## Eingebautes Modell LUMALM01

In der seriellen Konsole öffnet **e** die Texteingabe. Eine Frage eingeben und mit Enter abschließen. Jede Anfrage beginnt ohne Gesprächsverlauf. Der [separate App-Klassifikator](../Intent.md) bleibt über **c** erreichbar.

| Eingabe | Generierte Ausgabe |
| --- | --- |
| Was ist ein Kernel? | Der Kernel verwaltet Speicher, Prozesse und Geraete. |
| Erklaere mir den Kernel bitte kurz. | Der Kernel verwaltet Speicher und Prozesse. |
| Wie funktioniert eine Sandbox? | Eine Sandbox begrenzt die Rechte eines Programms. |
| Wozu dient F6 auf dem Desktop? | Mit F6 wechselst du die Arbeitsflaeche. |

Das Modell kennt wenige Themen zu Betriebssystemen und zum Desktop. Es kann Wörter falsch kombinieren und eine Frage missverstehen. Mit **65.760 Parametern** ist es eine kleine Transformer-Demo. Es liest keinen aktuellen Systemzustand aus und führt keine Befehle aus.

### Vom Prompt zum nächsten Token

[Der Rust-Decoder](main.rs) läuft als eigenes, freistehendes ARM64-Programm in EL0. Er zerlegt die Eingabe in Folgen aus ASCII-Buchstaben und Ziffern, wandelt sie in Kleinbuchstaben um und überspringt unbekannte Wörter. Anschließend setzt er ein Startzeichen für die Antwort.

1. Das Modell addiert die gelernten Vektoren für Wort und Position.
2. Pro Schicht berechnet es Query, Key und Value. Ein Attention-Kopf gewichtet nur aktuelle und vorherige Positionen. Bereits berechnete Keys und Values liegen im privaten Speicher des Prozesses.
3. Auf die Attention-Projektion folgen ein Restpfad mit RMS-Normalisierung, ein zweischichtiges Netz mit ReLU und ein zweiter normalisierter Restpfad.
4. Eine gelernte Matrix liefert für jedes Token einen Wert. Der Decoder wählt den größten Wert und verwendet das erzeugte Token als nächste Eingabe. Das Endzeichen beendet die Antwort.

Der [Kernel](../language.rs) kopiert bis zu 128 druckbare ASCII-Zeichen in einen [neuen Schutzraum](../program.rs). Die Modellseiten sind schreibgeschützt und nicht ausführbar. Der Decoder nutzt FP32, benötigt keine Laufzeitbibliothek und ruft keinen externen Dienst auf. Bei einer gültigen Antwort liefert er bis zu 256 druckbare ASCII-Zeichen. Er bricht nach höchstens 64 Vorhersagen oder am Kontextende ab. Ohne reguläres Endzeichen, bei ungültigem Modellaufbau oder ohne bekanntes Eingabewort meldet er Länge null. Der Kernel entfernt nach dem Aufruf den Adressraum.

### Training

[Der eigene Korpus](corpus.txt) enthält 577 unterschiedliche Fragen und Formulierungen zu 52 kurzen Antworttexten. Jede Zeile beginnt mit einem Zieltext. Danach folgen die zugehörigen Eingaben, getrennt durch `|`. Der [C11-Trainer](train.c) lernt aus den richtigen vorherigen Tokens und minimiert die Kreuzentropie für jedes Antworttoken einschließlich des Endzeichens. Er verwendet Adam mit Gruppen von höchstens acht Beispielen, einen festen Startwert und 40 Epochen. Die mittlere Verlustfunktion pro Zieltoken fiel im Prüflauf von 2,835533 auf 0,000818.

Der normale Build bettet nur das [Vokabular und die Gewichte](model.bin) sowie den kompilierten Decoder ein. Korpus, Trainer und Prüfprogramme laufen ausschließlich auf dem Entwicklungsrechner. Im Verzeichnis `Kernel` lässt sich mit einer separaten Ausgabedatei nachtrainieren.

```sh
mkdir -p build
clang -std=c11 -O3 -ffp-contract=off llm/train.c -lm -o build/train
build/train llm/corpus.txt build/model.bin
cmp build/model.bin llm/model.bin
```

Der Trainer benötigt einen Little-Endian-Rechner mit IEEE-754-Float32 und der C-Standardbibliothek. Die geprüfte Werkzeugkette auf ARM64 reproduzierte alle 278.112 Bytes. Andere mathematische Standardbibliotheken können bei Gleitkommarechnungen abweichen.

### Format und Ressourcen für LUMALM01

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

Die fünf Argumente von `generate` sind Modelladresse, exakte Dateigröße, Adresse der Datenseite, Adresse des Arbeitsspeichers und dessen Kapazität in Bytes. Die Datenseite enthält bei Offset 0 die Länge als u64, bei 8 den Prompt und bei 136 die Ausgabe. Für GGUF enthält Offset 392 zusätzlich das Tokenlimit als u64. Die drei Bereiche müssen getrennt und auf acht Bytes ausgerichtet sein.

Der Decoder braucht `4 × (4D + H + C + 2LCD)` Bytes für Zwischenergebnisse und den KV-Cache. Beim eingebetteten Modell sind das 19.776 Bytes. Für das eingebettete Format begrenzt der Gast die Gewichte auf 512 MiB und den Arbeitsbereich auf 64 MiB. Zusätzlich gelten die verfügbare Seitenzahl und die Laufzeitgrenze. Größere kompatible Modelle müssen beim Build eingebettet werden. Für externe GGUF-Dateien gelten die oben aufgeführten Grenzen.

### Prüfungen des eingebauten Modells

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
