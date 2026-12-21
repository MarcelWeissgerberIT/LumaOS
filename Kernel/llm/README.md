# LumaOS · Local language models in EL0

**English is the default.** The German interface uses the German model. The other five interface languages share the English model for free-form generation. Try `What is a kernel?` in the Luma console. Type `lang de` and ask `Was ist ein Kernel?`. Use `lang en` to switch back. Each request gets a fresh process with read-only access to the selected weights. A queued draft or goal keeps the language used when you submitted it. Loading a local GGUF file overrides both built-in models until the guest restarts.

| Built-in model | Training set | Parameters | Vocabulary | File size |
| --- | --- | ---: | ---: | ---: |
| [English](model-en.bin) | [526 prompts, 48 answers](corpus-en.txt) | 54,240 | 349 | 228,192 bytes |
| [German](model.bin) | [577 prompts, 52 answers](corpus.txt) | 65,760 | 469 | 278,112 bytes |

Both models are small demonstrations for short questions about the OS and desktop. They take up to 128 printable ASCII characters. They may produce incorrect answers and cannot execute commands. For project commands and language switching, see [the agent integration test](../test_agent_languages.py).

To reproduce the weights and compare the Rust decoder with a separate Python implementation, run `python3 -B llm/check.py` from `Kernel` on an ARM64 development host. After `sh build.sh`, `python3 -B llm/check.py --guest --cores 4` checks both languages on the two emulated CPU types. Use `--cores 1` for single-threaded inference.

## Local planner for LumaScript

The [LumaScript planner](script-model.bin) reads short English and German descriptions. It uses the same [autoregressive Rust decoder](main.rs) as the built-in chat models. This small, specialized transformer has 66,432 parameters, a 476-token vocabulary and a context of 48 tokens. Its outputs are sequences of one to three words.

| Generated sequence | Intended meaning |
|---|---|
| `app int add` | Track progress toward a goal |
| `app int sub` | Count down from a starting value |
| `app text set` | Switch between states |
| `window list` | Propose an editable list |
| `window form` | Propose a form |
| `window field` | Propose a text field |
| `window counter` | Propose an additional counter |
| `automation remind` | Propose a reminder |
| `automation review` | Propose a project report |
| `automation handoff` | Propose a project handoff |
| `skip` | Unsupported request |

