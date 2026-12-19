# Codex unter LumaOS 0.9.4

Die interaktive Oberfläche stammt aus der unveränderten Codex CLI 0.179.0 für Linux ARM64. Sie läuft als EL0-Prozess im virtuellen ARM64-Gast. Den Bildschirm und die Tastatur verbindet der [Starter](../codex.py) mit dem [Terminaltreiber](tty.rs) des Rust-Kernels. Der Starter führt keine Codex-Kopie auf dem Entwicklungsrechner aus.

**Experimenteller Stand.** Verwende für Tests ein eigenes Laufwerk und unkritische Dateien. Das System und die selbst entwickelte LumaFS-Verschlüsselung haben noch keine unabhängige Sicherheitsprüfung. Die integrierte Prüfung verwendet ein Wegwerfvolume und eine künstliche Zeichenfolge. Sie bestätigt keinen kostenpflichtigen Modellaufruf.

## Erster Start

Alle Befehle im Verzeichnis `Kernel` ausführen. Die reguläre VM vorher beenden. Für eine vorhandene 0.9.2- oder 0.9.3-Installation der geprüften Version genügt für Codex ein neuer Kernel. `lsh` wird gesondert installiert. Eine Neuinstallation kann ein 256-MiB-Abbild auf 512 MiB vergrößern. Vorher das ganze Laufwerk sichern. Siehe [Installation und Prüfsumme](README.md#dauerhaft-installieren).

```sh
sh build.sh
python3 -B launch.py --install-app build/linux/lsh
python3 -B linux/fetch_codex.py
python3 -B launch.py --install-app build/linux/codex
```

Für die lokale Shell genügen die ersten beiden Schritte. Wenn du sie nach einem Build mit verändertem Fingerabdruck aktualisierst, zuerst `python3 -B launch.py --remove-app lsh` ausführen. Jeder folgende Aufruf startet eine neue VM und entsperrt dasselbe LumaFS. Die Prüfung des rund 309 MB großen Programms kann einige Sekunden dauern. Für die Eingabe wird ein interaktives POSIX-Terminal benötigt.

## Anmelden

Wähle einen der beiden Wege aus der [OpenAI-Anleitung](https://developers.openai.com/codex/auth/).

| Befehl | Wirkung |
|---|---|
| `python3 -B codex.py device --online` | Startet `codex login --device-auth`. Öffne die von Codex angezeigte OpenAI-Adresse selbst im Browser und bestätige den Code nur für deine eigene Sitzung. Halte den Code geheim. |
| `python3 -B codex.py login` | Liest einen API-Schlüssel verdeckt und gibt ihn über eine anonyme Pipe an `codex login --with-api-key` im Gast. Dieser Schritt bleibt offline. Erst eine Dienstanfrage prüft die Gültigkeit. |
| `python3 -B codex.py status` | Führt `codex login status` aus. Die lokale Anzeige unterdrückt die von Codex sonst ausgegebenen Schlüsselfragmente. Ein lokaler Eintrag sagt nichts über die aktuelle Gültigkeit beim Dienst aus. |
| `python3 -B codex.py logout` | Führt `codex logout` offline aus und entfernt den aktiven lokalen Eintrag bei Erfolg. Widerruf beim Anbieter ist ein separater Vorgang. |

Der Kernel vergleicht Startbefehl, Länge und SHA-256 des geladenen ELF vor der ersten Schlüsselanforderung. Nur der festgelegte Build erhält die Sitzung. `launch.py --run-app` und der gewöhnliche App-Monitor bleiben getrennt. Es werden keine Host-Umgebungsvariablen oder Zugangsdaten aus dem Host-Home in die App importiert.

Das [Sitzungsmodul](session.rs) legt die Anmeldedatei nur im privaten Gast-RAM an. Eine geänderte Identität von höchstens 32.752 Bytes übernimmt es nach erfolgreichem Abschluss in den [verschlüsselten Metadatenbereich](../LumaFS.md#codex-anmeldung). Die lokale Codex-Datenbank, Einstellungen und der Verlauf werden beim Beenden verworfen. Ein Abbruch kann die letzte erfolgreiche Anmeldung bestehen lassen. Der Entwicklungsrechner und QEMU gehören zur Vertrauensgrenze und verarbeiten Eingaben im RAM.

## Eine Frage stellen

```sh
python3 -B codex.py ask --online
python3 -B codex.py ask --online --share README.md
python3 -B codex.py edit --online --share README.md --write Notizen.txt
```

Gib die Frage oder den Änderungswunsch erst an der Eingabeaufforderung ein. Zum Beispiel „Fasse die Installationsschritte aus README.md in drei Sätzen in Notizen.txt zusammen.“ Die Anfrage geht als UTF-8 über die serielle Eingabe an die originale CLI. Alle hier gewählten Dateien stehen mit einfachem Namen und vollständigem Inhalt in der Anfrage. Es wird kein Ordner durchsucht. Mit den eingefügten Dateiinhalten und Steuerinformationen darf die Anfrage höchstens 256 KiB umfassen. Für die Antwort sind 64 KiB reserviert. Dieser Weg unterstützt einzelne Fragen ohne Gesprächsverlauf.

Der [Starter](../codex.py) verwendet im Gast [`codex exec`](https://developers.openai.com/codex/noninteractive/) mit `--ephemeral --skip-git-repo-check --ignore-user-config -s read-only -o /tmp/answer -`. Die CLI erhält keinen beschreibbaren Projektordner. Der Kernel verwirft die normalen Ausgabekanäle und liefert die letzte Nachricht aus der privaten Antwortdatei bei erfolgreichem Ende. Die [Rückgabe](../codex_results.py) prüft Länge, Reihenfolge und Kanal. `ask` zeigt Text mit gefilterten Steuerzeichen. `edit` akzeptiert ausschließlich ein JSON-Objekt mit einer Liste von Dateinummern und vollständigen Ersatztexten. Das Modell kann diese Vorgabe verfehlen. Ein ungültiger Vorschlag führt zu einem Abbruch ohne Übernahme.

**Kosten und Datenschutz** · Jede Online-Anfrage kann Kontingent verbrauchen oder Kosten verursachen. Dateien können Anweisungen enthalten, die eine Modellantwort beeinflussen. Kontrolliere die Auswahl vor dem Start und jeden Änderungsvorschlag danach.

## Offline-Shell

```sh
python3 -B codex.py shell --share README.md --write Notizen.txt
```

Die [Shell](shell/main.rs) ist ein eigenständig gebautes ARM64-Programm im Gast. Sie lädt weder die Codex-Identität noch einen Netzwerkadapter. Jede Sitzung startet in `/project`. Zum Ausprobieren mit einer vorhandenen Datei eignen sich diese Zeilen.

```text
pwd
ls
cat Notizen.txt
append Notizen.txt Neuer Eintrag
echo Noch eine Zeile >> Notizen.txt
cat Notizen.txt
exit
```

`help` zeigt die Befehle. `write NAME TEXT` oder `echo TEXT > NAME` ersetzen den Text. `append` und `>>` ergänzen eine Zeile. Die Shell unterstützt einfache Dateinamen und maximal 1.024 Bytes pro Eingabe. Sie hat keine Pipelines, Skripte oder externen Unterprogramme. Die interaktive Codex-CLI startet sie nicht selbst. Strg+] bricht ab und verwirft die Änderungen.

## Projektänderungen prüfen

`--share` öffnet eine schreibgeschützte Kopie. Nur `shell` und `edit` erlauben zusätzlich `--write` für einzelne vorhandene Dateien. Die Shell darf ausschließlich diese Kopien im Gast ändern. Bei `edit` wählt das Modell nur unter den vorher festgelegten Indizes. Es darf keine Pfade, Programme oder Befehle zur Ausführung zurückgeben. Die [Übernahme](../codex_changes.py) erfolgt auf dem Entwicklungsrechner nach dem Ende der VM.

1. Vergleiche die entfernten Zeilen (`-`) mit den vorgeschlagenen (`+`). Unsichtbare Zeichen und Unicode erscheinen als Escape-Sequenzen.
2. Tippe pro Datei `ja` zur Übernahme. Enter lehnt sie ab. `abbrechen` verwirft alle bisherigen Zusagen dieser Sitzung.
3. Der Starter prüft vor dem Schreiben unter anderem den Ordner, die Dateikennung, die Rechte und den ursprünglichen Inhalt. Bei einem Konflikt vor dem ersten Ersetzen bleibt das Projekt unverändert.

Der Starter ersetzt jede bestätigte Datei einzeln im selben Verzeichnis. Bei einem späteren E/A-Fehler können schon ersetzte Dateien erhalten bleiben. Eigentümer, Gruppe und Unix-Modus werden geprüft. Besondere ACLs und erweiterte Attribute werden nicht zuverlässig erhalten. Nutze einfache eigene Textdateien ohne solche Metadaten in einem vertrauenswürdigen Verzeichnis. Die letzte Prüfung und das Ersetzen sind zwei getrennte Operationen. Vermeide gleichzeitige Bearbeitung und gemeinsam beschreibbare Verzeichnisse.

## Interaktives Terminal

```sh
python3 -B codex.py start --share README.md
python3 -B codex.py start --online --share README.md --share kernel.rs
```

Die erste Variante erlaubt lokale Bedienung ohne Netzwerk. Mit `@README` eine Datei suchen, mit Esc die Auswahl schließen, mit `/status` den Sitzungsstatus anzeigen und mit `/exit` regulär beenden. Strg+] bricht die VM ab. Die Fenstergröße wird beim Start übernommen. Die Kernelgrenze liegt bei 15 Minuten oder fünf Millionen Systemaufrufen.

Im interaktiven Terminal ohne `--share` ist `/project` leer. Jede Freigabe übergibt eine schreibgeschützte Momentaufnahme einer UTF-8-Textdatei mit ihrem einfachen Namen. Es gibt keine automatische Ordnersuche und kein Zurückschreiben. Maximal 32 Texte zu je 64 KiB sind erlaubt. Die [Dateiauswahl](../codex_project.py) sperrt unter anderem versteckte Pfade, Links, doppelte Namen, Geräte und typische Geheimnisdateien. Der Textfilter erkennt nur bekannte Muster. Prüfe Inhalte vor dem Freigeben. Der Starter entfernt seine private temporäre Kopie nach dem Laden. Ein Prozessabsturz kann temporäre Dateien hinterlassen.

**Mit `--online` können Eingaben, Anmeldedaten und Inhalte freigegebener Dateien an OpenAI gehen.** Die Original-CLI bestimmt die konkreten Dienstanfragen. Der Kernel anonymisiert den Inhalt dieser TLS-Verbindung nicht. Gib keine vertraulichen Projektdateien frei. In der interaktiven Codex-Sitzung bleiben Projektdateien schreibgeschützt. Für eine vorgesehene Änderung nutze `edit` oder die separate `shell`.

**Hinweis beim Start** · Mit F2 zeigt Codex die Warnung zur fehlenden Linux-Anwendung `bubblewrap` im Suchpfad. Diese Warnung bleibt sichtbar. LumaOS isoliert den Prozess über eigene Seitentabellen, private Dateiknoten und den eingeschränkten Systemaufrufumfang. Eine Linux-Sandbox für Kindprozesse ist nicht verfügbar. Dieses Profil kann keine externen Befehle starten.

## Was der Kernel bereitstellt

- [Terminal](tty.rs) mit serieller Ein- und Ausgabe, Roh- und Zeilenmodus, `/dev/tty`, Fenstergröße, `termios`, `ppoll` und `epoll`. Die [Hostansicht](../codex_terminal.py) filtert Steuersequenzen, beantwortet ausgewählte Geräteabfragen lokal und sperrt unter anderem OSC-Zwischenablagebefehle.
- [Threads](abi.rs) mit maximal 64 Kontexten auf CPU 0, Zeitquantum, Futex-Fristen, Timer und Leerlauf über WFI. [Speicher](runtime.rs) mit bis zu 448 MiB für Mappings, Wiederverwendung freier Bereiche und getrennten, nicht ausführbaren Seiten für SQLite. Nach dem Kopieren der ELF-Segmente wird ein Teil des Ladepuffers als privater, vor Verwendung gelöschter Speicher genutzt.
- [Privates Dateisystem](home.rs) mit 53 gleichzeitig offenen Dateien im Sitzungsprofil. Acht Bereiche mit je 4 MiB dienen Datenbanken, Journalen und bereits entlinkten Arbeitsdateien. Bis zu acht getrennte `-shm`-Dateien zu je 64 KiB dürfen als gemeinsam genutzte Seiten innerhalb desselben Prozesses eingeblendet werden. SQLite selbst gehört zum Originalprogramm.
- [Netzwerk](internet.rs) nur mit `--online`. Der Gast bekommt eine VirtIO-Schnittstelle über QEMU. Die isolierte App kann genau einen aktiven TCP-Strom auf Port 443 zu `auth.openai.com`, `api.openai.com` oder `chatgpt.com` nutzen. Die lokalen Adressen in `/etc/hosts` sind symbolische Ziele. Der [Gasttreiber](../net/wire.rs) löst die zugeordneten Namen auf und prüft vor der Weitergabe des ersten TLS-Records den Servernamen und das Angebot von TLS 1.3. Die TLS-Sitzung und Zertifikatsprüfung übernimmt die originale CLI. Der Starter stellt öffentliche System-Vertrauensanker und die Uhrzeit bereit. Das Profil bietet weder beliebigen Internetzugang noch eine vollständige Linux-Netzwerkschnittstelle. Zusätzliche Domains oder parallele Verbindungen können fehlschlagen.

Der eigene Kernel und die Treiber verwenden keine externen Zielbibliotheken. Codex ist eine separat geladene Anwendung mit eigenen eingebetteten Abhängigkeiten. QEMU und die Python-Standardbibliothek bleiben Werkzeuge auf dem Host. Der getrennte Apple-Startkern bietet diese Sitzung bisher nicht.

## Prüfen

```sh
python3 -B linux/test_terminal.py
python3 -B linux/test_project.py
python3 -B linux/test_bridge.py
python3 -B linux/test_changes.py
python3 -B linux/test_results.py
python3 -B linux/test_uart.py
python3 -B test_shell.py
python3 -B test_session.py
```

Die ersten sechs Tests brauchen keine VM. `test_shell.py` prüft die Shell über ein echtes Pseudoterminal und temporäre Dateien. Der letzte installiert die geprüfte Originaldatei auf einem temporären Laufwerk und bleibt offline. Er verändert zusätzlich eine Kopie des ELF um genau ein Byte und prüft, dass der Kernel die Anmeldung dafür vor der Schlüsselabfrage verweigert.

`python3 -B test_answers.py` verwendet die gleiche originale CLI, einen künstlichen Schlüssel und zwei zufällige Antworten. Der Test baut einen separaten Kernel in einem temporären Verzeichnis. Nur dort zeigt das API-Ziel auf `model.luma.invalid` und einen zufälligen Port der lokalen Testgegenstelle. Die temporäre Sitzung setzt dafür `-c openai_base_url=…` anstelle von `--ignore-user-config`. Die CLI prüft das temporäre Zertifikat. Der Server prüft den Anfragetext und die Anmeldung mit dem Testwert und liefert Ereignisse über TLS 1.3. Als externe Testwerkzeuge werden dafür wie beim [HTTPS-Test](../test_https.py) Node und OpenSSL auf dem Entwicklungsrechner gebraucht. Der reguläre Kernel und das persönliche LumaFS bleiben unverändert.

Optional startet `python3 -B test_session.py --device-check` eine echte Geräteanfrage ohne Projektdateien, bestätigt den Empfang der OpenAI-Anmeldeadresse und bricht vor einer Kontofreigabe ab. Die Testausgabe enthält weder Gerätecode noch Terminalmitschnitt. Die [Prüfergebnisse](Pruefprotokoll-0.9.4.txt) beschreiben den erreichten Stand.

Nach eigener Anmeldung kann `python3 -B test_live.py --online` eine zufällige Rechenaufgabe stellen. Nur eine exakt passende Antwort ergibt `LIVE PASS`. Es werden keine Projektdateien freigegeben. Ohne `--online` überspringt der Test den Modellaufruf. Weder der lokale Status noch die Anzeige eines Gerätecodes bestätigen den erfolgreichen Zugriff auf ein Modell.
