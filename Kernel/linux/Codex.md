# Codex unter LumaOS 0.9.3

Die interaktive Oberfläche stammt aus der unveränderten Codex CLI 0.179.0 für Linux ARM64. Sie läuft als EL0-Prozess im virtuellen ARM64-Gast. Den Bildschirm und die Tastatur verbindet der [Starter](../codex.py) mit dem [Terminaltreiber](tty.rs) des Rust-Kernels. Der Starter führt keine Codex-Kopie auf dem Entwicklungsrechner aus.

**Experimenteller Stand.** Verwende für Tests ein eigenes Laufwerk und unkritische Dateien. Das System und die selbst entwickelte LumaFS-Verschlüsselung haben noch keine unabhängige Sicherheitsprüfung. Die integrierte Prüfung verwendet ein Wegwerfvolume und eine künstliche Zeichenfolge. Sie bestätigt keinen kostenpflichtigen Modellaufruf.

## Erster Start

Alle Befehle im Verzeichnis `Kernel` ausführen. Die reguläre VM vorher beenden. Für eine vorhandene 0.9.2-Installation der geprüften Version genügt ein neuer Kernel. Eine Neuinstallation kann ein 256-MiB-Abbild auf 512 MiB vergrößern. Vorher das ganze Laufwerk sichern. Siehe [Installation und Prüfsumme](README.md#dauerhaft-installieren).

```sh
sh build.sh
python3 -B linux/fetch_codex.py
python3 -B launch.py --install-app build/linux/codex
```

Jeder folgende Aufruf startet eine neue VM und entsperrt dasselbe LumaFS. Die Prüfung des rund 309 MB großen Programms kann einige Sekunden dauern. Für die Eingabe wird ein interaktives POSIX-Terminal benötigt.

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

## Mit einem Projekt arbeiten

```sh
python3 -B codex.py start --share README.md
python3 -B codex.py start --online --share README.md --share kernel.rs
```

Die erste Variante erlaubt lokale Bedienung ohne Netzwerk. Mit `@README` eine Datei suchen, mit Esc die Auswahl schließen, mit `/status` den Sitzungsstatus anzeigen und mit `/exit` regulär beenden. Strg+] bricht die VM ab. Die Fenstergröße wird beim Start übernommen. Die Kernelgrenze liegt bei 15 Minuten oder fünf Millionen Systemaufrufen.

Ohne `--share` ist `/project` leer. Jede Freigabe übergibt eine schreibgeschützte Momentaufnahme einer UTF-8-Textdatei mit ihrem einfachen Namen. Es gibt keine automatische Ordnersuche und kein Zurückschreiben. Maximal 32 Texte zu je 64 KiB sind erlaubt. Die [Dateiauswahl](../codex_project.py) sperrt unter anderem versteckte Pfade, Links, doppelte Namen, Geräte und typische Geheimnisdateien. Der Textfilter erkennt nur bekannte Muster. Prüfe Inhalte vor dem Freigeben. Der Starter entfernt seine private temporäre Kopie nach dem Laden. Ein Prozessabsturz kann temporäre Dateien hinterlassen.

**Mit `--online` können Eingaben, Anmeldedaten und Inhalte freigegebener Dateien an OpenAI gehen.** Die Original-CLI bestimmt die konkreten Dienstanfragen. Der Kernel anonymisiert den Inhalt dieser TLS-Verbindung nicht. Gib keine vertraulichen Projektdateien frei. Es gibt keine Shell, keine Ausführung von Build-Werkzeugen und keinen Schreibzugriff auf das Hostprojekt.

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
python3 -B test_session.py
```

Die ersten drei Tests brauchen keine VM. Der letzte installiert die geprüfte Originaldatei auf einem temporären Laufwerk und bleibt offline. Er verändert zusätzlich eine Kopie des ELF um genau ein Byte und prüft, dass der Kernel die Anmeldung dafür vor der Schlüsselabfrage verweigert.

Optional startet `python3 -B test_session.py --device-check` eine echte Geräteanfrage ohne Projektdateien, bestätigt den Empfang der OpenAI-Anmeldeadresse und bricht vor einer Kontofreigabe ab. Die Testausgabe enthält weder Gerätecode noch Terminalmitschnitt. Die [Prüfergebnisse](Pruefprotokoll-0.9.3.txt) beschreiben den erreichten Stand.