The model predicts the kind of program. [LumaFLY](../LumaScript.md#english) handles the concrete values, script generation and preview. The planner uses no file contents or chat history. Unknown words and standalone numbers drop out during tokenization. A name that is also a known word can affect the prediction. Always review the generated source and confirm any schedule yourself.

The [synthetic corpus](script-corpus.json) contains three separate sets. For each training group, take one phrase from every array and join them in order. This gives 1,543 training examples. The [training script](script_check.py) omits numeric literals and the example project name before passing each pair to the existing [C trainer](train.c). We used 119 development descriptions and seven examples from the guest tests to refine the corpus and select the training order. All 119 development descriptions produced the intended plan. The checks reject token sequences repeated across sets.

On **96 held-out descriptions**, the model produced **76 exact plans**. It matched 25 of the 32 new window requests and 51 of the original 64 descriptions. The previous model matched 53 of those 64. Two counter requests now produced `window counter` instead of `app int add`. The model correctly skipped 11 of 16 unsupported requests. These results measure the embedded planner on short synthetic inputs, before validation or any optional GGUF processing. They do not measure end-to-end app correctness.

Run these checks from `Kernel`. The first uses only Python. The second requires an ARM64 development host and the project toolchain. It retrains the weights, verifies the 281,024 bytes and replays all training pairs through Rust. It also compares Rust and Python on both evaluation sets.

```sh
python3 -B llm/script_check.py --reference-only
python3 -B llm/script_check.py
```

**Deutsch** · Das [lokale Modell für LumaScript](../LumaScript.md#deutsch) erzeugt aus einer kurzen deutschen oder englischen Beschreibung einen Plan mit bis zu drei Wörtern. Es kann unter anderem Listen, Formulare, Textfelder und zusätzliche Zähler vorschlagen. In einem separaten Test mit 96 Beispielen traf es 76 Zuordnungen, darunter 25 der 32 neuen Fensteranfragen. Bei den bisherigen 64 Beispielen erreichte es 51 Treffer. Das Vorgängermodell erzielte 53 Treffer. Prüfe deshalb den Quelltext und bei Automatisierungen auch die Aktion, das Ziel und die Uhrzeit in der Vorschau.

### Optional GGUF planner

Use `fly script gguf NAME DESCRIPTION` to select the GGUF file loaded at boot for one request. The studio and `fly script make` always use the local LumaScript model. A generated document never depends on a particular set of weights.

In this mode the [Rust GGUF decoder](gguf/layers.rs) scores seven one-token continuations of a short prompt in the same model process. The choices are `Track`, `Down`, `Switch`, `Alert`, `Report`, `Share` and `Other`. All seven space-prefixed SentencePiece tokens must exist. The process returns only a plan ID. Missing tokens, an invalid result or a tie cannot generate a file. The same [script builder](../agent/script_design.rs) and [approval checks](../agent/fly_script.rs) apply to both planning modes.

This is an experimental, synchronous command. Results depend on the exact model and request. During development TinyLlama selected the expected action on six of eight English prompts with the current suffix. It chose a reminder for a countdown and a counter for a handoff. This was a small development comparison used for prompt selection. The [guest test](../test_script_ai.py) checks two working cases, a water tracker and a break reminder, then reopens both in a guest without the GGUF file. Use your own local copy of TinyLlama-1.1B-Chat-v1.0 Q4_0.

```sh
python3 -B test_script_ai.py --model tinyllama-1.1b-chat-v1.0.Q4_0.gguf
```

## Local relevance model for LumaFLY

[LumaFLY](../LumaFLY.md#english) uses a separate [58,272-parameter transformer](fly-model.bin) with 391 vocabulary entries. It runs in its own EL0 process even when a GGUF model handles chat. The decoder predicts one of eight labels from a sentence. The four fact labels are `editor`, `language`, `drink` and `start`. The three routine labels are `daily`, `weekday` and `backup`. The remaining label is `skip`. A label alone cannot authorize a write.

The [training set](fly-corpus.txt) contains 917 synthetic sentences. The [training and evaluation script](fly_check.py) splits inputs into the same ASCII words and numbers as the Rust decoder. It leaves four example values out of the vocabulary so the model learns to handle unfamiliar names. Run these commands from `Kernel`.

| Command | Purpose |
| --- | --- |
| `python3 -B llm/fly_check.py` | On ARM64, reproduce the weights, replay training inputs with the Rust decoder and compare held-out results with an independent Python implementation. |
| `python3 -B llm/fly_check.py --reference-only` | Evaluate the shipped weights with Python on any host. |
| `python3 -B llm/fly_check.py --train-to build/new-fly.bin` | Train a separate copy with [train.c](train.c). Use an existing directory and a new filename. |

On the tested ARM64 host, retraining reproduced all 245,664 bytes. The Rust decoder matched all 917 training labels and agreed with the Python reference on all 40 unseen token sequences. Of those 40, **38 matched the expected label**, including all 12 examples intended to be ignored. The two errors were an editor preference classified as `skip` and a work start time classified as `daily`. These results cover a small synthetic set. The model can misread ordinary language.

### Optional local GGUF review

With a GGUF loaded, LumaFLY requests a second opinion by default. The fixed [question](../locales/wire.json) follows a short candidate in an independent model process. At the final prompt position the decoder [scores two continuations](gguf/layers.rs), the SentencePiece tokens for a space followed by `Yes` or `No`. A positive vote requires a logit difference greater than 0.25 in favor of `Yes`. An unavailable token, missing result, timeout or negative vote prevents the automatic change. This comparison is a heuristic. Some models favor one of the two answers across very different inputs. The same [input checks](../agent/fly_learn.rs) apply with or without a second opinion.

The desktop waits while inference runs. One ARM64 QEMU run took about 53 seconds to evaluate `My favorite editor is Helix` with TinyLlama Q4_0. Use `fly learn local` for the embedded transformer alone, keeping GGUF for chat. Restore second opinions with `fly learn gguf`. Each choice persists on the encrypted volume.

The [guest test](../test_fly_learning.py) accepts a local model for an optional integration check. These commands illustrate the specific files tested. The GGUF files are separate from the distribution. Other models may vote differently.

```sh
python3 -B test_fly_learning.py
python3 -B test_fly_learning.py --model tinyllama.Q4_0.gguf --expect accept
python3 -B test_fly_learning.py --model stories15M-q8_0.gguf --expect reject
```

## Lokale Sprachmodelle

Ohne Modellpfad verwendet LumaOS für `de` das deutsche Modell und für `en`, `zh`, `fr`, `it` und `fi` das englische. In der Luma-Konsole schalten `lang de` und `lang en` die Sprache um. Bereits eingereichte Entwürfe und Ziele behalten ihre Sprache. Eine einzelne lokale **GGUF-v3-Datei** kann es beim Start ersetzen. Der [Rust-Decoder](main.rs) erkennt beide Formate. Er läuft für jede Anfrage in einem eigenen EL0-Adressraum. Die Ausgabe ist Text und hat keine Befehlsrechte. Die Beispiele unten verwenden das Verzeichnis `Kernel` und die [Werkzeugkette des Kernels](../README.md).

Für [LumaFLY](../LumaFLY.md#deutsch) läuft ein eigener kleiner Transformer mit 58.272 Parametern in EL0. Er ordnet einen Satz einer von acht Kategorien zu. Die [917 Trainingsbeispiele](fly-corpus.txt) sind erfunden. Der Test `python3 -B llm/fly_check.py` reproduzierte die Gewichte auf ARM64 bytegenau. Bei 40 unbekannten Wortfolgen traf das Modell 38 erwartete Zuordnungen. Es übersah eine Editorpräferenz und deutete einen Arbeitsbeginn als tägliche Routine. Die zwölf Negativbeispiele erkannte es alle. Die Prüfung deckt nur eine kleine Auswahl an Sätzen ab.

## Externes Modell starten

```sh
sh build.sh
python3 -B launch.py --monitor --model tinyllama.Q4_0.gguf --tokens 2
```

Den Dateinamen durch den lokalen Pfad ersetzen. Im Monitor **e** drücken, `The capital of France is` eingeben und Enter drücken. Beim getesteten TinyLlama entstand die Fortsetzung `Paris.`. Das Beispiel nutzt rohe Textfortsetzung. Der Decoder wertet keine Chat-Vorlagen aus. Jeder Aufruf beginnt ohne Verlauf. Der Wechsel zu einer anderen GGUF-Datei erfordert einen neuen Start. Die externen Beispieldateien sind im Repository nicht enthalten.

[Der Starter](../boot.py) prüft den Dateikopf und öffnet die Datei schreibgeschützt. VirtIO-Block überträgt volle Sektoren in den Gast. Bis zu 511 Restbytes übernimmt der QEMU-Lader. Der [Prozessdienst](../program.rs) stellt die Gewichte nur lesbar und ohne Ausführungsrecht bereit. Die Quelldatei sollte während des Starts unverändert bleiben.

## Eine Anfrage auf vier virtuellen CPUs

Der Starter verwendet für GGUF vier Threads und für das kleine eingebaute Modell einen Thread. Mit `--cores 1` oder `--cores 4` lässt sich die Wahl für beide Formate ändern. Das virtuelle Board hat in beiden Fällen vier CPUs. Im Monitor zeigt **n** nach einer Generierung die Zahl der Threads, die Matrixzeilen je CPU und die Laufzeit in Timer-Takten. Die Zeit in Millisekunden ist `1000 × ticks / hz`.

- Der [Kernel](../program.rs) startet für eine Anfrage einen EL0-Prozess. Seine Threads teilen die Gewichte, die privaten Zwischenergebnisse und den KV-Cache. Jeder hat einen eigenen 64-KiB-Stack mit unzugeordneter Schutzseite, einen Registerkontext und einen eigenen Timer. Drei zusätzliche Stacks kosten zusammen 192 KiB.
- [CPU 0](parallel.rs) liest das Modell, bereitet Vektoren vor und verteilt zusammenhängende Zeilenbereiche. Sie rechnet selbst ein Viertel mit. Matrizen mit weniger als 8.192 Elementen bleiben auf CPU 0. Die Ausgabeprojektion wird schon ab vier Zeilen verteilt. Die Rechenreihenfolge innerhalb einer Zeile bleibt gleich. Bei gleichen Ausgabewerten gewinnt die niedrigste Token-ID.
- Die Threads veröffentlichen Arbeit und Ergebnisse mit ARM-Release-/Acquire-Operationen im eigenen Adressraum. Die [SMP-Steuerung](../smp.rs) in EL1 prüft die CPU-IDs und wartet auf die Rückkehr aller Threads, bevor sie den Adressraum freigibt. Die gemeinsame Frist beträgt acht Sekunden für das eingebettete Modell und 600 Sekunden für GGUF. Bei einem Threadfehler wird die Anfrage verworfen.
- Der Aufruf ist synchron. Während der Berechnung können die zusätzlichen Threads aktiv auf die nächste Matrix warten. Das beansprucht CPU-Zeit auch während der seriellen Teile. Es gibt keine automatische Lastregelung. Mehrere Modellanfragen laufen nacheinander.

Beim Start vergleicht der [Selbsttest](../language.rs) die Antworten des eingebauten Modells mit einem und vier Threads bytegenau. Er prüft die identische Gesamtzahl berechneter Matrixzeilen, Beiträge aller vier CPUs, die frühe Rückkehr bei leerer Tokenfolge und die freigegebenen Seiten. Die Zeile `LM SMP PASS` enthält die Messwerte dieser Einzelanfrage. Die Zeilenzähler dienen der Diagnose und verleihen keine Rechte.

### Reproduzierbarer Zeitvergleich

```sh
sh build.sh
python3 -B llm/bench.py --language en --pairs 2 --runs 5
python3 -B llm/bench.py --language de --pairs 2 --runs 5
python3 -B llm/bench.py stories15M-q8_0.gguf --prompt 'Once upon a time' --tokens 8 --pairs 2 --runs 3
python3 -B llm/bench.py tinyllama.Q4_0.gguf --prompt 'The capital of France is' --tokens 2 --expect 'Paris.' --pairs 1 --runs 1 --warmup 0
python3 -B llm/fault_check.py
```

[Der Vergleich](bench.py) prüft bei jedem Durchlauf den Antworttext, die Zeilenverteilung und den freien Seitenbestand. Die Zeitmessung um `Program::run` umfasst die Übergabe an die Threads, das Lesen der Modellstruktur, Tokenisierung, Promptverarbeitung, Generierung und Zusammenführung. Boot, Einlesen der Datei vom Laufwerk, Aufbau und Abbau des Adressraums sowie serielle Übertragung liegen außerhalb dieser Messung. `uart_ms` erfasst zusätzlich den gesamten Dialog vom Senden der Frage bis zur Seitenabfrage auf dem Host.

Im [Prüflauf für 0.9](../Pruefprotokoll.txt) erzeugte Stories15M Q8_0 auf dem emulierten Cortex-A72 mit einem und vier Threads dieselben acht Ausgabetokens. Der Median der jeweils sechs Decoderläufe lag bei 831,686 ms mit einem und 236,241 ms mit vier Threads. Das Verhältnis von 3,52 gilt nur für diesen Modelllauf in QEMU. Es erlaubt keinen Vergleich der Leistung mit macOS oder nativer Hardware.

Im [Prüflauf für 0.8](https://github.com/MarcelWeissgerberIT/LumaOS/blob/57585790363a391bca08062aa0fad01a463b1af8/Kernel/Pruefprotokoll.txt) brauchte Stories15M Q8_0 für acht Ausgabetokens im Median 735,672 ms mit einem und 196,240 ms mit vier Threads. Beide Modi lieferten bei jeweils sechs Messungen denselben Text. Das Verhältnis von 3,75 gilt für den emulierten Cortex-A72 auf dem Testrechner.

Im Entwicklungsstand 0.7 mit QEMU 11.2.0, `virt`, Cortex-A72 und vier virtuellen CPUs unter `tcg,thread=multi` ergaben sich folgende Mediane. Die zwei ersten Versuchsreihen verwenden vier VM-Starts in der Reihenfolge 1, 4, 4, 1 mit jeweils einem ungewerteten Aufwärmlauf.

| Eingabe und Modell | Messungen je Modus | 1 Thread | 4 Threads | Verhältnis 1 zu 4 | Zeilen pro CPU im Viererbetrieb |
| --- | ---: | ---: | ---: | ---: | --- |
| `Was ist ein Kernel?` · LUMALM01 | 10 | 2,365 ms | 1,819 ms | 1,30 | 4.914 / 1.170 / 1.170 / 1.180 |
| `Once upon a time` · Stories15M Q8_0, 8 Tokens | 6 | 742,008 ms | 220,970 ms | 3,36 | je 115.168 |
| `The capital of France is` · TinyLlama Q4_0, 2 Tokens | 1 | 44,475 s | 12,102 s | 3,67 | je 684.160 |

Stories15M benötigte einzeln 735,178 bis 749,217 ms und parallel 200,427 bis 230,832 ms. Einschließlich Konsolendialog lagen die Mediane bei 756,789 und 233,251 ms. Bei einer Wiederholung der Reihe für das kleine eingebaute Modell verschoben sich die Mediane auf 2,659 und 2,033 ms. TinyLlama ist ein einzelner Vergleich ohne Aufwärmlauf. Die Ergebnisse hängen vom Emulator und der Auslastung des Entwicklungsrechners ab. Sie lassen keine Aussage über native Geschwindigkeit, Energieverbrauch oder einen Vergleich mit macOS zu.

[Der Fehlertest](fault_check.py) baut eine temporäre Kopie mit zwei gezielt ausgelösten Fehlern im Decoder. Auf Cortex-A53 und Cortex-A72 brach eine Ausnahme auf CPU 2 die Anfrage vorzeitig ab. Eine Endlosschleife auf CPU 3 endete nach rund acht Sekunden durch den Timer. Die nächste Anfrage nach jedem Fehler lieferte auf allen vier CPUs wieder dieselbe Antwort und Zeilensumme. Nach jedem Aufruf waren 32.252 Seiten frei.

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
| What is a kernel? | The kernel manages memory, processes and devices. |
| Was ist ein Kernel? | Der Kernel verwaltet Speicher, Prozesse und Geraete. |
| Erklaere mir den Kernel bitte kurz. | Der Kernel verwaltet Speicher und Prozesse. |
| Wie funktioniert eine Sandbox? | Eine Sandbox begrenzt die Rechte eines Programms. |
| Wozu dient F6 auf dem Desktop? | Mit F6 wechselst du die Arbeitsflaeche. |

Das Modell kennt wenige Themen zu Betriebssystemen und zum Desktop. Es kann Wörter falsch kombinieren und eine Frage missverstehen. Die beiden Transformer-Demos haben **54.240 Parameter** für Englisch und **65.760 Parameter** für Deutsch. Es liest keinen aktuellen Systemzustand aus und führt keine Befehle aus.

### Vom Prompt zum nächsten Token

[Der Rust-Decoder](main.rs) läuft als eigenes, freistehendes ARM64-Programm in EL0. Er zerlegt die Eingabe in Folgen aus ASCII-Buchstaben und Ziffern, wandelt sie in Kleinbuchstaben um und überspringt unbekannte Wörter. Anschließend setzt er ein Startzeichen für die Antwort.

1. Das Modell addiert die gelernten Vektoren für Wort und Position.
2. Pro Schicht berechnet es Query, Key und Value. Ein Attention-Kopf gewichtet nur aktuelle und vorherige Positionen. Bereits berechnete Keys und Values liegen im privaten Speicher des Prozesses.
3. Auf die Attention-Projektion folgen ein Restpfad mit RMS-Normalisierung, ein zweischichtiges Netz mit ReLU und ein zweiter normalisierter Restpfad.
4. Eine gelernte Matrix liefert für jedes Token einen Wert. Der Decoder wählt den größten Wert und verwendet das erzeugte Token als nächste Eingabe. Das Endzeichen beendet die Antwort.

Der [Kernel](../language.rs) kopiert bis zu 128 druckbare ASCII-Zeichen in einen [neuen Schutzraum](../program.rs). Die Modellseiten sind schreibgeschützt und nicht ausführbar. Der Decoder nutzt FP32, benötigt keine Laufzeitbibliothek und ruft keinen externen Dienst auf. Bei einer gültigen Antwort liefert er bis zu 256 druckbare ASCII-Zeichen. Er bricht nach höchstens 64 Vorhersagen oder am Kontextende ab. Ohne reguläres Endzeichen, bei ungültigem Modellaufbau oder ohne bekanntes Eingabewort meldet er Länge null. Der Kernel entfernt nach dem Aufruf den Adressraum.

### Training

Der [englische Korpus](corpus-en.txt) enthält 526 unterschiedliche Fragen und Formulierungen zu 48 kurzen Antworttexten. Der [deutsche Korpus](corpus.txt) enthält 577 Eingaben zu 52 Antworttexten. Jede Zeile beginnt mit einem Zieltext. Danach folgen die zugehörigen Eingaben, getrennt durch `|`. Der [C11-Trainer](train.c) lernt aus den richtigen vorherigen Tokens und minimiert die Kreuzentropie für jedes Antworttoken einschließlich des Endzeichens. Er verwendet Adam mit Gruppen von höchstens acht Beispielen, einen festen Startwert und 40 Epochen. Der mittlere Verlust pro Zieltoken fiel im englischen Prüflauf von 2,870756 auf 0,001966 und im deutschen von 2,835533 auf 0,000818.

Der normale Build bettet Vokabular und Gewichte für beide Sprachen sowie den kompilierten Decoder ein. Korpus, Trainer und Prüfprogramme laufen ausschließlich auf dem Entwicklungsrechner. Im Verzeichnis `Kernel` lässt sich mit einer separaten Ausgabedatei nachtrainieren.

```sh
mkdir -p build
clang -std=c11 -O3 -ffp-contract=off llm/train.c -lm -o build/train
build/train llm/corpus-en.txt build/model-en.bin
cmp build/model-en.bin llm/model-en.bin
build/train llm/corpus.txt build/model.bin
cmp build/model.bin llm/model.bin
```

Der Trainer benötigt einen Little-Endian-Rechner mit IEEE-754-Float32 und der C-Standardbibliothek. Die geprüfte Werkzeugkette auf ARM64 reproduzierte beide Dateien bytegenau. Andere mathematische Standardbibliotheken können bei Gleitkommarechnungen abweichen.

### Format und Ressourcen für LUMALM01

Die ersten 64 Bytes tragen die Kennung `LUMALM01` und sieben vorzeichenlose 64-Bit-Werte in Little Endian. Danach folgen die Token in jeweils 32 nullaufgefüllten Bytes. IDs 0, 1 und 2 stehen für unbekannt, Antwortbeginn und Ende. Alle Matrizen sind zeilenweise als FP32 abgelegt.

| Feld | Beispiel | Grenze des Decoders |
| --- | ---: | ---: |
| Vokabular V | 349 (EN), 469 (DE) | 131.072 |
| Vektorbreite D | 48 | 4.096 |
| Innere Breite H | 96 | 16.384 |
| Schichten L | 1 | 64 |
| Kontext C einschließlich Prompt und Antwort | 48 | 8.192 |
| Tokenfeld in Bytes | 32 | fest 32 |
| Reserviert | 0 | fest 0 |

Die Matrizen folgen in dieser Reihenfolge aufeinander. Zuerst kommen Tokenvektoren `V×D` und Positionsvektoren `C×D`. Je Schicht folgen vier Projektionen `D×D` für Query, Key, Value und Attention-Ausgabe sowie `H×D` und `D×H` für das zweite Netz. Den Abschluss bildet die Ausgabeprojektion `V×D`.

Die fünf Argumente von `generate` sind Modelladresse, exakte Dateigröße, Adresse der Datenseite, Adresse des Arbeitsspeichers und dessen Kapazität in Bytes. Die Datenseite enthält bei Offset 0 die Länge als u64, bei 8 den Prompt und bei 136 die Ausgabe. Für GGUF enthält Offset 392 zusätzlich das Tokenlimit als u64. Im Gast stehen ab Offset 400 die Threadzahl und ab Offset 512 das Postfach bis ausschließlich Offset 1152. Nur im Gast ruft der Kernel die drei Arbeitsthreads mit Modelladresse null und CPU-ID im zweiten Argument auf. Die drei Bereiche müssen getrennt und auf acht Bytes ausgerichtet sein.

Der Decoder braucht `4 × (4D + H + C + 2LCD)` Bytes für Zwischenergebnisse und den KV-Cache. Beim eingebetteten Modell sind das 19.776 Bytes. Die englischen Gewichte liegen auf eigenen 4-KiB-Seiten zwischen dem Prüfprogramm und der Adresse `0x48200000`. Dort beginnt das deutsche Modell mit maximal 512 MiB. Der Arbeitsbereich ist auf 64 MiB begrenzt. Zusätzlich gelten die verfügbare Seitenzahl und die Laufzeitgrenze. Größere kompatible Modelle müssen beim Build eingebettet werden. Für externe GGUF-Dateien gelten die oben aufgeführten Grenzen.

### Prüfungen des eingebauten Modells

Im Verzeichnis `Kernel` mit der [Werkzeugkette des Kernels](../README.md) ausführen. Der erste Aufruf kompiliert den Decoder zusätzlich für einen ARM64-Entwicklungsrechner. Die Gasttests verwenden QEMU.

```sh
python3 -B llm/check.py
sh build.sh
python3 -B verify.py --boot
python3 -B llm/check.py --guest --cores 1
python3 -B llm/check.py --guest --cores 4
python3 -B llm/check.py --shape-guest
```

[Das Prüfprogramm](check.py) lieferte folgende Ergebnisse.

- Auf dem ARM64-Host stimmten beide Trainingsdateien bytegenau überein. Fehlerhafte Dateigrößen, ein ungültiger Header, ungültige Zeichen und ein um ein Byte zu kleiner Arbeitsbereich wurden abgewiesen. Markierungen hinter den Puffern blieben intakt. Bei genullter Ausgabeprojektion erzeugte der Decoder keine Antwort.
- Im Gast liefen auf Cortex-A53 und Cortex-A72 jeweils 558 englische und 609 deutsche Anfragen mit einem und ebenso viele mit vier Threads. Nach jeder Anfrage bestätigte der Test die Arbeit auf den gewählten CPUs und 32.252 freie Seiten. Alle 1.103 Trainingseingaben ergaben den jeweiligen Zieltext.
- Bei je 32 weiteren Formulierungen prüfte der Test nach der Tokenisierung, dass keine im Training vorkam. Alle 64 Ausgaben stimmten auf beiden CPU-Modellen und dem Host mit einer separaten Python-Rechnung ohne KV-Cache und mit doppelter Genauigkeit überein. **31 von 32** englischen und **30 von 32** deutschen Antworten trafen den vorgesehenen Zieltext genau. Das ist eine kleine Entwicklungsstichprobe.
- Auf „How do threads differ from processes?“ erzeugte das Modell eine andere Formulierung zum geteilten Prozessspeicher. Auf „Was macht der Kernel mit dem Speicher?“ antwortete das Modell mit einer Erklärung des Arbeitsspeichers. Bei „Wie finde ich den freien RAM?“ entstand der fehlerhafte Satz „Mit Der Arbeitsspeicher haelt Daten laufender Programme bereit.“
- Der letzte Aufruf ergänzt in einer temporären Kopie 26 Schichten mit Nullmatrizen. Die resultierenden 27 Schichten belegen als Datei 2.195.040 Bytes und benötigen 499.008 Bytes Arbeitsbereich. Beide Gasttypen bestanden damit fünf Generierungen und drei Ablehnungen. Dieser Test prüft die Adressierung über die 2-MiB-Grenze und die variablen Dimensionen. Er erlaubt keine Aussage zur Qualität eines größer trainierten Modells.
