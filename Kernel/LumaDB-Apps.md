# LumaDB · LumaScript

[English](#english) · [Deutsch](#deutsch)

## English

Start a private list on an unlocked LumaFS volume. Enter these commands at the Luma prompt.

```text
fly script new Tasks list db
fly script input Tasks 1 Review draft
fly script press Tasks 1
fly script rows Tasks
```

Reboot and run `fly script open Tasks` on the desktop or `fly script run Tasks` in the console. The saved row reappears. Use `fly script new Card form db` to create a two-field form. In the desktop window, **Ctrl+S** saves both fields together.

In a hand-written [LumaScript](LumaScript.md#english) window, put `database local` once immediately below `window "Title"`, before any state or daily reset declaration. See [Board.md](scripts/database/Board.md) for a complete example. A submission writes one encrypted record containing all four variable slots, up to eight rows and the local day for a daily reset.

* **Scope.** The kernel selects the record from the file identity and its lifetime, then checks the Markdown digest. Renaming preserves state. A separate copy or a deleted and recreated file starts fresh. Editing the Markdown changes the digest, including when you add this declaration to an existing app. Exporting Markdown shares only the source.
* **Access.** The script cannot supply a database key, path or another app's identity. Public `db` key commands exclude private records. Anyone using the unlocked guest can still open the app and see its saved data. Back up the entire closed volume to keep progress.
* **Extensions.** When you approve a LumaFLY extension, the copy's starting values and Markdown are stored together in LumaFS. Later saves use the copy's own LumaDB record. `fly script reset Tasks` records a reset immediately. It restores the declared defaults even for an extended copy. Earlier encrypted records may remain on disk.
* **Limits.** Windows opt in individually. Ordinary scripts keep their existing storage. The database and app records share log capacity. Each app submission commits independently, so `db rollback` affects only your pending public keys. If LumaDB cannot load the committed state, the window stays closed. You can still check the source with `fly script check Tasks`.

## Deutsch

Lege auf einem entsperrten LumaFS-Laufwerk eine eigene Liste an. Gib in der Luma-Konsole diese Befehle ein.

```text
fly script new Aufgaben list db
fly script input Aufgaben 1 Entwurf lesen
fly script press Aufgaben 1
fly script rows Aufgaben
```

Nach einem Neustart öffnest du die Liste mit `fly script open Aufgaben` auf dem Desktop oder mit `fly script run Aufgaben` in der Konsole. Der Eintrag bleibt erhalten. Mit `fly script new Karte form db` erstellst du ein Formular mit zwei Feldern. Im Fenster speichert **Strg+S** beide Felder gemeinsam.

Für ein selbst geschriebenes [LumaScript](LumaScript.md#deutsch) steht `database local` einmal direkt unter `window "Titel"`, vor den Variablen und vor `reset daily`. [Board.md](scripts/database/Board.md) enthält ein vollständiges Beispiel. Beim Speichern entsteht ein verschlüsselter Eintrag für bis zu vier Variablen, acht Listenzeilen und bei täglicher Rücksetzung das lokale Datum.

* **Zuordnung.** Der Kernel prüft die Identität und Lebensdauer der Datei sowie den Prüfwert des Markdown-Inhalts. Umbenennen erhält den Stand. Eine Kopie oder eine gelöschte und neu angelegte Datei beginnt mit den Anfangswerten. Auch das nachträgliche Ergänzen von `database local` verändert den Prüfwert. Ein Markdown-Export enthält nur den Quelltext.
* **Zugriff.** Das Skript kann weder einen Datenbankschlüssel noch einen Pfad oder eine andere App auswählen. Die öffentlichen `db`-Schlüsselbefehle lassen private Einträge aus. Wer Zugriff auf das entsperrte System hat, kann die App weiterhin öffnen und die Daten ansehen. Für eine Sicherung samt Fortschritt kopierst du das vollständige Laufwerksabbild bei ausgeschalteter VM.
* **Erweiterungen.** Bei einer bestätigten Erweiterung speichert LumaFLY Quelltext und Ausgangswerte der Kopie gemeinsam in LumaFS. Weitere Änderungen schreibt die Kopie in ihren eigenen LumaDB-Eintrag. `fly script reset Aufgaben` speichert sofort eine Rücksetzung. Auch eine erweiterte Kopie startet dann mit den im Quelltext festgelegten Werten. Ältere verschlüsselte Einträge können auf dem Laufwerk verbleiben.
* **Grenzen.** Jedes Fenster wählt seinen Speicher über die Deklaration. Bestehende Skripte behalten ihre bisherige Speicherung. App-Daten und öffentliche Schlüssel teilen sich den verfügbaren Platz im Log. Die App speichert jede Änderung eigenständig. `db rollback` verwirft daher nur die offenen Änderungen an öffentlichen Schlüsseln. Kann LumaDB den gespeicherten Stand nicht laden, bleibt das Fenster geschlossen. Den Quelltext kannst du mit `fly script check Aufgaben` weiterhin prüfen.

### ARM64

```sh
python3 -B test_lumadb_apps.py
```
