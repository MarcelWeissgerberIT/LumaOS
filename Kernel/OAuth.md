# OAuth-Anmeldung in Zunder 0.10.5

[English](#english) · [Browser bedienen](Browser.md) · [Sitzungen](Sessions.md)

Zunder unterstützt einen OAuth-2.0-Ablauf für Web-Apps mit eigenem Server. Der Browser öffnet die Anmeldeseite eines zweiten HTTPS-Dienstes. Der Server der Web-App tauscht den Autorisierungscode mit PKCE ein, liest das freigegebene Profil und richtet eine lokale Sitzung ein. OAuth regelt die Freigabe. Die Zuordnung zu einem Benutzerkonto ist Aufgabe der Web-App. Zunder prüft keine OpenID-Connect-ID-Tokens.

Verwende nur Wegwerfkonten. Der Gast wurde mit zwei lokalen HTTPS-Diensten getestet. Für öffentliche Identitätsanbieter gibt es keine Kompatibilitätszusage. Es fehlen insbesondere eine vollständige Web-Engine, WebAuthn und eine unabhängige Sicherheitsprüfung.

## Anmeldung im Desktop

1. Öffne mit **F9** den Browser und aktiviere das Internet. Lade die HTTPS-Startadresse einer kompatiblen Web-App.
2. Prüfe im Browserdialog **beide Adressen**. Der obere Dienst erhält deine Anmeldung. Zur unteren Adresse kehrt der Browser mit dem Ergebnis zurück. **Esc** bricht ab. Mit **Weiter** oder **Enter** öffnest du den Anbieter.
3. Melde dich auf der Seite des Anbieters an. Überprüfe vor dem Senden des [HTTPS-Formulars](Forms.md) nochmals das Ziel. Der Anbieter kann bei bestehender Sitzung direkt zur App zurückführen.
4. Nach erfolgreicher Anmeldung können bestätigte [Fetch-Aufrufe](JavaScript.md#daten-mit-fetch-laden) auf geschützte Inhalte derselben Web-App zugreifen. Vor jedem GET erscheint die Adresse. **F7** allein sendet den GET noch nicht.
5. Melde dich bei der App und gegebenenfalls beim Anbieter ab. **Strg+K** löscht die lokalen Cookies aller Tabs und verwirft laufende Anmeldungen. Auf dem Server können Sitzungen bestehen bleiben.

![Freigabe mit Anbieter und Rücksprungadresse](../Desktop/Zunder-OAuth-Review.png)

## Was die Web-App bereitstellen muss

Der [Browserdienst](browser/loader.rs) reserviert im Kernel einen zeitlich begrenzten Anmeldevorgang für das jeweilige Dokument. Der [Dialog](apps/browser/review.rs) erhält die beiden HTTPS-Endpunkte ohne Parameter. Der Dienst verarbeitet die Adressen aus den Weiterleitungsheadern getrennt von der sichtbaren Adressleiste. Die [Prüfung](browser/oauth.rs) umfasst folgende Schritte.

| Schritt | Unterstützter Ablauf |
| --- | --- |
| Start | GET zur Web-App, danach Status 302 oder 303 mit vollständigem HTTPS-Ziel auf einer anderen Herkunft. Jede Adresse einschließlich der Abfrage darf bis zu 512 Byte lang sein. |
| Autorisierung | Je einmal `response_type=code`, `client_id`, `redirect_uri`, `state`, `code_challenge` und `code_challenge_method=S256`. Optional sind `scope` und `nonce`. Der Browser prüft die Form des Parameters `nonce`. Der Server bleibt für seine Auswertung verantwortlich. |
| Adressen | Die Rücksprungadresse gehört zur ursprünglichen HTTPS-Herkunft einschließlich Port. Beide Endpunkte benötigen absolute Pfade ohne Abfrage, Fragment, kodierte Pfadzeichen oder Punktsegmente. |
| Werte | `state` umfasst 16 bis 128 Zeichen. Code, Client-ID und Zustandswert verwenden ASCII-Buchstaben, Ziffern oder `-._~`. Die S256-Challenge besteht aus 43 Base64url-Zeichen. Die Anwendung erzeugt den Zufallswert und verwahrt den PKCE-Verifier. |
| Anbieter | Nach Freigabe ein GET. Möglich sind ein direkter Rücksprung oder eine HTML-Seite mit einem bestätigten Formular-POST derselben Herkunft. Die Freigabe ist an das Dokument gebunden und läuft nach zehn Minuten ab. |
| Rücksprung | Status 302 oder 303 mit der exakt vereinbarten Rücksprungadresse, je einem `code` und passendem `state`. Zunder verbraucht die Freigabe vor dem einmaligen GET. Es folgt kein erneutes Senden der Formularwerte. |
| Abschluss | Die Web-App prüft den Vorgang selbst, löst den Code beim Anbieter ein und kann ein HTTPS-Sitzungscookie setzen. Erlaubt ist eine direkte Antwort oder eine weitere 302/303-Antwort zu einem Pfad derselben Herkunft ohne Parameter. |

Die appseitige Prüfung der Sitzung, des Anbieters und des Rücksprungs bleibt erforderlich. Die App muss ihren Code beim richtigen Token-Endpunkt einlösen und die zurückgegebenen Daten prüfen. Auf dem Wechsel zwischen den Diensten bleiben Cookies mit `SameSite=Strict` zurück. Die Web-App kann den Vorgang über ein passendes `Secure`-Cookie mit `SameSite=Lax` zuordnen. Die Tabs teilen sich den [flüchtigen Cookie-Speicher](Sessions.md). Die Auswahl der freigegebenen Berechtigungen erfolgt auf der Anbieterseite.

Die Protokollgrundlagen sind der [Authorization Code Grant in RFC 6749](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1), [PKCE mit S256 in RFC 7636](https://www.rfc-editor.org/rfc/rfc7636.html#section-4.6) und die [OAuth-Sicherheitsempfehlungen in RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html#section-2). Diese Vorschau unterstützt einen begrenzten Ausschnitt. Zusätzliche Weiterleitungsketten, allgemeine Abfrageparameter, fragmentbasierte Token, Pop-ups und JavaScript-basierte Token-Endpunkte fehlen.

## Test im ARM64-Gast

Nach dem [Build](README.md) im Verzeichnis `Kernel` ausführen.

```sh
python3 -B test_zunder_oauth.py
python3 -B test_fetch.py
python3 -B test_zunder_login.py
```

Der [OAuth-Test](test_zunder_oauth.py) erzeugt temporäre Zugangsdaten, zwei HTTPS-Server mit getrennten Zertifikaten und ein verschlüsseltes Testlaufwerk. Er bedient Zunder über die Gastoberfläche. Die Web-App tauscht den Code beim Anbieter über eine eigene TLS-Verbindung ein. Eine falsche Zuordnung beim Rücksprung und ein ungültiger Verifier müssen an unterschiedlichen Stellen scheitern. Die Prüfung kontrolliert die Serverereignisse, die Darstellung und das serielle Protokoll auf ausgewählte Testwerte. Die Server laufen auf dem Loopback-Interface des Hosts. QEMU vermittelt die Verbindung. Python, Node.js und OpenSSL dienen nur dem Test und werden nicht in den Gast eingebunden.

![Angemeldete Testanwendung in Zunder](../Desktop/Zunder-OAuth.png)

## English

This preview supports a server-backed OAuth 2.0 authorization code flow with PKCE S256. Open the app's HTTPS start URL, check both endpoints in the browser dialog, then press **Enter** to visit the provider or **Esc** to cancel. The provider may show an ordinary same-origin HTTPS login form. Zunder checks the exact callback and matching state before a single return GET. The application server redeems the code and identifies the account from the authorized profile. The browser does not implement an OpenID Connect relying party.

Only the documented redirect sequence is supported. URLs are limited to 512 bytes, the flow expires after ten minutes and user-approved Fetch requests are limited to same-origin HTTPS GETs. Use disposable accounts only. The local fixture verifies the browser flow with separate TLS endpoints. Public providers and multi-step sign-in pages have not been verified. Sign out on the sites before clearing the shared cookie store with **Ctrl+K**.
