# Authentifizierte Verschlüsselung in LumaFS

Der [Rust-Code](../crypto.rs) implementiert XChaCha20-Poly1305 ohne zugelinkte Kryptobibliotheken. Die Erweiterung auf 24-Byte-Nonces folgt dem [XChaCha-Entwurf, Abschnitt 2](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03#section-2). HChaCha20 leitet aus dem 32-Byte-Schlüssel und den ersten 16 Nonce-Bytes einen Unterschlüssel ab. Vier Nullbytes und die letzten acht Nonce-Bytes bilden die Nonce für [ChaCha20-Poly1305 gemäß RFC 8439, Abschnitt 2.8](https://www.rfc-editor.org/rfc/rfc8439.html#section-2.8). Der XChaCha-Entwurf ist ein abgelaufener Internet-Draft.

## Schnittstelle und Grenzen

- Der [Laufwerkstreiber](../vault.rs) verwaltet Schlüssel und Nonces. Jede Verschlüsselung unter demselben Schlüssel erfordert eine neue Nonce. Der Host liefert beim Start einen frischen zufälligen 16-Byte-Präfix. Der Gast zählt die Verschlüsselungen pro Präfix.
- `seal` verschlüsselt den Puffer und schreibt das 16-Byte-Tag separat. Die zusätzlichen authentifizierten Daten, etwa der Blockkopf, bleiben lesbar. `open` vergleicht beide Hälften des Tags vor dem Entschlüsseln. Bei inkorrektem Tag bleibt der Puffer unverändert.
- Der Aufrufer garantiert gültige, während der Operation exklusiv kontrollierte EL1-RAM-Adressen. Die Routinen prüfen Längengrenze, Adressüberlauf und Überschneidungen der Schreibziele. Sie setzen Little Endian und normalen ARM64-Speicher mit erlaubten unausgerichteten Zugriffen voraus.
- Der Code überschreibt die expliziten Hilfspuffer nach Gebrauch. Es gibt keine Garantie für das Löschen aller compilerinternen Kopien oder für konstante Ausführungszeit auf jeder CPU. Ein gültiges Tag belegt für sich allein keine Aktualität. Ein älteres, vollständig authentisches Abbild kann weiterhin gültig sein. Die Tests ersetzen keine unabhängige Sicherheitsprüfung.

## Starttest

[tests.rs](tests.rs) vergleicht die vollständigen Geheimtexte und Tags aus [RFC 8439, Abschnitt 2.8.2](https://www.rfc-editor.org/rfc/rfc8439.html#section-2.8.2) und [XChaCha, Anhang A.3.1](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03#appendix-A.3.1). Weitere Prüfungen verändern jeweils Schlüssel, einen der beiden Nonce-Teile, Zusatzdaten, Geheimtext oder Tag. Auch leere Puffer, sich überschneidende Schreibziele und die Längengrenze werden geprüft.

## Optionaler lokaler Abgleich mit Wycheproof

Dafür werden die beiden folgenden lokal bereitgestellten Dateien aus dem angegebenen C2SP-Datenstand benötigt. Die Dateien bleiben außerhalb des Repositorys. Der Test lädt keine Daten herunter und benötigt keine Netzwerkkarte in der VM.

- [chacha20_poly1305_test.json](https://github.com/C2SP/wycheproof/blob/cb2308fa39a7451e03405ef4796d62dc9924d82d/testvectors_v1/chacha20_poly1305_test.json)
- [xchacha20_poly1305_test.json](https://github.com/C2SP/wycheproof/blob/cb2308fa39a7451e03405ef4796d62dc9924d82d/testvectors_v1/xchacha20_poly1305_test.json)

Im Verzeichnis `Kernel` mit derselben Werkzeugkette wie für den normalen Build und Python 3 ausführen. Das Argument ist der lokale Ordner, der beide JSON-Dateien enthält.

```sh
python3 crypto/check_vectors.py /pfad/zu/wycheproof/testvectors_v1
```

[check_vectors.py](check_vectors.py) prüft die SHA-256-Werte und erstellt eine temporäre Kernelkopie mit einem [zusätzlichen Gasttest](corpus.rs). Die getestete Kryptoroutine bleibt unverändert. QEMU prüft Cortex-A53 und Cortex-A72 getrennt, jeweils mit 316 ChaCha20- und 306 XChaCha20-Fällen. Die Rohzeiger-Schnittstellen haben feste Nonce-Längen von 12 bzw. 24 Bytes. Die 18 Fälle für abweichende Nonce-Längen sind daher ausgenommen.

Erwartet werden pro CPU 502 gültige Ver- und Entschlüsselungen und 120 Ablehnungen bei unverändertem Geheimtext.
