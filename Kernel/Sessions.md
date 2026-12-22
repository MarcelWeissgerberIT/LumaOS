# Sitzungen in Zunder 0.10.13

[Deutsch](#deutsch) · [English](#english) · [Formulare](Forms.md) · [HTTPS](HTTPS.md) · [Zunder](Browser.md)

## Deutsch

[Zunder](Browser.md) kann sich über ein klassisches HTTPS-Formular anmelden und auf den folgenden Seiten die vom Server ausgestellte Sitzung verwenden. Das funktioniert bei Diensten, die eine Anmeldung per [POST](Forms.md) und Sitzungscookie unterstützen und mit Zunders [TLS-Profil](HTTPS.md) erreichbar sind. **Diese Vorabversion ist für Testkonten gedacht.** Der Browser und seine TLS-Implementierung wurden nicht unabhängig auditiert.

1. Öffne mit **F9** den Browser. Aktiviere das Internet und öffne die HTTPS-Adresse deines Testdienstes.
2. Prüfe die Adresse, fülle das Formular aus und drücke **Enter**. In der [Vorschau](../Desktop/Zunder-POST.png) stehen die Methode und das Ziel. Das Passwort bleibt ausgeblendet. Mit **Abbrechen** oder der Rücktaste verwirfst du die Eingaben.
3. **Senden** oder ein weiteres **Enter** überträgt das Formular. Die Seite kann mit einer direkten Antwort oder einer Weiterleitung in den geschützten Bereich reagieren.
4. Zum Abmelden verwende zuerst die Funktion der Website. Anschließend löscht **Strg+K** die lokalen Cookies aller Tabs und stoppt laufende Anfragen. Bei breitem Fenster erscheint neben den Tabs eine Taste zum Löschen, solange Cookies vorhanden sind.

Bei einer [Anmeldung in mehreren Schritten](Forms.md) kannst du nach dem Klick ins erste Feld mit **Tab** und **Umschalt+Tab** zwischen Eingaben und Absenden wechseln. Prüfe vor jedem Schritt das angezeigte Konto und das Ziel. Das lokale Beispiel übermittelt zunächst den Kontonamen und danach Passwort und Einmalcode. Ein separates Formular für die Sprache beeinflusst die Anmeldung nicht.

In einer einfachen [Auswahlliste](Forms.md#einen-eintrag-auswählen) kannst du vor der Freigabe mit den Pfeiltasten zum gewünschten Arbeitsbereich wechseln. Prüfe den sichtbaren Eintrag und die Zieladresse. Für [OAuth](OAuth.md) überprüft Zunder den Rücksprung zur Anwendung, bevor es weiteren GET-Weiterleitungen innerhalb derselben Herkunft folgt.

![Geschützter Bereich des lokalen Testdienstes nach einer Anmeldung in Zunder](../Desktop/Zunder-0.10.4.png)

Beim Trennen des Gastnetzes, Schließen des Browserfensters oder Beenden des Browserprozesses verwirft LumaOS den Cookievorrat. Das Schließen eines einzelnen Tabs erhält die gemeinsame Sitzung. Bereits geladene Inhalte können nach dem Löschen weiter sichtbar sein. Ein lokales Löschen kann eine Sitzung auf dem Server nicht widerrufen. Ein Abbruch kann eine bereits abgeschickte Anfrage nicht zurücknehmen.

Bei mehreren Sendetasten zeigt Zunder vor dem POST die [Zieladresse der gewählten Aktion](Forms.md#mehrere-aktionen). Prüfe sie auch beim zweiten Schritt einer Anmeldung. Einmalcodes in Telefonfeldern werden bei `autocomplete="one-time-code"` maskiert.

### Was Zunder überträgt

Der [Formulardialog](apps/browser/forms/dialog.rs) lässt das Absenden erst nach Anzeige des vollständigen Ziels zu. Der [Fensterdienst](desktop/service.rs) prüft das Eingabeereignis. Der [Ladedienst](browser/loader.rs) vergleicht Ziel und ursprüngliche Seite erneut anhand der im Kernel gespeicherten Adresse. Er akzeptiert POST nur bei gleichem HTTPS-Protokoll, Host und effektivem Port. Der Body enthält bis zu 4.096 Byte im Format `application/x-www-form-urlencoded`. Die Felder werden nicht an die URL angehängt. Eine in der ursprünglichen Zieladresse enthaltene Abfrage bleibt Teil der Adresse und kann im Verlauf stehen.

Der [HTTP-Client](net/http.rs) übermittelt den Body, seine Länge und den Origin-Header über die geprüfte Verbindung. Nach POST darf eine Antwort mit Status 302 oder 303 **einmal** einen neuen GET auslösen. Erlaubt sind absolute HTTPS-Adressen derselben Herkunft und Pfade ab der Serverwurzel. Der Client überträgt den POST-Body dabei kein zweites Mal. Für normale Formulare bleiben Weiterleitungen auf fremde Hosts oder Ports, auf HTTP und Ketten weiterer Weiterleitungen gesperrt. Der [OAuth-Ablauf](OAuth.md) prüft den Rücksprung getrennt. Das Verhalten orientiert sich an [HTTP Semantics, Abschnitt 15.4](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.4).

### Cookie-Regeln

Der [Sitzungsspeicher](net/session.rs) liegt in einem eigenen EL1-Bereich. Im JavaScript-Interpreter gibt es weder eine Cookie-Schnittstelle noch Zugriff auf die Formularwerte. Alle drei Tabs teilen einen Browserprozess. Sie bilden keine getrennten Benutzerprofile.

| Eigenschaft | Verhalten |
|---|---|
| Speicher | Bis zu 24 Einträge im RAM. Keine Cookie-Datei und kein Import vom Mac. Bei vollem Speicher entfallen neue Einträge. |
| Herkunft | Nur geprüfte HTTPS-Antworten im Desktop. Host und Port müssen übereinstimmen. Eine Domain-Angabe erweitert den Geltungsbereich nicht auf Subdomains. |
| Pfad | Fehlender Pfad verwendet das Verzeichnis der Anfrage. Längere passende Pfade kommen zuerst. `/private` gilt für `/private/home`, aber nicht für `/privately`. |
| Ablauf | `Max-Age` hat Vorrang vor `Expires` im Format IMF-fixdate. Null oder negative Lebensdauer löscht den Eintrag. Ein Neustart verwirft auch länger gültige Werte. |
| Beschränkungen | `__Host-` erfordert Secure, Path=/ und keine Domain-Angabe. `SameSite=Strict` wird beim direkten Wechsel zwischen verschiedenen Webherkünften zurückgehalten. `SameSite=None` verlangt Secure. Keine partitionierten Cookies. |
| Größe | Bis zu 3.264 Byte für Name, Gleichheitszeichen und Wert. Der Browser bricht eine zu große kombinierte Anfrage ab. |

Dies ist ein begrenztes Profil der [Cookie-Regeln aus RFC 6265](https://www.rfc-editor.org/rfc/rfc6265.html) mit zusätzlicher Portbindung. Bei bestätigten [Fetch-Anfragen](JavaScript.md) per GET oder POST sendet der Browser passende Cookies mit. Skripte können die Antwort lesen. Bei Fetch bleibt jede Weiterleitung gesperrt. Für [WebAuthn](WebAuthn.md) gibt es einen eigenen Bestätigungsdialog. Bei Passkeys übernimmt anschließend LumaOS die PIN-Prüfung. Das Löschen von Cookies entfernt keine Schlüssel. Datei-Uploads bleiben offen.

### Test

Im Verzeichnis `Kernel` nach dem Build ausführen.

```sh
python3 -B test_zunder_login.py
```

Der [Gasttest](test_zunder_login.py) startet zwei lokale HTTPS-Endpunkte, verwendet ein Wegwerfkonto für die Testseite und bindet das temporäre Zertifikat an die beiden Ports. Als Gegenstelle dienen die eingebauten HTTPS-Funktionen von Node auf dem Testrechner. Der ARM64-Gast verarbeitet Formular, TLS, Cookies, Darstellung und Skripte selbst. Die Tests verwenden keine persönlichen Konten. Sie prüfen unter anderem ein falsches Passwort, die Anmeldung mit verstecktem Formularwert, eine 303-Antwort, geschützte CSS- und Skriptdateien, getrennte Ports, eine Abmeldung und den anschließenden Fehler 401.

Bei gewöhnlichen [HTTPS-Seitenaufrufen](HTTPS.md#weiterleitungen-bei-dokumenten) kann sich die Zieladresse über mehrere Antworten ändern. Der Kernel wählt die Cookies für jedes Ziel neu aus. Ein Aufruf über eine andere Herkunft bleibt bei der Prüfung der strengen Cookie-Regel berücksichtigt.

## English

Zunder can sign in to a test service that accepts an ordinary HTTPS POST form and returns a session cookie. Check the destination before confirming. The guest keeps up to 24 cookies in memory, scoped to the exact HTTPS host, effective port and matching paths. All tabs share this store. A 302 or 303 after POST can trigger one same-origin GET without sending the form again.

For a multi-step sign-in, click into a field and use **Tab** and **Shift+Tab** within that form. Confirm each POST separately. The [local test](test_zunder_login.py) submits an identifier, then presents the read-only identifier alongside masked password and one-time code fields. A separate unsupported language selector leaves the sign-in form usable. No personal accounts are involved.

If a form has multiple submit buttons, the [review](Forms.md#mehrere-aktionen) shows the chosen action. A button can change the path or query of an HTTPS POST within the original origin. Pressing Enter in a text field chooses the first enabled submit button.

Use the arrow keys to select a workspace in a flat, single-choice list. Check the visible label before confirming the POST. Redirects after the validated OAuth callback stay on the application origin and use GET.

Use the website’s sign-out action first. **Ctrl+K** cancels pending requests and removes the browser’s local cookies. Previously rendered pages can remain visible. Clearing cookies locally cannot invalidate a session on the server. Disconnecting or closing the browser window clears cookies too.

This preview supports a limited set of TLS chains, CSS and JavaScript. Use disposable accounts only. See [OAuth](OAuth.md#english) for the separate code flow and [JavaScript](JavaScript.md) for user-approved Fetch requests. See [WebAuthn](WebAuthn.md#english) for supported local keys. File uploads remain unsupported. Run `python3 -B test_zunder_login.py` from `Kernel` after building to exercise the loopback login and sign-out flow.
