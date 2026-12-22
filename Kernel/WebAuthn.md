# WebAuthn in Zunder 0.10.8

[English](#english) · [Browser](Browser.md) · [JavaScript-Beispiel](JavaScript.md#webauthn-aus-javascript) · [OAuth](OAuth.md)

Eine kompatible HTTPS-App kann einen Passkey auf dem verschlüsselten LumaOS-Laufwerk anlegen. Beim nächsten Besuch kann Zunder den Schlüssel auch ohne vorherige Eingabe eines Benutzernamens finden. Der [Software-Authentifikator](browser/authenticator.rs) läuft im Rust-Kernel. „Atelier“ ist eine lokale Test-App. **Anmeldungen mit echten Google- und GitHub-Konten sind offen.**

## Ausprobieren

1. Starte den Desktop mit verschlüsseltem LumaFS. Öffne Zunder mit **F9**, aktiviere das Internet und lade die HTTPS-Adresse einer kompatiblen Test-App. Nutze ein Wegwerfkonto mit einem zweiten Anmeldeweg.
2. Aktiviere die Skripte für diese Seite mit **F7**. Manche Apps fragen zuerst per GET die Optionen vom Server ab. Prüfe das Ziel und bestätige diesen Abruf separat.
3. Der WebAuthn-Dialog zeigt dir die Website und den Zweck der Anfrage. Prüfe Host und Port. **Leertaste** oder die grüne Schaltfläche bestätigt. **Esc** bricht ab.
4. Bei deinem ersten Passkey richtest du im LumaOS-Dialog eine eigene PIN aus 6 bis 12 Ziffern ein. Gib sie zweimal ein und bestätige jeweils mit **Enter**. Dieselbe lokale PIN schützt weitere Passkeys auf diesem Laufwerk. Gib sie nie in ein Webformular ein. Der Dialog ist an der vollständigen Herkunft und am LumaOS-Logo über dem Hintergrundbild zu erkennen.
5. Prüfe die öffentliche Antwort vor dem [Fetch-POST](JavaScript.md#daten-mit-post-senden). Gehe mit den Pfeiltasten durch die Vorschau. Auf der letzten Seite erlaubt **Enter** den Versand.
6. Zum Abmelden nutze die Funktion der Website. **Strg+K** löscht die lokalen Sitzungscookies. Den Schlüssel widerrufst du beim Dienst. Der lokale Speicher hat noch keine Verwaltung zum Löschen oder Ändern der PIN.

![Systemdialog für den Passkey der lokalen Testseite im ARM64-Gast](../Desktop/Zunder-0.10.8.png)

## Was die Freigabe bestätigt

Der [Browserdienst](browser/credentials.rs) bindet jede Anfrage an ein geladenes HTTPS-Dokument im aktiven Tab. Er vergleicht die angezeigte Herkunft mit der im Kernel hinterlegten Adresse und hält die Anfragedaten während der Freigabe im Kernel. Die Freigabe gilt einmalig für höchstens 90 Sekunden. Eine kürzere Frist der Website gilt auch im PIN-Dialog.

| Anforderung bei der Registrierung | Verhalten |
| --- | --- |
| `residentKey: "required"` oder `"preferred"` | Auffindbarer Passkey mit PIN. Ohne `residentKey` wirkt auch `requireResidentKey: true`. Pro exaktem Host ist ein auffindbarer Passkey möglich. Ein zweiter ersetzt ihn nicht. |
| Nur `userVerification: "required"` | PIN-geschützter Schlüssel. Bei der Anmeldung muss die Website seine Kennung liefern. |
| Keine dieser Anforderungen | Nicht auffindbarer Schlüssel wie in 0.10.7. Die Geste bestätigt die Anwesenheit (UP). Ein solcher Schlüssel erfüllt keine spätere Pflicht zur Benutzerverifikation (UV). |

Bei der Anmeldung wählt ein leeres oder fehlendes `allowCredentials` den auffindbaren Passkey. Eine vorgegebene Kennung kann auch einen nicht auffindbaren Schlüssel wählen. Ein PIN-geschützter Schlüssel verlangt immer seine PIN, selbst bei `userVerification: "discouraged"`. Die [Eingabe](desktop/passkey.rs) bleibt in EL1. Nach erfolgreicher Prüfung setzt der Authentifikator die Flags UP und UV und gibt bei der Anmeldung das ursprüngliche `userHandle` zurück. Die Website muss unter anderem Challenge, Herkunft, RP-ID, Flags, Konto und Signatur prüfen.

## Speicher und Grenzen

- Der [Passkey-Speicher](vault/passkeys.rs) enthält bis zu 16 Einträge. Jeder Eintrag erhält eine zufällige 32-Byte-Kennung und einen zufälligen Ed25519-Startwert. Der Kernel schützt den Startwert mit XChaCha20-Poly1305. RP-Hash, Kennung, Benutzerkennung und Auffindbarkeit gehören zu den authentifizierten Daten. Die [Ableitung aus der PIN](account_kdf.rs) nutzt PBKDF2-HMAC-SHA256 mit 600.000 Runden und 32 zufälligen Salt-Bytes. Der Kernel löscht die temporären Puffer nach dem Vorgang.
- Zwei abwechselnd beschriebene 4-KiB-Seiten in den Reserven der LumaFS-Metadaten bei `0x3f0000` und `0x5f0000` schützen die gesamte Tabelle zusätzlich mit dem Laufwerkschlüssel. Bei unlesbaren Seiten, ungültigen Tags oder nicht aufeinanderfolgenden Generationen verweigert der Gast den Zugriff. Es gibt keine automatische Reparatur. Sichere bei beendeter VM das gesamte Laufwerk.
- Ein Versuch wird gespeichert, bevor der Kernel die PIN prüft. Ab dem dritten Fehler gilt eine Wartezeit von 30 Sekunden, die sich bis auf acht Minuten verdoppelt. Sie übersteht einen normalen Neustart. Erfolgreiche Prüfung setzt den Zähler zurück. Die Uhr stammt vom Starter. Ein wiederhergestelltes älteres Laufwerk kann auch einen älteren Zähler enthalten.
- Die PIN hat begrenzte Entropie. Wer über eine entsperrbare Laufwerkskopie verfügt, kann außerhalb des Gasts PINs ausprobieren. Die [älteren Schlüssel ohne PIN](vault/credential.rs) bleiben allein an den Laufwerkschlüssel gebunden und werden über [HKDF mit SHA-256](https://www.rfc-editor.org/rfc/rfc5869.html) abgeleitet. Verlust von Schlüsselmaterial oder PIN kann den Zugang dauerhaft sperren. Keine Hardwarebindung, Biometrie, Synchronisierung, FIDO-Zertifizierung oder unabhängige Sicherheitsprüfung.
- Die RP-ID muss dem kleingeschriebenen DNS-Host genau entsprechen. Ein abweichender HTTPS-Port bleibt Teil der signierten Herkunft. Passt die Herkunft nicht vollständig in den PIN-Dialog, lehnt LumaOS ab.
- Die Implementierung unterstützt [WebAuthn](https://www.w3.org/TR/webauthn-3/#sctn-authenticator-data) mit [Ed25519](https://www.rfc-editor.org/rfc/rfc8032.html#section-7.1) (COSE −8), `public-key`, `platform`, Transport `internal` und Attestierung `none`. Signaturzähler null, 16 bis 128 Byte Challenge, 1 bis 64 Byte Benutzerkennung und höchstens eine erlaubte oder ausgeschlossene Kennung. Der Fetch-POST bleibt auf 1.024 Byte begrenzt. Bei langen Adressen oder Challenges kann die Antwort dieses Limit überschreiten. Eine abgebrochene Übermittlung löscht keinen bereits angelegten Schlüssel.

## Reproduzierbarer Test

Nach dem [Kernel-Build](README.md) im Verzeichnis `Kernel` ausführen.

```sh
rustc --edition=2021 -Dwarnings -O --test browser/authenticator/test_signer.rs -o build/test_signer
build/test_signer
python3 -B test_webauthn.py
python3 -B test_passkeys.py
python3 -B test_passkeys.py --multi
```

Der [bisherige Gasttest](test_webauthn.py) und der [PIN-Test](test_passkeys.py) starten einen lokalen HTTPS-Dienst und mehrere ARM64-Gäste mit temporären Laufwerken. Die reservierten Namen `atelier.test` und `other.test` sind nur im Test mit einem ausdrücklich vorgegebenen Zertifikat und dem lokalen QEMU-Gateway verknüpft. Node.js und OpenSSL laufen ausschließlich als Testwerkzeuge auf dem Entwicklungsrechner.

Der Testdienst prüft die Ed25519-Signatur, die neue Challenge nach dem Neustart, die Benutzerkennung, die Flags und die Sitzung. Der PIN-Test deckt zudem Abbruch, falsche Wiederholung, falsche PIN, Sperre über einen Neustart, erneuten Zugriff nach Ablauf, eine beschädigte Seite, eine andere Website und ein separates Laufwerk ab.

Mit `--multi` prüft der Test zwei Benutzer beim gleichen Dienst. Eine zweite auffindbare Registrierung wird abgelehnt. Ein weiterer PIN-geschützter Schlüssel mit expliziter Kennung bleibt neben dem ersten nach dem Neustart nutzbar.

## English

Zunder supports local Ed25519 passkeys on compatible HTTPS test sites. Check the full origin, press **Space**, then set and confirm a 6–12 digit PIN in the LumaOS system dialog. The browser never receives the PIN. Review the POST separately. **Esc** cancels. The same PIN protects up to 16 keys on this encrypted drive. One discoverable key per exact host is supported. A required UV request can also register a PIN-protected key that needs an explicit credential ID. Older presence-only credentials cannot satisfy required UV.

After three failed attempts the guest imposes a 30-second delay, doubling to eight minutes. The software authenticator cannot prevent offline PIN guesses against unlocked disk copies or rollback of a disk snapshot. It has no hardware protection or local key management. Keep a second sign-in method and use disposable accounts only. The ARM64 tests use a local relying party and an independent signature verifier. **Google and GitHub sign-in with real accounts remains unverified.** See the [provider test boundaries](OAuth.md#english).
