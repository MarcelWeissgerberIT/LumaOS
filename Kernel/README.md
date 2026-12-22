# LumaOS 0.10.13 · ARM64-Kernel

Dieser freistehende Kernel startet auf dem [virtuellen ARM64-Board von QEMU](https://www.qemu.org/docs/master/system/arm/virt.html). Die vier virtuellen CPUs führen jeweils eigene Timer, Prozesswarteschlangen, Kernelstacks und Seitenvorräte. Benutzerprogramme werden im unprivilegierten Modus EL0 unterbrochen. Der Kernel arbeitet im privilegierten Modus EL1.

## Desktop 0.10.13

Mit `python3 -B test_zunder_energy.py --screen solar.ppm` prüfst du den [Solarbericht](test_zunder_energy.py) im ARM64-Gast. Der Test wechselt die Ansicht per Klick, misst die Balken und verkleinert das Fenster. Für beide Zeiträume zusammen darf es nur einen Seitenabruf geben.

Mit `python3 -B test_zunder_workspace.py` öffnet der ARM64-Gast eine [lokale Web-App](test_zunder_workspace.py). Das Skript prüft den Klassenwechsel per [JavaScript](JavaScript.md), die sichtbaren [CSS](CSS.md)-Änderungen und die Spaltenbreiten vor und nach dem Verkleinern. Der [Anmeldetest](test_zunder_login.py) prüft Auswahllisten, die Vorschau und zwei aufeinanderfolgende HTTPS-Formulare. Die [OAuth-Tests](OAuth.md) verwenden zwei lokale Anbieter. Echte Google- und GitHub-Konten bleiben ungeprüft.

**F11** schaltet in Zunder zwischen Fenster und Vollbild um. **Passkeys** oder **Strg+Umschalt+P** öffnet die [lokale Verwaltung](WebAuthn.md#passkeys-verwalten). Bei aktivem Browser blättert das Mausrad durch die Seite. Der Desktop bleibt bei Abbruch, App-Wechsel und Bildschirmsperre für die Eingabeverteilung zuständig.

Auf dem QEMU-Board mit GICv3 schlafen die drei [Nebenkerne](smp.rs) zwischen Arbeitsaufträgen. Der Hauptkern weckt sie mit einem gemeinsamen Interrupt, sobald die Arbeit bereitsteht. GICv2 nutzt weiterhin `WFE` und `SEV`. Unter macOS prüft `python3 -B test_accel.py --require-hvf --runs 3 --idle-seconds 5` die CPU-Zeit der Test-VM im Leerlauf und eine anschließende Vierkernberechnung.

**F9** öffnet [Zunder](Browser.md). Aktiviere das Internet im Browser und gib eine Domain ein. Der Gast erledigt [DNS, TCP und HTTP](Netzwerk.md) sowie die [TLS-Prüfung](HTTPS.md) selbst. Die neue Mac-App stellt die VirtIO-Netzwerkkarte, [Stammzertifikate](net/Roots.md), Startzeit und Zufallsdaten bereit. Aus den Quellen startet `python3 -B desktop.py --zunder` mit derselben Freigabe. Drei Tabs nutzen eine Warteschlange und halten jeweils bis zu 1 MiB entpacktes HTML. Die Übertragung ist pro Antwort auf 256 KiB begrenzt. **F8** lädt Bilder und **F7** aktiviert JavaScript. **Strg+S** lädt [Stylesheets](CSS.md). [Formulare](Forms.md) zeigen vor dem Versand die Zieladresse. Für Web-Apps gibt es Flexbox, Grid, bestätigte `fetch`-Anfragen per GET oder POST, [Sitzungscookies](Sessions.md) sowie [OAuth mit PKCE](OAuth.md) und [lokale WebAuthn-Passkeys mit PIN](WebAuthn.md). **Strg+K** löscht die Cookies aller Tabs.

Der [Update-Dienst](update/README.md#deutsch) prüft signierte ARM64-Gastabbilder und startet einen Kandidaten auf einer Kopie des Laufwerks. [Luma Code](Code.md#deutsch) bietet Markdown, LumaScript, [Rust](Rust.md) und lokale Git-Historien für Projekte mit mehreren Dateien. GitHub-Transfers laufen über Git auf dem Mac. Der [Mac-Starter](macos/README.md) übergibt das nutzbare Seitenverhältnis beim Start. Der frühere Apple-Testpfad bleibt separat.

## Den Ziel-Mac prüfen

Mit `sh apple/check/build.sh` und einem stabilen Rust-Compiler baust du [LumaCheck](apple/check/README.md#deutsch). `./build/check/LumaCheck --lang de --brief` zeigt die Modellkennung, den Chip und die Platine des lokalen Macs. `--luma-only` prüft zusätzlich den Datenträger und die APFS-Rollen. Der Status 3 bedeutet, dass der Betrieb als einziges System noch nicht möglich ist. Der Prüfer hat keine Installationsfunktion. Kernel und Prüfer teilen zwei [Hardwareprofile](apple/profile.rs). Auf dem per Kabel verbundenen zweiten Mac prüft `./build/check/LumaCheck --lang de --usb` ausschließlich die Modellkennung des Gegenübers.

Mit `./build/check/LumaCheck --lang de --keyboard` prüfst du auf dem Air den Gerätebaum. Der [Empfangstest](apple/keyboard/README.md) braucht einen bereits aktiven MTP-Coprozessor. QEMU stellt dafür zwei virtuelle Register und synthetische Nachrichten bereit.

## Zweites Startziel für Apple Silicon

Für 0.9.9 gibt es einen [Starttest ab dem Reset](apple/RAM-System.md#deutsch). Das eigene Rust-Test-ROM lädt in QEMU das unveränderte Mach-O. Der Kernel startet zwei Dienste sowie INIT und HOME in eigenen Adressräumen. Mit `./build/check/LumaCheck --lang de --startup` lässt sich auf dem Air nach einer passenden Volumegruppe suchen. Die [Tests am echten Gerät](apple/Hardwaretests-0.9.9.md#deutsch) stehen noch aus.

Das [Air-Startbild](apple/Air-QEMU.png) stammt aus dem zusätzlichen Test `python3 -B apple/test_air.py` mit einem simulierten 13-Zoll-MacBook Air M4. Der physische Start auf dem Air ist noch offen. Es gibt keinen Installer. macOS und die Apple-Startbereiche müssen für den Test nicht verändert werden.

Der [Apple-Startkern](apple/README.md) nutzt den gemeinsamen Speicherzugriff, IPC-Kanal und Teile der Anzeige. `sh apple/build.sh` erzeugt ein eigenes Mach-O. `python3 -B apple/test.py` prüft den Einstieg über simulierte Firmwaredaten und eine 16-KiB-MMU. Zwei EL0-Dienste wechseln kooperativ den Adressraum und geben die Laufzeit per IPC und Bildspeicher aus. Der [WLAN-Abgleich](apple/wlan/README.md) für den M5 Max bleibt auf dem Air deaktiviert. Die folgenden Abschnitte beschreiben den vollständigen Kernel für QEMU `virt`.

## Start

Der [Desktop mit Anmeldung](Accounts.md#deutsch) nutzt auf Apple Silicon nach erfolgreicher Prüfung HVF mit GICv3. Als Rückfall und für das Terminal verwendet der Starter TCG mit GICv2. Das virtuelle Board hat vier CPUs und standardmäßig 12 GiB virtuellen Gast-RAM. Bei großen GGUF-Dateien erhöht der Starter den Arbeitsspeicher auf bis zu 19 GiB. Desktop und Terminal teilen das verschlüsselte LumaFS-Laufwerk. Die reinen Boot- und Mehrkerntests kommen ohne Laufwerk aus. Beide Modi starten standardmäßig offline. Für Tests bietet der Starter [VirtIO-Ethernet](Netzwerk.md), den optionalen Start über [Mac-WLAN](Mac-WLAN.md) oder einen [seriellen WLAN-Adapter](wifi/README.md) an. Das ELF wird direkt geladen. Die Tests laufen mit [mehrfädiger TCG-Emulation](https://www.qemu.org/docs/master/devel/multi-thread-tcg.html) auf Cortex-A53 und Cortex-A72. Die virtuelle CPU-Ausführung ist kein Benchmark für reale Zielgeräte.

**Vor dem ersten regulären Start mit LumaDB 1.2 die VM beenden und `data/LumaFS-0.6.img` vollständig sichern.** Desktop und Terminal stellen bestehende 256- und 512-MiB-Abbilder automatisch um. Nach dem erfolgreichen Start ersetzt die geprüfte Arbeitskopie das bisherige Abbild. Ältere Kernel benötigen die Sicherung. Der [Leitfaden zur Umstellung](LumaDB-Volumes.md#deutsch) erklärt den Speicherbedarf auf dem Host.

```sh
sh build.sh
python3 verify.py --boot
sh Start.command
```

Mit `python3 desktop.py` oder `sh Desktop.command` startet die VM mit [interaktivem Desktop](../Desktop/README.md), einer virtuellen Tastatur, einem absoluten Zeigegerät und dem [verschlüsselten Laufwerk](LumaFS.md). Von dessen 2,5 GiB entfallen 512 MiB auf LumaFS und je 1 GiB auf die beiden LumaDB-Erweiterungen. Die Eingaben gehen ins Grafikfenster. Der [Framebuffer-Treiber](display.rs) richtet die Anzeige ein. [VirtIO-MMIO](virtio.rs) verbindet [Eingabe](input.rs) und [Massenspeicher](storage.rs) mit eigenen Datenpuffern im EL1-RAM. Der [Fenstermanager](desktop.rs) und die serielle Konsole nutzen dieselben Schnittstellen für [Texterzeugung](language.rs) und [App-Vorschläge](tasks/intent.rs).

Der [Build](build.sh) verwendet für den Kernel und die Apps den Zieltyp `aarch64-unknown-none-softfloat`. Der Decoder verwendet `aarch64-unknown-none` mit FP32. Er setzt Rust Nightly vom 1. März 2025 voraus, Commit `287487624357c19b22d27aa3ed584b8ccd080b4d`. Die internen Sprachdefinitionen für [no_core](https://doc.rust-lang.org/unstable-book/language-features/no-core.html) sind compilerabhängig. Bei vorhandener rustup-Installation die Version mit `rustup toolchain install nightly-2025-03-01 --profile minimal` bereitstellen. Alternativ kann `RUSTC` auf die Compilerdatei zeigen. Auch `CLANG`, `LLD` und `QEMU` akzeptieren absolute Pfade.

Clang assembliert den eigenen AArch64-Code. rust-lld verbindet ausschließlich `virt.o`, `cpu.o`, `user.o`, `kernel.o` und `programs.o`. Das [zweite Build-Skript](build_program.sh) erzeugt dafür aus dem eigenen Quellcode zwei eigenständig gelinkte Programme für EL0. Beide Programme und die trainierten Gewichte liegen in einem schreibgeschützten ELF-Segment. Es gibt im Zielabbild kein Cargo-Paket, keine Standardbibliothek, kein `core` oder `alloc`, keine C-Laufzeit und keine zugelinkten Compiler-Hilfsbibliotheken. Die Deklaration `extern "C"` legt die Aufrufkonvention fest. Rust-Compiler, Assembler, Linker, Emulator und Python laufen auf dem Entwicklungsrechner.

## Sprachen

Englisch ist die Standardsprache des Kernels. Der Desktop übernimmt beim ersten Start die lokal erkannte Sprache. Im Terminal lässt sich der Vorschlag bestätigen oder ändern. Für die Beispiele hier wähle Deutsch. Mit **F3 → Sprache** oder mit `lang` und einem Sprachcode in Lumas Terminal änderst du die gespeicherte Wahl. Im Kernelmonitor funktionieren die Großbuchstaben aus derselben Tabelle.

| Sprache | Taste | Luma |
|---|---|---|
| English | E | `lang en` |
| Deutsch | D | `lang de` |
| 简体中文 | Z | `lang zh` |
| Français | F | `lang fr` |
| Italiano | I | `lang it` |
| Suomi | S | `lang fi` |

Für einen einzelnen Start kannst du `python3 -B desktop.py --language fr` oder `python3 -B launch.py --language fi` verwenden.

## Texte bearbeiten

Der [Sprachkatalog](locales/README.de.md) trennt Benutzertexte, erkannte Befehle und feste Namen auf dem Laufwerk. Bearbeite die passende JSON-Datei, führe `sh build.sh` aus und starte die VM neu. `python3 -B test_locales.py` prüft die Kataloge und baut eine temporäre Shell mit geänderter Meldung.

## Desktop bedienen

Beende die Konsolen-VM, bevor du mit `python3 desktop.py` dasselbe LumaFS-Laufwerk öffnest. Klicke ins Grafikfenster, damit die Tastendrücke bei LumaOS ankommen.

![Der LumaOS-Desktop mit Arbeitsflächen und App-Leiste](../Desktop/LumaOS-0.9.5.png)

- **Apps finden.** Klicke oben links auf **LumaOS** oder drücke **Strg+Leertaste**. Tippe `we` und drücke **Enter**, um den [Browser](Browser.md) zu öffnen. In der unteren App-Leiste zeigt der Mauszeiger über einem Symbol den Namen und die Funktionstaste der App.
- **[LumaFLY](LumaFLY.md#deutsch) öffnen.** Drücke **F5** und dann **Strg+T**. Unter [Aufgaben](../Desktop/LumaFLY.png) planst du Erinnerungen, Sicherungen und [Abläufe über mehrere Apps](LumaFLY.md#app-übergreifende-abläufe). Im [Gedächtnis](../Desktop/LumaFLY-Gedaechtnis.png) kannst du Einträge prüfen oder löschen.
- **Fenster anordnen.** Ziehe ein Fenster an der Titelleiste bis zum linken oder rechten Bildschirmrand und lass los. Es nimmt die jeweilige Hälfte ein. Mit **F11** wechselst du zwischen der bisherigen Größe und dem maximierten Fenster. Bei Zunder schaltet **F11** das randlose Vollbild ein und aus. Die Schaltfläche zum Maximieren bleibt separat nutzbar.
- **Arbeitsfläche wechseln.** Wähle oben **Studio**, **Code** oder **Modelle**. **F6** wechselt zur nächsten Arbeitsfläche. In der App-Leiste markiert ein Strich das aktive Fenster. Punkte kennzeichnen weitere geöffnete Fenster der aktuellen Arbeitsfläche.
- **Darstellung anpassen.** Öffne über die Uhr oder **F3** die App **System**. Unter **Darstellung** kannst du für die laufende Sitzung zwischen **Morgenlicht** und **Abendblau** wählen und den **Glaseffekt** ein- oder ausschalten. **Mein Gerät** zeigt unter anderem den freien Speicher und den Netzwerkstatus.

## Luma Pulse

**Strg+P** öffnet die [Live-Ansicht](../Desktop/LumaPulse.png) im Systemfenster. Sie zeigt die letzten 60 Messintervalle für CPU, Gast-RAM und lokale KI. Mit **G** öffnest du die [Geräteansicht](../Desktop/LumaPulse-Devices.png) mit RAM-Belegung, GPU- und NPU-Status sowie vier Kurven für Netzwerk und Laufwerk. Ohne Hardwarezähler steht dort „Nicht verfügbar“. Im Terminal liefert `pulse hardware` die Übersicht und `pulse io` die Übertragungsraten. Unter **Verlauf** oder **Details** kannst du Desktop-Apps beenden oder mit ihrem Fensterinhalt neu starten. Im Luma-Terminal zeigt `pulse history` den Verlauf einmalig und `pulse live` fortlaufend bis zur Eingabe von **Q**. Über `pulse run APP` lassen sich installierte ARM64-Programme mit Tastatursteuerung starten. Die [Anleitung](LumaPulse.md#deutsch) erklärt Messwerte, Schutz vor Datenverlust und automatische Wiederherstellung.

**P** wechselt zu den [Ressourcen pro Prozess](../Desktop/LumaPulse-Resources.png). **T** schaltet zwischen Datenraten und Summen seit dem Start der Instanz um. `pulse resources live` zeigt die Prozesse im Terminal. Mit `pulse process #5` wählst du die Instanz mit der Nummer 5, `pulse ledger` summiert die Übertragungen aller Instanzen je Rolle seit dem Systemstart. `pulse optimize` zeigt, wann [LumaFLY die Hintergrundarbeit anpasst](LumaPulse.md#lumafly-und-die-systemlast).

## LumaDB 1.2

Mit `db stats` prüfst du in Luma die [Datenbank](LumaDB.md#deutsch). **System → Mein Gerät** zeigt die Belegung der aktuellen Kapazität. Auf erweiterten Laufwerken wächst diese von 2.032 auf 4.096 Einträge und verdoppelt sich anschließend bis zur Grenze von 2.097.152 Einträgen. Die automatische Verdichtung arbeitet im Hintergrund. Lese- und Schreibzugriffe laufen während der Kopie und Prüfung weiter. `db maintenance` zeigt den Fortschritt und `db maintenance timing` die gemessenen Zeiten. Ein aktiver Snapshot verhindert den Wechsel. Die synchrone Variante `db compact` bleibt für die ausdrückliche Wartung verfügbar.

Das verschlüsselte Log enthält öffentliche Schlüssel, private App-Zustände und die Erinnerungen von LumaFLY. Ab 32 Einträgen prüfen vier Kerne beim Wiederaufbau die Daten. CPU 0 führt anschließend die gültigen Änderungen in ihrer ursprünglichen Reihenfolge zusammen. Die [Vektorsuche](LumaDB-Search.md) baut ihren Index beim Start auf. Während der Verdichtung entsteht der neue Index getrennt vom aktiven. So kann schon die erste Suche nach dem Wechsel darauf zugreifen.

## LumaScript

Unter **LumaFLY → Aufgaben → LumaScript** erstellst du [kleine Apps und Zeitpläne](LumaScript.md#deutsch) als Markdown-Dateien. Über **Mit KI erstellen** oder `fly script make NAME BESCHREIBUNG` plant das lokale Modell die App. Nach einem Neustart stellt LumaFS den gespeicherten [App-Zustand](LumaFS.md#app-zustände-von-lumascript) wieder her. Der [Interpreter](apps/lumascript.rs) prüft jedes Dokument in einem kurzlebigen EL0-Prozess. Der [Kernel](agent/fly_script.rs) prüft das Ergebnis und übergibt bestätigte Aktionen an den vorhandenen Zeitplaner. Die [Tests](LumaScript.md#examples-and-tests--beispiele-und-tests) prüfen Konsole, Desktop und Speicherung im ARM64-Gast.

Das [Fenstermodul](desktop/script.rs) verwaltet zwei unabhängige EL0-Instanzen. Der [Renderer](apps/script_window.rs) sendet Feldwerte und nummerierte Aktionen an den [Kernel](agent/script_windows.rs). Die [App-Erweiterung](agent/script_extend.rs) validiert einen geänderten Markdown-Block und veröffentlicht die Kopie samt bisherigen Werten in einer LumaFS-Transaktion. Siehe [Formulare und Listen](LumaScript.md#fenster-öffnen-und-apps-erweitern).

## Externe ARM64-Programme

`python3 -B codex.py` verbindet das Terminal mit der installierten CLI im Gast. Die [Sitzungsanleitung](linux/Codex.md) erklärt die Anmeldung, Modellanfragen, die eigene Rust-Shell `lsh` und die Übernahme freigegebener Textänderungen. Die Codex-Sitzung läuft in einer eigenen VM mit demselben LumaFS. Sie nutzt nach dem Laden zusätzlich den anfänglichen ELF-Transferpuffer für private Mappings. Die [Prüfergebnisse für 0.9.5](linux/Pruefprotokoll-0.9.5.txt) benennen Testumfang und Grenzen.

`python3 -B codex.py shell --project .` startet nach `sh build.sh` die Projektshell mit einer gefilterten Aufnahme des aktuellen Verzeichnisses. Mit `agent --online --project ORDNER` kann Codex nach jeder einzelnen Freigabe [Befehle in dieser Shell ausführen](linux/Codex.md#projektshell). Die Shell nutzt ein temporäres, eigenes LumaFS ohne Benutzeranmeldung. Die optionale Git-Ansicht bleibt schreibgeschützt.

Mit `python3 -B demo_codex.py --fetch --console` lässt sich die separat bezogene [Codex CLI](linux/README.md) in einem temporären LumaFS installieren und direkt im Gast starten. Der Starter prüft das Paket. `codex --version` und `codex --help` laufen nach einem Neustart ohne Netzwerk und ohne Hostzugriff aus der App. Die [Prüfergebnisse](linux/Pruefprotokoll-0.9.2.txt) enthalten auch die Tests der neuen Speicher- und Threadfunktionen.

`python3 -B demo_apps.py` installiert `echo` und `summe` auf einem temporären verschlüsselten Laufwerk und öffnet die App-Konsole. Für dauerhafte Installationen und eigene ELF-Dateien siehe [Programme für das Linux-ABI](linux/README.md). Der [Lader](linux/runtime.rs) richtet auf CPU 0 die ASID 138 ein. Für externe Programme liegt ein eigenes Speicherfenster bei den physischen Adressen `0x50000000` bis exklusiv `0x80000000`. Im unteren virtuellen Bereich liegen nur Prozessseiten. Der IRQ-Pfad erreicht den Interruptcontroller über einen privilegierten Alias. Der [Dispatcher](linux.rs) erkennt für diese Prozesse ausschließlich `svc #0` mit den dokumentierten Linux-Aufrufnummern. Die eingebetteten Desktop-Apps verwenden weiterhin ihre eigene Schnittstelle.

## Die Konsole

`sh Start.command` startet den [Systemagenten](Agent.md). Für ein neues Laufwerk fragt der Starter nach einem Benutzernamen und zweimal nach der neuen Passphrase. Später wird sie zum Entsperren abgefragt. Am Prompt `Luma >` zeigt `hilfe` die verfügbaren Aufträge und `ende` öffnet den Kernelmonitor. Für einen direkten Einstieg in den Monitor `python3 -B launch.py --monitor` verwenden. Der [Starter](launch.py) läuft auf dem Entwicklungsrechner. Die Dateiverschlüsselung, die Agentenfunktionen und die Modellausführung laufen im Gast.

Der Start erzeugt neun erwartete `FAULT`-Zeilen für allgemeine Prozessprüfungen und vier `MODEL FAULT`-Zeilen für den Modellbereich. Erst `READY` zeigt den erfolgreichen Abschluss an. Im seriellen Modus versteht das Hauptmenü einzelne Tasten ohne Eingabetaste. Der Agent, der Decoder, die App-Suche und der Browser haben eine eigene Zeileneingabe. `FAIL`, `FATAL` und `USER ERROR` sind Diagnosemeldungen für unerwartete Fehler.

| Taste | Funktion |
|---|---|
| `A` | [App-Konsole](linux/README.md) auf verschlüsseltem LumaFS öffnen. `liste` zeigt die Pakete, `start summe 17 25` startet ein installiertes Programm und `ende` kehrt zum Monitor zurück. |
| `f` | Eine Adresse für den [Textbrowser](Browser.md) eingeben, etwa `luma://start`. |
| `0` | Aktives ESP-AT-WLAN trennen. Im Desktop übernimmt F12 diese Funktion. |
| `n` | Kernzahl, Matrixzeilen und Zeitmessung der letzten Modellanfrage. |
| `o` | Den Systemagenten öffnen. Die Oberfläche bleibt aktiv, bis `ende` eingegeben wird. |
| `k` | Den Inhalt der großen verschlüsselten Dateien prüfen. Nur die Testkonfiguration von [test_vault.py](test_vault.py) schaltet die schreibenden Proben frei. |
| `j` | Dauerbetrieb aller vier lokalen Scheduler mit 64 Threads. `s` zeigt vier fortlaufende Zähler in CPU-Reihenfolge. `x` stoppt alle vier Warteschlangen und prüft die Freigabe. |
| `u` | Vierkerntest mit individuellen Timerwerten und anschließender Kommunikation zwischen zwei Kernen. |
| `l` | Interaktiver Isolationstest mit zwei Prozessen auf CPU 0. `s` zeigt vier Zähler je Prozess. `p` pausiert A, `c` setzt A fort. `f` löst einen echten Zugriff auf die geschützte Adresse `0x40080000` aus. A wird beendet, B rechnet weiter. `n` erzeugt A neu, `k` beendet A gezielt, `x` verlässt den Versuch. |
| `v` | Gemeinsame Modellblöcke, Budget, Entzug, Schreibschutz und Ausführungsverbot prüfen. |
| `e` | Eine Frage an das [lokale Sprachmodell](llm/README.md) eingeben. Enter erzeugt die Antwort. `LM EMPTY` signalisiert, dass keine verwertbare Antwort vorliegt. |
| `c` | Eine lokale Anfrage an die [App-Suche](Intent.md) eingeben. Eingabetaste schließt die Zeile ab. Die serielle Konsole zeigt den Vorschlag an. |
| `g` | Klassifikation, ungültige Eingaben, Schreibschutz und Freigabe prüfen. |
| `p` | Datenträgertest für die separate Test-VM mit VirtIO-Laufwerk. Schreibt bei leerer Notiz eine Testzeile. Auch im interaktiven Monitor kann die Testzeile in eine leere Notiz geschrieben werden. Ohne Laufwerk erscheint `STORAGE OFFLINE`. |
| `z` | Zahl der eigenen Einträge im obersten Ordner anzeigen. Nur mit dem Startsignal aus [test_persistence.py](test_persistence.py) wird ein Testbaum angelegt und geprüft. |
| `d` | Index und Nutzdaten des [LumaFS-Laufwerks](LumaFS.md) prüfen. |
| `m`, `r`, `t` | Vollständiger Seitentest, 13 EL0-Testprozesse oder 64 Threads auf einem einzelnen Kern als Vergleich. |
| `i` | Zahl der freien Seiten im allgemeinen Pool. Bei freier Testseite sind es nach den Prüfungen `0x7dfc`, also 32.252 Seiten. |
| `a`, `b`, `w`, `s`, `x`, `y` | Im Hauptmenü eine manuelle Seite für Testkennung A oder B belegen, als A beschreiben, inspizieren oder als A bzw. B freigeben. |
| `h`, `q` | Hilfe oder Warten auf ein Ereignis. Strg+C beendet den Emulator. |

## Speicher und Scheduling

- **[Start und Ausnahmen](virt.S)**. CPU 0 ruft für die drei weiteren CPUs `PSCI CPU_ON` per HVC auf. Jede CPU hat einen eigenen 64-KiB-Kernelstack mit einer 4-KiB-Schutzseite und eigene [Timer- und Registerroutinen](cpu.S). Die verteilte Interruptsteuerung wird einmal initialisiert. Pro Kern werden die lokale CPU-Schnittstelle und der physische Timer eingerichtet.
- **[Koordination](smp.rs)**. Die Boot-CPU trennt für einen Mehrkernauftrag vier disjunkte Freilisten mit je 128 Seiten ab. Jeder Kern besitzt seine Liste bis zur synchronisierten Rückgabe exklusiv. Freigabe und Übernahme der Aufträge verwenden ARM-Release-/Acquire-Operationen. Die übrigen CPUs warten zwischen diesen Aufträgen unter GICv3 mit `WFI` und unter GICv2 mit `WFE`. Der Monitor läuft auf CPU 0.
- **[Scheduler](tasks.rs)**. Pro CPU wählt Round Robin zunächst einen Prozess, dann einen seiner lauffähigen Threads. Pro Prozess gibt es vier Threadplätze. Der Timer unterbricht einen Thread nach nominell 1,95 ms. Bei Systemaufrufen bleibt die absolute Deadline bestehen. Spätestens 64 Systemaufrufe beenden eine Zeitscheibe. Im Kernel bleibt die Präemption abgeschaltet. Prozesse bleiben an einen Kern gebunden.
- **[Adressräume](mmu.rs)**. Dreistufige Seitentabellen, 39 virtuelle und 36 physische Adressbits. Der Kern hat die Kennung 0. Die 16 Prozessplätze jeder CPU haben eigene ASIDs, insgesamt 1 bis 64. Der Mehrkerntest belegt vier Prozessplätze pro CPU. Der Kernel invalidiert geänderte Nutzereinträge gezielt und vor einer Wiederverwendung alle Einträge der betreffenden ASID. Hintergrund bietet die [ARM-Dokumentation zur Speicherverwaltung](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/LearnTheArchitecture-MemoryManagement-101811_0100_00_en.pdf#page=16).
- **[Seitenverwaltung](memory.rs)**. Die ersten 2 MiB des RAMs sind reserviert. Der allgemeine Pool liegt bei `0x40200000` bis vor `0x48000000`. Vier seiner 32.256 Seiten dienen den gemeinsamen Kernelabbildungen. Private Seiten werden vor der ersten Nutzung und danach bei jeder Freigabe genullt.
- **[LumaDB](mmu.rs)**. Bei erweitertem Laufwerk bildet der Kernel zwei Bereiche mit je 2 GiB für Daten und Indizes ab der virtuellen Adresse `24 << 30` ausschließlich in EL1 ab. Der physische Bereich beginnt bei 8 GiB zuzüglich der auf volle GiB aufgerundeten GGUF-Dateigröße.
- **[Modelle](model.rs)**. CPU 0 steuert die Modellverwaltung zwischen den Mehrkernaufträgen. Der physische Bereich von 4 bis vor 8 GiB ist ein separater Pool für 2-MiB-Blöcke. Der Test reserviert 8 GiB virtuell mit 36 KiB Verwaltungsdaten für das Modell, zuzüglich der Seitentabellen seiner Leser. Der Kernel lädt die drei ausgewählten Blöcke einmal aus dem RAM-Laufwerk. Erst nach dem Versiegeln können beide Prozesse dieselben Seiten nur lesend und ohne Ausführungsrecht einblenden. Solange eine Referenz besteht, scheitert die Freigabe.

Die Prozesse des Scheduler-Tests teilen sich eine unveränderliche Programmseite bei `0x80000000`. Die private Datenseite liegt bei `0x80001000`, der Heap umfasst bis zu 16 Seiten ab `0x80010000`. Unterhalb von `0x80200000` liegt je Thread ein eigener Stack mit einer Schutzseite. **Die Isolationsgrenze ist der Prozess.** Threads eines Prozesses teilen sich den Adressraum. Die Register aller vier Threads liegen zusammen mit der Prozessverwaltung in einer privilegierten Seite.

## Apps, Systemagent und Decoder

Beim Start des Desktops erzeugt der [Kernel](program.rs) für Notizen, System, Hilfe, Dateien, Luma und Zunder sechs eigene Seitentabellen mit den ASIDs 128 bis 132 und 137. Ein gemeinsames schreibgeschütztes Programm enthält den [App-Code](apps/main.rs). Ab `0x80080000` liegen 32 KiB private Daten je App. Zunder erhält 1.568 private Datenseiten (6.272 KiB) für drei Tabs, Formulare, Stylesheets, Skripte und Bilddaten. Acht Seiten enthalten Layoutdaten, eine weitere speichert CSS-Breitenberechnungen, 224 Seiten dienen als temporärer Speicher zum Laden und Dekodieren. Jede App hat einen privaten Stack von 64 KiB mit Schutzlücke. Daten und Stack sind nicht ausführbar. Das Ausblenden eines Fensters erhält den Zustand der App.

Der [Fenstermanager](desktop.rs) besitzt Fokus, Geometrie, Titel und Bildpuffer. Die Apps erhalten einzelne Ereignisse über die [festen Datenfelder](app_abi.rs). Sie können höchstens 96 Zeichenaufträge mit jeweils 128 Bytes zurückgeben. Der [Dienst in EL1](desktop/service.rs) prüft Länge, Position und Abmessungen sowie den Absender jeder Aktion. Die App kann dem Dienst keine beliebigen Speicheradressen vorgeben.

Für Bedienelemente mit dem Zeichenauftrag `CONTROL` prüft der Dienst, ob der Mauszeiger über ihrer Fläche liegt, und hebt sie hervor. Der [Renderer](paint.rs) berechnet den Glaseffekt aus dem Desktop-Hintergrund. Inhalte anderer Fenster fließen dabei nicht ein.

| Absender | Vom Dienst vermittelte Aktionen |
|---|---|
| Notizen | Markdown bis 4.096 Byte bearbeiten, [als Vorschau anzeigen](../Desktop/README.md#markdown-in-notizen) und speichern. In größeren Dateien schreibgeschützt blättern. |
| System | Gerätestatus anzeigen und per Klick Hintergrund und Glaseffekt ändern |
| Hilfe | Luma öffnen |
| Dateien | Einträge im aktuellen Ordner verwalten und Dokumente zum Bearbeiten öffnen |
| Luma | Den Systemagenten aufrufen, einen App-Vorschlag anfordern oder eine der übrigen Apps öffnen |
| Zunder | Interne Seiten und HTML der Datei-App lesen, HTTP und [HTTPS](HTTPS.md) abrufen, [Bilder](Image.md) mit F8 laden, [Skripte](JavaScript.md) mit F7 aktivieren und [Formulare](Forms.md) nach Bestätigung absenden. POST und Sitzungscookies benötigen HTTPS |

Der [Agentendienst](agent.rs) prüft direkte Eingaben zuerst auf [LumaFLY-Befehle](agent/lumafly.rs). Gedächtnis und [Zeitplan](agent/fly_plan.rs) liegen auf dem verschlüsselten LumaFS. Die Desktop-App erhält nur die Daten für die Anzeige. Die [lokale Erkennung](agent/fly_learn.rs) prüft Vorlieben und Routinen mit einem eigenen [Sprachmodell](llm/README.md#local-relevance-model-for-LumaFLY). Der Zeitplan unterstützt bis zu acht Aufgaben und führt keine Shell-Befehle aus. Der [Ablaufplaner](agent/fly_flow.rs) verbindet Dateien, Notizen und Web über geprüfte lokale Ergebnisse.

Für andere Aufträge erstellt der Dienst einen eigenen [Planer](apps/planner.rs) mit ASID 136. Der Prozess erhält einen begrenzten Eingabetext, gibt eine Aktionsnummer und zugehörige Felder zurück und wird beendet. Dateisystem und Fenster verwaltet der Dienst mit den dafür vorgesehenen Schnittstellen. Bei einer freien Frage startet er stattdessen die Textgenerierung in einem weiteren Adressraum. Die beiden Programme teilen keine beschreibbaren Seiten.

Der [Decoder](llm/main.rs) erhält pro Anfrage die ASID 133. Unter den eingebetteten Programmen wird FP/SIMD nur für diesen Prozess freigeschaltet. Externe ARM64-Programme erhalten einen eigenen FP/SIMD-Kontext. Die Register werden beim Übergang bereinigt. Der Kernel überprüft die Länge und die Zeichen der erzeugten Antwort, entfernt die Abbildungen und gibt die privaten Seiten zurück.

- **Eingebettetes Modell.** Bei `LUMALM01` liegen die Gewichte ab `0x90000000`. Obergrenzen sind 512 MiB Gewichte und 64 MiB privater Arbeitsbereich. Der Kernel berechnet die Zahl benötigter Arbeitsseiten anhand der Dimensionen.
- **Externe GGUF-Datei.** Der [Modelltreiber](model_disk.rs) identifiziert beim Start genau ein schreibgeschütztes VirtIO-Blockgerät. Er überträgt vollständige Sektoren per DMA in Blöcken von bis zu 1 MiB ab der physischen Adresse `0x200000000`. Der [Starter](boot.py) stellt die bis zu 511 restlichen Bytes über den [QEMU-Lader](https://www.qemu.org/docs/master/system/generic-loader.html) bereit. Der Prozessdienst bildet die Datei nur im Modellprozess ab. Für vollständige GiB reicht je ein L1-Eintrag, für den Rest verwendet er 2-MiB-Blöcke und bis zu eine letzte Seitentabelle. Die 48 MiB für Zwischenergebnisse und den KV-Cache beginnen bei `0x81000000`. Die Dateigröße ist auf 8 GiB begrenzt. Die [Modellbeschreibung](llm/README.md) nennt die weiteren Formatgrenzen.

Beide Gewichtstypen sind nur lesbar und nicht ausführbar. Das GGUF-Laufwerk wird ausschließlich beim Start gelesen und bleibt vom beschreibbaren LumaFS getrennt. Die Entschlüsselung des Dateisystems schützt keine externen Modelldateien auf dem Host.

Der [lokale Auftragsdienst](agent/jobs.rs) führt fällige Schritte in der Desktop- und Konsolenschleife aus. Nur der Browserprozess darf einen URL-Abruf beantragen. Bei einem [Projektziel](Agent.md) sucht der Planer in einem neuen EL0-Aufruf die nächste zulässige Aktion. Der [Browserdienst](browser.rs) prüft die Eingabe für Navigation, zusätzliche Ressourcen und bestätigte POST-Formulare. Der [Parser](apps/browser.rs) und der [Interpreter](apps/javascript.rs) arbeiten in EL0. Die TLS-Daten ab `0xc9000000`, die optionalen Pins ab `0xc9020000` und die alternative CA-Tabelle ab `0xc9040000` sind nur in EL1 zugänglich. Der [Ladedienst](browser/loader.rs) sichert Anfragen, Antworten und einen eigenen Stack im Bereich `0xcd050000` bis vor `0xcd180000`. Der [Cookie-Speicher](net/session.rs) belegt danach 25 Seiten bis vor `0xcd199000`. Nach Abschluss wandert das Dokument seitenweise in den anfragenden Tab. Auftragszustand und flüchtige Änderungszähler belegen den Bereich ab `0xce000000`.

Desktop und Agent laufen auf CPU 0. Die Inferenz kann vier EL0-Threads desselben Prozesses auf den vier CPUs nutzen. Der [Decoder](llm/README.md) teilt Matrixzeilen zwischen ihnen auf. Die GGUF-Voreinstellung ist vier, für LumaLM ist sie eins. Der Starter akzeptiert `--cores 1` und `--cores 4`. Die Oberfläche wartet während der Inferenz. Die einzige reguläre Rückkehr ist `svc #0` mit `x8=0`. Der Timer begrenzt einen App-Aufruf auf eine halbe Sekunde, den eingebetteten Decoder auf acht Sekunden und die GGUF-Berechnung auf 600 Sekunden. Ein fehlerhaftes Fenster wird als beendet angezeigt. Die Startprüfung `PROGRAM PASS` kontrolliert getrennte Daten, sieben erwartete Ablehnungen, einen Zeitabbruch, FP-Register und die Zahl der freien Seiten.

## Systemaufrufe und Nachrichten der Scheduler-Tests

Die [Testprogramme](user.S) verwenden `svc #0`. In `x8` steht die Nummer, in `x0` und `x1` stehen die Argumente. Das Ergebnis kommt in `x0` zurück. Unbekannte Aufrufe liefern null.

| Nr. | Operation | Verhalten |
|---|---|---|
| 0 | Ende | Status null beendet den Thread. Ein Fehlerstatus beendet im Test den Prozess. |
| 1 | Start | Ausgerichtete Programmadresse und Startargument. Liefert eine Thread-ID 1 bis 4 oder null. |
| 2, 3 | Speicher | Eine genullte Heap-Seite anfordern oder über ihre virtuelle Anfangsadresse freigeben. |
| 4 | Abgeben | Aktuelle Zeitscheibe beenden. |
| 5 | Warten | Bis zum Ende eines lebenden Threads im eigenen Prozess blockieren. Selbstbezug, freie Plätze und Zyklen werden abgelehnt. |
| 6 | Senden | Endpunktnummer und 64-Bit-Wert. Eins bedeutet Erfolg, null bedeutet voll oder nicht berechtigt. |
| 7 | Empfangen | Endpunktnummer. Bei Erfolg steht eins in `x0` und die Nachricht in `x1`. Bei leerem Kanal oder fehlendem Recht werden beide Register genullt. |

Ein [IPC-Kanal](ipc.rs) enthält bis zu 16 Nachrichten. Nur der Kernel legt einen Endpunkt im Prozessdatensatz ab. Eine erratene Nummer genügt nicht. Der Kernel prüft Endpunkt, Generation, Rolle und Besitzer. Eine kurze Sperre serialisiert Prüfung und Änderung. Der Widerruf leert die wartenden Werte. Der Kernel gibt die Seite erst nach Rückkehr aller Teilnehmer frei. Der [Mehrkerntest](tasks/parallel.rs) überträgt 1.024 Werte in Reihenfolge zwischen CPU 0 und CPU 1. Zwei weitere Prozesse und Nachfolger mit wiederverwendeter PID besitzen keine Berechtigung.

### Fortschritt unter hoher Auslastung

Wenn der Host eine virtuelle CPU vorübergehend anhält, kann der Timer beim Eintritt in EL0 schon abgelaufen sein. Der [Selbsttest](tasks/checks.rs) misst deshalb zweimal, ob **jeder einzelne Thread** seinen Zähler erhöht. Der vorangegangene vollständige Messpunkt bleibt während einer Nachmessung unverändert. Eine Messung dauert zwei bis höchstens 16 vollständige Runden. Die Zeitscheibe der einzelnen Threads bleibt gleich. Eine echte Blockade beendet die Prüfung mit `0x423` im Mehrkerntest oder `0x384` im Kapazitätstest.

Im [Mehrkerntest](tasks/parallel.rs) umfasst eine Runde 16 Zuteilungen je CPU. Der Monitor zeigt die tatsächliche Zahl der Zuteilungen und Timerunterbrechungen an. [verify.py](verify.py) prüft den Wertebereich, die Rundengrenzen und die Freigabe der Seiten. Der [Regressionstest](test_scheduler.py) prüft in temporären Testabbildern vorübergehend verpasste Zeitscheiben und einen dauerhaften Stillstand.

## Prüfungen und Grenzen

```sh
python3 verify.py
python3 verify.py --trace --stress 32
python3 -B linux/test_elf.py
python3 -B linux/test_memory.py
python3 -B linux/test_threads.py
python3 -B test_apps.py
python3 -B test_scheduler.py
python3 test_volume.py
python3 test_persistence.py
python3 intent_train.py
python3 intent_check.py
python3 llm/check.py --guest
python3 llm/check.py --shape-guest
python3 desktop.py --check
python3 test_system.py
python3 test_agent_plan.py --desktop
python3 test_agent_dialog.py --desktop
python3 -B test_fly.py
python3 -B test_fly_learning.py
python3 -B test_fly_storage.py
python3 -B test_fly_desktop.py
python3 -B test_flow.py
python3 -B test_flow_desktop.py
python3 -B test_flow_ui.py
python3 test_browser.py
python3 test_zunder.py
python3 test_zunder_tls.py
python3 test_javascript.py
python3 test_https.py
python3 test_vault.py --large
```

Ohne Optionen prüft [verify.py](verify.py) die ELF-Struktur, die Linkereingaben, Speichersegmente, Symbole, Registerroutinen und Stackgrenzen. Mit `--boot` folgen beide CPU-Modelle. `--trace` zeigt einen Start und die Monitordialoge. `--stress N` wiederholt Prozess-, Mehrkern-, Kanal- und Modelltests N-mal pro CPU-Modell. Das [Protokoll](Pruefprotokoll.txt) enthält den getesteten Stand und die freien Seiten nach den Läufen.

Der Kernel lädt noch keine externen Programme. Automatische Lastmigration, ein Modellwechsel im laufenden System und Treiber für physische Massenspeicher stehen aus. Die Tests zeigen die beschriebenen Schutzmechanismen im Emulator. Sie ersetzen keine unabhängige Sicherheitsprüfung.
