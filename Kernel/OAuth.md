# OAuth-Anmeldung in Zunder 0.10.6

[English](#english) · [Browser bedienen](Browser.md) · [Sitzungen](Sessions.md)

Zunder unterstützt einen OAuth-2.0-Ablauf für Web-Apps mit eigenem Server. Der Browser öffnet die Anmeldeseite eines zweiten HTTPS-Dienstes. Der Server der Web-App tauscht den Autorisierungscode mit PKCE ein, liest das freigegebene Profil und richtet eine lokale Sitzung ein. OAuth regelt die Freigabe. Die Zuordnung zu einem Benutzerkonto ist Aufgabe der Web-App. Zunder prüft keine OpenID-Connect-ID-Tokens.

Verwende nur Wegwerfkonten. Der Gast wurde mit zwei lokalen HTTPS-Diensten getestet. Für öffentliche Identitätsanbieter gibt es keine Kompatibilitätszusage. Es fehlen insbesondere eine vollständige Web-Engine, WebAuthn und eine unabhängige Sicherheitsprüfung.

## Anmeldung im Desktop

1. Öffne mit **F9** den Browser und aktiviere das Internet. Lade die HTTPS-Startadresse einer kompatiblen Web-App.
2. Prüfe im Browserdialog **beide Adressen**. Der obere Dienst erhält deine Anmeldung. Zur unteren Adresse kehrt der Browser mit dem Ergebnis zurück. **Esc** bricht ab. Mit **Weiter** oder **Enter** öffnest du den Anbieter.
3. Melde dich auf der Seite des Anbieters an. Überprüfe vor dem Senden des [HTTPS-Formulars](Forms.md) nochmals das Ziel. Der Anbieter kann bei bestehender Sitzung direkt zur App zurückführen.
4. Nach erfolgreicher Anmeldung können bestätigte [Fetch-Aufrufe](JavaScript.md#daten-mit-fetch-laden) auf geschützte Inhalte derselben Web-App zugreifen. Zunder zeigt vor jedem Fetch die Adresse und bei [POST](JavaScript.md#daten-mit-post-senden) auch den Inhalt. **F7** allein sendet noch keine Fetch-Anfrage.
5. Melde dich bei der App und gegebenenfalls beim Anbieter ab. **Strg+K** löscht die lokalen Cookies aller Tabs und verwirft laufende Anmeldungen. Auf dem Server können Sitzungen bestehen bleiben.

![Freigabe mit Anbieter und Rücksprungadresse](../Desktop/Zunder-OAuth-Review.png)

## Google und GitHub

**Offen bleibt die vollständige Anmeldung bei beiden Anbietern.** Die Profile in [providers.rs](browser/providers.rs) wählen anhand der exakten Autorisierungsadresse aus, welche Parameter Zunder zulässt. Der Name im Dialog bezeichnet den Zielserver. Er bestätigt weder die Identität des App-Betreibers noch die angeforderten Berechtigungen. Die folgenden Bilder zeigen den Freigabedialog mit Anfragen einer lokalen Test-App. Der Test bricht jeweils vor dem Aufruf des Anbieters ab.

| Google | GitHub |
| --- | --- |
| ![Google als Ziel im nativen Zunder-Dialog](../Desktop/Zunder-Google.png) | ![GitHub als Ziel im nativen Zunder-Dialog](../Desktop/Zunder-GitHub.png) |

- Für [Google OAuth für Webanwendungen](https://developers.google.com/identity/protocols/oauth2/web-server) erkennt Zunder `https://accounts.google.com/o/oauth2/v2/auth`. Zusätzlich zum Grundprofil prüft Zunder `access_type`, `include_granted_scopes`, `prompt`, `login_hint` und `hd`. Bei der Rückkehr dürfen auch `scope`, `authuser`, `prompt` und `hd` vorkommen. Falls `iss` vorliegt, muss der Wert `https://accounts.google.com` sein.
- Für die [Autorisierung von GitHub OAuth Apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) erkennt Zunder `https://github.com/login/oauth/authorize`. Er erlaubt zusätzlich `allow_signup`, `login` und `prompt=select_account`. Nur bei GitHub darf `response_type` fehlen. Ein angegebener Wert muss `code` sein.
- Für den Ende-zu-Ende-Test braucht die jeweilige Web-App eine eigene Registrierung mit passender HTTPS-Rücksprungadresse. Client-Geheimnisse und PKCE-Verifier bleiben beim Server der Web-App. Im Repository liegen keine Zugangsdaten für diesen Test. Es gibt keinen Umweg über den macOS-Browser.
- Noch zu prüfen sind Kontoauswahl, Anmeldung einschließlich möglicher weiterer Faktoren, Zustimmung oder Ablehnung, Code-Austausch, Profilanzeige und Abmeldung je Anbieter. Anmeldeseiten mit nicht unterstützten Skripten, WebAuthn oder Wechseln zu weiteren Diensten können abbrechen.

## Was die Web-App bereitstellen muss

Der [Browserdienst](browser/loader.rs) reserviert im Kernel einen zeitlich begrenzten Anmeldevorgang für das jeweilige Dokument. Der [Dialog](apps/browser/review.rs) erhält die beiden HTTPS-Endpunkte ohne Parameter. Der Dienst verarbeitet die Adressen aus den Weiterleitungsheadern getrennt von der sichtbaren Adressleiste. Die [Prüfung](browser/oauth.rs) umfasst folgende Schritte.

| Schritt | Unterstützter Ablauf |
| --- | --- |
| Start | GET zur Web-App, danach Status 302 oder 303 mit vollständigem HTTPS-Ziel auf einer anderen Herkunft. Für sichtbare Adressen gelten 512 Byte. Private Weiterleitungsziele dürfen mit Abfrage bis zu 2.048 Byte lang sein. |
| Autorisierung | Je einmal `response_type=code`, `client_id`, `redirect_uri`, `state`, `code_challenge` und `code_challenge_method=S256`. Optional sind `scope` und `nonce`. Der Browser prüft die Form des Parameters `nonce`. Der Server bleibt für seine Auswertung verantwortlich. |
| Adressen | Die Rücksprungadresse gehört zur ursprünglichen HTTPS-Herkunft einschließlich Port. Beide Endpunkte benötigen absolute Pfade ohne Abfrage, Fragment, kodierte Pfadzeichen oder Punktsegmente. |
| Werte | `state` umfasst 16 bis 128 Zeichen. Abgesehen vom Schrägstrich in Google-Codes verwenden Code, Client-ID und Zustandswert ASCII-Buchstaben, Ziffern oder `-._~`. Die S256-Challenge besteht aus 43 Base64url-Zeichen. Die Anwendung erzeugt den Zufallswert und verwahrt den PKCE-Verifier. |
| Anbieter | Nach Freigabe ein GET. Vor dem Rücksprung sind bis zu vier 302/303-Zwischenschritte zu HTTPS-Zielen derselben Anbieterherkunft möglich. Jeder Schritt startet einen GET. Formular-POSTs benötigen eine eigene Bestätigung. Die Freigabe ist an das Dokument gebunden und läuft nach zehn Minuten ab. |
| Rücksprung | Status 302 oder 303 mit der exakt vereinbarten Rücksprungadresse, passendem `state` und entweder `code` oder `error=access_denied`. Zunder verbraucht die Freigabe vor dem einmaligen GET. Es folgt kein erneutes Senden der Formularwerte. |
| Abschluss | Die Web-App prüft den Vorgang selbst, löst den Code beim Anbieter ein und kann ein HTTPS-Sitzungscookie setzen. Erlaubt ist eine direkte Antwort oder eine weitere 302/303-Antwort zu einem Pfad derselben Herkunft ohne Parameter. |

Die appseitige Prüfung der Sitzung, des Anbieters und des Rücksprungs bleibt erforderlich. Die App muss ihren Code beim richtigen Token-Endpunkt einlösen und die zurückgegebenen Daten prüfen. Auf dem Wechsel zwischen den Diensten bleiben Cookies mit `SameSite=Strict` zurück. Die Web-App kann den Vorgang über ein passendes `Secure`-Cookie mit `SameSite=Lax` zuordnen. Die Tabs teilen sich den [flüchtigen Cookie-Speicher](Sessions.md). Die Auswahl der freigegebenen Berechtigungen erfolgt auf der Anbieterseite.

Die Protokollgrundlagen sind der [Authorization Code Grant in RFC 6749](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1), [PKCE mit S256 in RFC 7636](https://www.rfc-editor.org/rfc/rfc7636.html#section-4.6) und die [OAuth-Sicherheitsempfehlungen in RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html#section-2). Diese Vorschau unterstützt einen begrenzten Ausschnitt. Beliebige Weiterleitungsketten, unbekannte Anmeldeparameter, fragmentbasierte Token, Pop-ups und JavaScript-basierte Token-Endpunkte fehlen.

## Test im ARM64-Gast

Nach dem [Build](README.md) im Verzeichnis `Kernel` ausführen.

```sh
python3 -B test_zunder_oauth.py
python3 -B test_fetch.py
python3 -B test_fetch_post.py
python3 -B test_zunder_login.py
```

Die Parameterprofile lassen sich mit einem Rust-Compiler auf dem Entwicklungsrechner prüfen.

```sh
rustc --edition=2021 --test browser/test_providers.rs -o build/providers
build/providers
```

Der optionale [Netzwerktest](test_zunder.py) `python3 -B test_zunder.py --provider-pages` lädt die öffentlichen Seiten `https://accounts.google.com/` und `https://github.com/login` per GET. Er prüft TLS, folgt keiner Weiterleitung und löscht die Cookies nach jedem Aufruf. Im 0.10.6-Test antwortete Google mit HTTP 302 und GitHub mit HTTP 200. Das bestätigt die Erreichbarkeit mit geprüfter TLS-Verbindung. Der Test übermittelt keine Anmeldung.

Der [OAuth-Test](test_zunder_oauth.py) erzeugt temporäre Zugangsdaten, zwei HTTPS-Server mit getrennten Zertifikaten und ein verschlüsseltes Testlaufwerk. Er bedient Zunder über die Gastoberfläche. Die Web-App tauscht den Code beim Anbieter über eine eigene TLS-Verbindung ein. Eine falsche Zuordnung beim Rücksprung und ein ungültiger Verifier müssen an unterschiedlichen Stellen scheitern. Die Prüfung kontrolliert die Serverereignisse, die Darstellung und das serielle Protokoll auf ausgewählte Testwerte. Die Server laufen auf dem Loopback-Interface des Hosts. QEMU vermittelt die Verbindung. Python, Node.js und OpenSSL dienen nur dem Test und werden nicht in den Gast eingebunden.

![Angemeldete Testanwendung in Zunder](../Desktop/Zunder-OAuth.png)

## English

This preview supports a server-backed OAuth 2.0 authorization code flow with PKCE S256. Open the app's HTTPS start URL, check both endpoints in the browser dialog, then press **Enter** to visit the provider or **Esc** to cancel. The provider may show an ordinary same-origin HTTPS login form. Zunder checks the exact callback and matching state before a single return GET. The application server redeems the code and identifies the account from the authorized profile. The browser does not implement an OpenID Connect relying party.

Zunder recognizes the exact Google and GitHub authorization endpoints listed above. It can follow up to four same-provider HTTPS 302/303 steps using fresh GET requests. The address bar accepts 512 bytes. Private redirect URLs can contain up to 2,048 bytes including the query. A flow expires after ten minutes. Each same-origin HTTPS Fetch GET or POST needs separate approval.

**End-to-end Google and GitHub sign-in is still open.** The provider screenshots show cancelled requests from a local web app. The optional `--provider-pages` test checks TLS and HTTP on public pages without signing in. The completed sign-in test uses two local TLS services and a disposable account. Real provider tests require registered clients on the app server, interactive sign-in, consent and verified profile retrieval. Complex scripts, WebAuthn and additional origins may prevent completion. No system browser or macOS login service is involved. Sign out on the sites before clearing the shared cookie store with **Ctrl+K**.
