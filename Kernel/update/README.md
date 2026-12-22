# Luma Update · 0.10.5

[Deutsch](#deutsch) · [English](#english) · [Publisher](#publisher) · [Tests](#tests)

## Deutsch

### Wechsel zu 0.10.5

In der **Mac-App 0.10.2, 0.10.3 oder 0.10.4** erhältst du [Zunders neue Funktionen](../Browser.md) über den signierten Gastkernel. Die vorhandene virtuelle Netzwerkkarte und die Stammzertifikate der App bleiben verfügbar. 0.10.0 und 0.10.1 können den Kernel installieren, benötigen aber für das Gastnetz die vollständige App. Sichere vor dem Wechsel den ganzen Datenordner. Der Starter führt eine ausstehende Wiederherstellung vor dem Wechsel zu seinem eingebetteten Kernel aus. Der manuelle App-Tausch durchläuft keinen Kernel-Probestart.

### Einmalig von 0.9.9 wechseln

Sichere bei beendeter VM den gesamten Ordner `~/Library/Application Support/LumaOS/`. Entpacke die [Desktop-App 0.10.5](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.10.5/LumaOS-0.10.5-Desktop-Mac.zip) und ersetze die bisherige App. Das Benutzerlaufwerk bleibt separat. Der 0.9.9-Starter kennt das neue Updateformat noch nicht. Die [Voraussetzungen für den Mac](../macos/README.md#deutsch) gelten weiterhin. Die App hat eine lokale Ad-hoc-Signatur und keine Apple-Notarisierung.

Unter **F3 → Updates** findest du die letzte Prüfung. Wähle **Beim Beenden nach Updates suchen**. Beim regulären Beenden fragt der Mac einen signierten Vorschaukatalog auf GitHub ab. Das Ergebnis erscheint beim nächsten Start. Wenn ein neuer Gastkernel verfügbar ist, wähle **Update für den nächsten Start vorbereiten**. Beim Beenden folgt der Download. Eine aktivierte Prüfung allein erlaubt keine Installation. Ohne Auftrag bleibt der Dienst offline.

![Updates auf dem Desktop](../../Desktop/Updates-0.10.png)

Der Dienst aktualisiert das komplette ARM64-Gastabbild einschließlich eingebetteter Apps und Übersetzungen. Der Mac-Starter, externe Modelle und das experimentelle [Air-Startabbild](../apple/Hardwaretests-0.9.9.md#deutsch) haben eigene Lebenszyklen. Die ZIP-Datei kann der Dienst prüfen. Er ersetzt keine Mac-App und verändert keine Starteinstellungen.

### Im Terminal auf dem Mac

Bei beendeter VM lassen sich die Schritte unmittelbar ausführen. Die folgenden Befehle setzen eine Installation in Programme voraus. Der erste zeigt den lokalen Stand. Der zweite ruft den Katalog ab. Der dritte benötigt ein verfügbares Update.

```sh
LUMA=/Applications/LumaOS.app/Contents/MacOS/LumaOS
"$LUMA" --update status
"$LUMA" --update check
"$LUMA" --update prepare
```

Mit `--update auto-on` prüft der Starter höchstens einmal innerhalb von 24 Stunden beim regulären Beenden. `--update auto-off` schaltet die automatische Prüfung aus. Ein manueller Auftrag ist unabhängig davon möglich. Der Starter kontaktiert nur für solche Abrufe GitHub und dessen HTTPS-Downloadziele. Dabei sind IP-Adresse und angeforderte Dateien sichtbar. Es werden keine Projektdateien, Seriennummern oder Kontodaten übertragen.

Für einen **Offline-Import** lade das ARM64-ELF und die dazugehörige Datei mit Endung `.elf.luma` auf einem anderen Gerät. Verwende die beiden Dateien wie unten gezeigt. `verify` kontrolliert Signatur, Ziel, Zeitfenster und Inhalt. `install` verlangt zusätzlich eine neuere Releasefolge und merkt den Probestart vor. Die eigene oder eine ältere Version lässt sich dadurch nicht über die aktive Version installieren.

```sh
"$LUMA" --update verify "$CATALOG" "$KERNEL"
"$LUMA" --update install "$CATALOG" "$KERNEL"
"$LUMA" --update verify-app "$ZIP_CATALOG" "$ZIP"
```

### Was bei einem Fehler passiert

1. Während die VM beendet ist, speichert der Starter den geprüften Kernel neben dem bisherigen Stand. Versionsfolge, bestätigter Kernel und Stand des Probestarts stehen im lokalen Journal `Updates/state`.
2. Der Starter hält die Laufwerkssperre und erstellt `Updates/trial.img` aus dem verschlüsselten Laufwerk. Plane Platz für eine vollständige Kopie ein. Die bisherige Datei bleibt bis zur Bestätigung unverändert. Ein sauberes Schließen während der Anmeldung verschiebt den Versuch.
3. Der Kandidat muss das Laufwerk entsperren, den Desktop mit beiden Eingabegeräten einrichten und den ersten Frame zeichnen. Bis zur Bestätigung des Starters nimmt der Desktop keine Eingaben für die Sitzung an. Bei einem Fehler vor der Bestätigung startet der vorige Kernel mit dem ursprünglichen Laufwerk. Nach einem Prozessabbruch übernimmt der nächste Start die Wiederherstellung.
4. Bei Erfolg bleibt das frühere Laufwerk als `Updates/before-<Folge>.img` erhalten. Nach der Bestätigung können neue Daten entstanden sein. Ein späterer Fehler führt deshalb zu keinem automatischen Zurücksetzen auf eine alte Datenkopie. Unklare Dateizustände oder ein beschädigtes Journal stoppen den Start. Bewahre dann den vollständigen Ordner für die Wiederherstellung auf.

Die Freigabe ist experimentell. Ein Download aus derselben Quelle wie der Schlüssel beweist dessen Herkunft nicht. Prüfe den Fingerabdruck über einen unabhängigen vertrauenswürdigen Weg. Die Implementierung ist nicht unabhängig auditiert. Sie schützt nicht vor einem kompromittierten Host, dem Austausch des gesamten lokalen Zustands oder einem gestohlenen Signaturschlüssel. Nutze Testdaten.

## English

The **0.10.2, 0.10.3 or 0.10.4 Mac app** can install the signed 0.10.5 guest kernel with [Zunder](../Browser.md) and keep using its existing network adapter and trust anchors. Versions 0.10.0 and 0.10.1 can install the kernel but need the full app for networking. The new launcher recovers interrupted trials before adopting its bundled guest. An explicit app replacement skips the kernel trial.

Install the [Mac launcher](../macos/README.md#english) once. Quit the VM and back up the entire LumaOS folder in Application Support before replacing 0.9.9. Open **System → Updates** to request a GitHub preview check on quit. The next launch shows the result. Select preparation separately to fetch a verified kernel for a trial on the following launch. The default is offline. The guest has no network access through this facility. The GitHub host sees the IP address and requested resources.

Use the Mac executable with `--update status`, `check`, `prepare`, `auto-on` or `auto-off` while the VM is closed. Automatic checking is opt-in and runs at most once per 24 hours on clean exit. For offline use, invoke `--update verify CATALOG KERNEL` or `--update install CATALOG KERNEL`. Check the Mac archive with `--update verify-app CATALOG ZIP`. Only a newer compatible ARM64 guest image is eligible to replace the running guest. The app, external models and native Air target are outside the installation path.

The independent launcher keeps the old kernel and encrypted disk available throughout a trial. It verifies the signature and file again, boots a private disk copy and waits for unlock, input initialization and the first desktop frame. A clean user cancellation defers the trial. A failed trial automatically returns to the previous pair. Restarting after an interruption replays the journal. Only after durable publication can the new desktop accept input. The original disk is retained under `Updates/before-<sequence>.img`. Keep enough free space for a full disk copy. Later failures never silently discard confirmed session data. Ambiguous filesystem states stop recovery.

## Publisher

The launcher pins [preview.pub](preview.pub). Its SHA-256 fingerprint is `7465f602789a813f94364a319fc0a2b199fcf406d6f53a4c4448c67ff08b5e2f`. Authenticate the key independently before trusting the first build. Keep the signer separate from the download server. The first release uses a single preview key. Revocation or replacement requires distributing a new trusted launcher. There is no independent security audit or protection against a compromised host, restored local history or a stolen key.

The [192-byte catalog](manifest.rs) binds a format identifier, preview channel, target ID, numeric version, sequence, validity interval, byte count and SHA-512 digest. The final 64 bytes are a detached [Ed25519 signature](https://www.rfc-editor.org/rfc/rfc8032.html#section-5.1) over the preceding 128 bytes. New downloads require a reliable host clock. A confirmed release remains bootable after expiry. Each successful observation raises a high-water mark independent of disk recovery. Every newly staged image is checked again for expiry before trial. The publisher and verification logic use Rust with no external crates. Online transfer uses the Mac system HTTPS client `/usr/bin/curl` with configuration disabled and bounded output. The existing Python launcher bridges the fixed guest messages and QEMU arguments.

Build from `Kernel/` using a host compiler with Rust 1.89 or newer. A new project can generate its own key pair with `LumaPublish keygen PRIVATE PUBLIC`. Only generate a key once. Place the 0600 seed in a private 0700 directory outside any repository. All commands below require new output paths. For a new release, use a unique increasing sequence and a matching new version. Set CREATED and EXPIRES to Unix seconds.

```sh
rustc --edition=2021 -Dwarnings -O update/publish.rs -o build/LumaPublish
build/LumaPublish sign "$PRIVATE" desktop-arm64 "$VERSION" "$SEQUENCE" "$CREATED" "$EXPIRES" build/kernel.elf build/next.luma
build/LumaPublish verify update/preview.pub desktop-arm64 build/kernel.elf build/next.luma
```

After verification publish the signed catalog at [update/preview.luma](preview.luma) on main and the guest artifact as `LumaOS-<version>-Desktop-arm64.elf` under tag `v<version>`. Publish the same catalog beside the ELF for offline users. Use the separate target `mac-app-arm64` for the ZIP catalog. Never distribute a private seed. Published launchers are built with `LUMA_SIGNED_BUILD=1 sh macos/build.sh`, embedding the baseline catalog and authenticating the built-in rescue image at startup. Local source builds may run their own rebuilt guest without a release key.

## Tests

```sh
rustc --edition=2021 -Dwarnings -O --test update/publish.rs -o build/publish-tests
build/publish-tests
rustc --edition=2021 -Dwarnings -O --test macos/main.rs -o build/update-tests
build/update-tests
python3 -B test_update_ui.py
python3 -B test_aspect.py
python3 -B macos/test_bundle.py
python3 -B macos/test_update.py
```

The final two tests require a built Mac app. The lifecycle test also needs `build/LumaPublish`. It recompiles only a private app copy with a temporary authority, gives each test image a distinct boot banner and simulates a failed QEMU launch. The store tests stop at journal and rename boundaries and reopen temporary directories. No physical power loss or hardware boot is implied.
