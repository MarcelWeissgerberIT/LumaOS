# LumaOS Desktop

[Deutsch](#deutsch) · [English](#english) · [macOS](macos/README.md)

## Deutsch

### Vom Einschalten bis zum Desktop

Diese experimentelle Version läuft auf einem Apple-Silicon-Mac als virtuelle Maschine. Die [Mac-App](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.9.9/LumaOS-0.9.9-Desktop-Mac.zip) enthält den fertigen ARM64-Kernel. Sie benötigt Python ab 3.9 und QEMU mit Cocoa und automatischer Skalierung auf dem Mac. Das Gastbild bleibt 1360 × 768 Pixel groß. Auf dem M5 Max füllte die Ersteinrichtung die gesamte 3472 × 2176 Pixel große Vollbildfläche. Je nach Bildschirmformat kann die Skalierung die Proportionen leicht verändern. Mit [Homebrew](https://brew.sh/) installiert `brew install python qemu` beide Programme. Die App ist lokal signiert und hat keine Apple-Notarisierung. macOS kann den Start blockieren. Für einen eigenen Build siehe [Mac-Starter](macos/README.md).

1. Entpacke die ZIP-Datei, lege die vollständige **LumaOS.app** in Programme und öffne sie. Beim ersten Start folgt LumaOS der erkannten Sprache. Die Oberfläche kannst du später unter **F3 → Sprache** umstellen.
2. Gib einen lokalen Namen mit 3 bis 20 Zeichen ein. Erlaubt sind A–Z, a–z, Ziffern, Bindestrich und Unterstrich. Mit Enter oder **Weiter** gelangst du zum Passwort.
3. Verwende ein eigenes Testpasswort mit mindestens 15 Zeichen und höchstens 96 UTF-8-Bytes. Bestätige es ein zweites Mal. **Es gibt keine Rücksetzfunktion.** Die grafische Eingabe verwendet deutsches QWERTZ, auch bei anderer Menüsprache. Sie unterstützt deutsche Umlaute, ß und Option+L für @. Eine allgemeine Unicode-Eingabe fehlt.
4. Zum Sperren klicke oben links auf das Schloss oder drücke **Strg+Umschalt+L**. Der Desktop sperrt sich nach fünf Minuten ohne Eingabe, sobald die Ereignisschleife die Frist prüft. Nach dem dritten Fehlversuch steigt die Wartezeit von einer auf bis zu 32 Sekunden. Nach erfolgreicher Anmeldung siehst du wieder deine offenen Fenster.
5. Optional kannst du die App auf dem **Ziel-Mac** unter **Systemeinstellungen → Allgemein → Anmeldeobjekte & Erweiterungen** zu den [Anmeldeobjekten](https://support.apple.com/de-de/guide/mac-help/mh15189/mac) hinzufügen. So startet der Vollbildmodus nach der macOS-Anmeldung ohne Terminalfenster. Zum Abschalten entferne den Eintrag wieder.

![Ersteinrichtung mit einem lokalen Konto](../Desktop/FirstRun.png)

### Daten und Grenzen

- Ein Konto pro verschlüsseltem LumaFS-Laufwerk. Beim nächsten Start fragt LumaOS nur das Passwort ab. Der Name erscheint beim Sperren einer laufenden Sitzung. Weitere Nutzer, Passwortwechsel und Kontowiederherstellung sind noch offen.
- Die App speichert das Laufwerk unter `~/Library/Application Support/LumaOS/LumaFS-0.6.img`. Ein Start aus dem Quellcode verwendet separat `Kernel/data/LumaFS-0.6.img`. Vor dem Umstieg die VM beenden und das vollständige bisherige Abbild sichern. Die App übernimmt keine anderen Datenträger automatisch.
- Bei alten Volumes bleibt die bisherige Passphrase gültig. Beim ersten grafischen Start ergänzt du nach erfolgreicher Prüfung einmal den Namen. Wenn sich eine frühere Passphrase nicht mit der grafischen Tastatur eingeben lässt, verwende für dieses Volume weiterhin `sh Start.command` im zugehörigen Kernel-Ordner. Auch bei einer neuen Einrichtung im Terminal legst du einen Namen und ein Passwort fest.
- Die Sperre stoppt die Übergabe von Tastatur- und Mausereignissen an den Desktop. Das Laufwerk bleibt geöffnet und die Sitzung bleibt im RAM. Die Sperre schützt weder vor Zugriff des Hosts noch vor einem anderen System mit Kontrolle über die VM. Sperre zusätzlich den Mac, wenn du ihn verlässt. Das System ist experimentell. Verwende ausschließlich Testdaten.
- Die App startet offline. Sie prüft Apples Hardwarevirtualisierung (HVF) mit vier virtuellen CPUs und GICv3. Falls das fehlschlägt, verwendet sie die Softwareemulation TCG mit GICv2. Bildschirm und KI rechnen auf der CPU. Es gibt keine Garantie für native Leistung. Der Starter verändert keine macOS-Dienste, Prozessprioritäten oder Startvolumes. Beim App-Wechsel oder bei Systemdialogen bleibt macOS sichtbar. Das separate [Apple-Startabbild](apple/RAM-System.md#deutsch) hat noch keinen Desktop.

## English

Install Python 3.9 or later and graphical QEMU on the Apple Silicon host. See [Finder launcher](macos/README.md). Extract the complete **LumaOS.app**, put it in Applications and double-click it. The launcher requests both Cocoa full screen and zoom-to-fit. The guest still renders at 1360 × 768. Scaling to a different display aspect ratio can affect proportions. Optionally add the app to [Login Items](https://support.apple.com/guide/mac-help/mh15189/mac) to open it after signing in to macOS. This preview is ad hoc signed and has no Apple notarization. macOS may block it.

Choose a local name (3–20 ASCII letters, digits, hyphens or underscores) and type a unique test password twice (at least 15 characters, at most 96 UTF-8 bytes). The graphical keyboard uses German QWERTZ with umlauts, ß and Option+L for @. Use **F3 → Language** to change the interface. New terminal installations also ask for a name and a password. For earlier disks, enter the existing passphrase first and add a name once in the graphical interface. Use the terminal for existing passphrases outside the graphical keyboard repertoire.

![Locked LumaOS session with a sample account](../Desktop/Lockscreen.png)

**Ctrl+Shift+L** and the lock button suspend desktop input. The desktop event loop also locks the session after five minutes of inactivity. Delays start at one second after three failed attempts and grow to 32 seconds. The disk stays open and the key stays in guest RAM. The host and QEMU must be trusted. Lock the Mac separately. There is one account per volume and no password reset. Use disposable test data.

The app keeps its image in `~/Library/Application Support/LumaOS/LumaFS-0.6.img`. A source checkout uses its own `Kernel/data/LumaFS-0.6.img`. Back up the entire image while the VM is off. The experimental [Apple boot image](apple/RAM-System.md#english) is a separate target with no desktop.

### Implementation and tests

The graphical launcher sends the 32-byte public salt and 16 bytes of fresh randomness through a private pipe. The guest [derives the key](account_kdf.rs) and authenticates [LumaFS](LumaFS.md). The encrypted metadata contains the account name and no additional password verifier. The terminal uses the same PBKDF2-HMAC-SHA256 parameters (600,000 iterations, 32-byte output) in the host launcher. The [screen lock](desktop/login.rs) checks the derived key against the mounted session key. An in-memory delay is not an offline protection.

The graphical launcher probes four CPUs on HVF with GICv3, then falls back to TCG with GICv2 if the probe fails. From a source build, use `python3 -B desktop.py --windowed` for a window or `--accel hvf` to require acceleration. The guest uses four vCPUs and normally 12 GiB of virtual RAM. The app does not change host scheduling, startup security or the boot volume. Host UI can appear while switching apps or handling alerts.

After building in `Kernel/`, run these offline checks. The account test uses disposable volumes and a separate build with a two-second idle timeout. The acceleration test times a guest self-test without disk, login or graphics assets. It does not measure native Air performance.

```sh
python3 -B test_account.py
python3 -B test_account_kdf.py --accel tcg
python3 -B test_accel.py --runs 5
# Apple Silicon with working HVF
python3 -B test_account_kdf.py --accel hvf
sh macos/build.sh
python3 -B macos/test_bundle.py
```

The bundle test exercises the signed executable in a temporary home. It verifies the full-screen launch arguments and substitutes a headless display for the test. A separate visible test of the app executable on an M5 Max with QEMU 11.2.0 confirmed that the setup surface filled a 3472 × 2176 Cocoa window. Finder launch from a downloaded package, sleep and wake, the physical Air keyboard and the [M4 cold boot](apple/Hardwaretests-0.9.9.md#english) still require device tests.

### Development Mac timings

Apple M5 Max, QEMU 11.2.0, four vCPUs. Medians from nine interleaved runs per backend with `python3 -B test_accel.py --require-hvf --runs 9`. The timer starts before backend selection and stops when the headless desktop reports ready. The small LumaLM self-test is a separate guest measurement. These runs exclude wallpaper decoding, disk access, user input and password derivation.

| Backend | Desktop ready | LumaLM self-test |
| --- | ---: | ---: |
| TCG with GICv2 | 532.7 ms | 2,375.0 µs |
| TCG with GICv3 | 524.9 ms | 2,469.0 µs |
| HVF with GICv3 | 433.0 ms | 133.9 µs |

The MacBook Air M4 has not been measured. These figures do not predict large-model throughput or interactive frame rates.
