# WebAuthn in Zunder 0.10.7

[English](#english) · [Browser](Browser.md) · [JavaScript-Beispiel](JavaScript.md#webauthn-aus-javascript) · [OAuth](OAuth.md)

Zunder kann für eine kompatible HTTPS-Website im Gast einen Anmeldeschlüssel erstellen und bei einer späteren Anmeldung eine neue Challenge signieren. Der [Software-Authentifikator](browser/authenticator.rs) läuft im Rust-Kernel. Die Test-App „Atelier“ ist ein lokaler Testdienst. **Die Anmeldung bei Google und GitHub mit echten Konten bleibt offen.**

## Bedienung

1. Starte den Desktop mit einem verschlüsselten LumaFS-Laufwerk. Öffne Zunder mit **F9** und aktiviere das Internet. Lade die HTTPS-Adresse einer kompatiblen Test-App.
2. Aktiviere die Skripte für diese Seite mit **F7**. Manche Apps fragen zuerst per GET die Optionen vom Server ab. Prüfe das Ziel und bestätige diesen Abruf separat.
3. Im Dialog **WebAuthn** erkennst du, ob die Seite einen Schlüssel anlegen oder verwenden möchte. Prüfe die vollständige Herkunft einschließlich eines angezeigten Ports. **Leertaste** oder die grüne Schaltfläche bestätigt. **Esc** verwirft den Vorgang. **Enter** bestätigt hier keinen Schlüssel.
4. Zum Übermitteln der öffentlichen Antwort an den Server kann das Skript einen eigenen [Fetch-POST](JavaScript.md#daten-mit-post-senden) anfordern. Gehe mit den Pfeiltasten durch die Vorschau. Auf der letzten Seite erlaubt **Enter** den Versand.
5. Melde dich auf der Seite ab und lösche mit **Strg+K** lokale Sitzungscookies. Um den Schlüssel für das Konto zu widerrufen, entferne die Registrierung beim Dienst. Das Löschen von Cookies ändert keine Registrierung.

![Lokaler Freigabedialog im ARM64-Gast](../Desktop/Zunder-WebAuthn.png)

## Was die Freigabe bestätigt

Die Geste bestätigt die Anwesenheit des Benutzers (UP). Zunder prüft dabei weder eine PIN noch biometrische Daten (UV). Wer eine entsperrte Sitzung bedienen kann, kann die Geste ausführen. Die Vorschau verwendet keinen Hardware-Sicherheitsschlüssel und keine Secure Enclave. Sie wurde nicht unabhängig sicherheitsgeprüft. Verwende nur Wegwerfkonten und behalte einen zweiten Anmeldeweg beim Dienst.

Der [Browserdienst](browser/credentials.rs) bindet die Anfrage an das geladene HTTPS-Dokument im aktiven Tab. Er vergleicht das angezeigte Ziel mit der Adresse aus dem Kernel und hält die Anfragedaten während der Freigabe in einem eigenen Speicherbereich. Eine Bestätigung verbraucht die Freigabe. Die Frist beträgt maximal 90 Sekunden, bei kürzerem `timeout` entsprechend weniger. Nach Ablauf muss die Seite den Vorgang neu beginnen. Für die spätere Anmeldung gibt der Dienst eine neue zufällige Challenge aus und prüft selbst Herkunft, Challenge, RP-ID, Benutzeranwesenheit und Signatur.

## Technischer Umfang

| Bereich | Unterstützt |
| --- | --- |
| JavaScript | `PublicKeyCredential.parseCreationOptionsFromJSON`, `parseRequestOptionsFromJSON`, `navigator.credentials.create`, `navigator.credentials.get` und `toJSON()` im [dokumentierten Teilumfang](JavaScript.md#webauthn-aus-javascript) |
| Herkunft | Geprüftes HTTPS mit kleingeschriebenem DNS-Namen. Die RP-ID muss dem Host genau entsprechen. Kein Wechsel zur übergeordneten Domain. Ein abweichender HTTPS-Port bleibt Teil der signierten Herkunft. |
| Registrierung | Ed25519 (COSE-Algorithmus −8), `public-key`, `platform`, Transport `internal`, Attestierung `none`. Die Kennung ist 32 Byte lang. Maximal eine ausgeschlossene lokale Kennung. |
| Anmeldung | Eine nicht auffindbare Kennung. Die Website gibt sie in `allowCredentials` an. Keine kontolose Auswahl, synchronisierten Passkeys, zusätzlichen Erweiterungen oder vorgeschriebene Benutzerverifikation. |
| Daten | 16 bis 128 Byte Challenge. Kein Signaturzähler, das Feld ist immer null. Der Fetch-POST ist auf 1.024 Byte begrenzt. Bei langen Adressen oder Challenges kann die Registrierung dieses Limit überschreiten. |

Die [Schlüsselableitung](vault/credential.rs) verwendet den Schlüssel des entsperrten verschlüsselten Laufwerks und [HKDF mit SHA-256](https://www.rfc-editor.org/rfc/rfc5869.html). Jede Registrierung erhält 16 neue Zufallsbytes aus dem vom Starter bereitgestellten Vorrat. Die zweite Hälfte der Kennung ist ein 16-Byte-Prüfwert. Der Hash der RP-ID und die Zufallsbytes gehen in die getrennten Ableitungen für diesen Prüfwert und den Ed25519-Startwert ein. Der Kernel verwirft die temporären Schlüssel nach jeder Operation. Der Webserver speichert die Kennung und den öffentlichen Schlüssel. Der private Schlüssel gelangt weder in JavaScript noch in die HTTP-Anfrage.

Dadurch bleiben Anmeldungen über Neustarts mit demselben Laufwerk möglich. **Eine entsperrbare Kopie des Laufwerks kann dieselben Schlüssel verwenden.** Der Verlust oder Wechsel des Laufwerkschlüssels macht sie unzugänglich. Auf einem neuen Laufwerk ist eine neue Registrierung nötig. Ein leerer Zufallsvorrat verhindert weitere Registrierungen bis zum nächsten Start.

Die Implementierung orientiert sich am [WebAuthn-Datenformat](https://www.w3.org/TR/webauthn-3/#sctn-authenticator-data), dem [JSON-Format](https://www.w3.org/TR/webauthn-3/#sctn-parseCreationOptionsFromJSON) und [Ed25519 in RFC 8032](https://www.rfc-editor.org/rfc/rfc8032.html#section-7.1). Eine FIDO-Zertifizierung und eine vollständige WebAuthn-Implementierung stehen aus.

## Reproduzierbarer Test

Nach dem [Kernel-Build](README.md) im Verzeichnis `Kernel` ausführen.

```sh
rustc --edition=2021 -Dwarnings -O --test browser/authenticator/test_signer.rs -o build/test_signer
build/test_signer
python3 -B test_webauthn.py
```

Der [Gasttest](test_webauthn.py) startet eine lokale HTTPS-Gegenstelle und mehrere ARM64-Gäste mit temporären Laufwerken. Die reservierten Namen `atelier.test` und `other.test` sind nur im Test mit einem ausdrücklich vorgegebenen Zertifikat und dem lokalen QEMU-Gateway verknüpft. Die normale öffentliche Zertifikatsprüfung nutzt diese Zuordnung nicht. Node.js und OpenSSL laufen ausschließlich als Testwerkzeuge auf dem Entwicklungsrechner.

Der Test prüft die Registrierung mit einer Promise-Kette. Nach dem Neustart holt die Website mit `await fetch()` die Optionen, wartet auf die WebAuthn-Antwort und sendet sie nach Bestätigung zurück. Die Gegenstelle prüft die binäre Attestierungsstruktur und die Signatur unabhängig vom Gast. Ein neues Sitzungscookie öffnet die geschützte Seite. Weitere Fälle prüfen Abbruch, falsche RP-ID, fremden Host, unbekannte oder ausgeschlossene Kennung, abgelaufene Anfrage und ein unabhängiges Laufwerk.

![Lokale Test-App nach erfolgreicher Anmeldung](../Desktop/Zunder-0.10.7.png)

## English

Zunder implements a limited WebAuthn platform authenticator in freestanding Rust. A compatible HTTPS site can register a non-discoverable Ed25519 credential and sign in after a guest reboot. Check the exact site in the browser dialog, then press **Space** to approve or **Esc** to cancel. A separate Fetch prompt reviews the response before the browser sends it. Each ceremony requires explicit user presence. PIN and biometric user verification, discoverable credentials, roaming keys and hardware-backed storage are unavailable.

The service must offer COSE algorithm −8 and supply one credential ID at sign-in. The RP ID must equal the lowercase DNS host. Attestation is `none`, the signature counter is zero and the maximum approved Fetch POST is 1,024 bytes. Long registrations can exceed the limit. The site stores the public key and credential ID. The guest derives the signing key using the unlocked volume key. An unlockable backup can use the same credentials. Losing the volume key also loses access. Remove credentials at the service to revoke them.

The ARM64 test uses an independent loopback relying party and disposable accounts. **Google and GitHub sign-in is unverified.** See the [provider test boundaries](OAuth.md#english). Use test accounts only.
