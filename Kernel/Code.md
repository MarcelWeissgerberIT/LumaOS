# Luma Code · 0.10.11

[Deutsch](#deutsch) · [English](#english) · [Rust](Rust.md) · [LumaScript](LumaScript.md) · [Git](git_bundle.rs)

## Deutsch

Öffne **Luma Code** mit **Strg+E** oder über **Notizen → Code**. Der Editor läuft im isolierten Notizen-Prozess. Projekte, Compiler und Git-Verlauf arbeiten offline auf dem verschlüsselten Laufwerk.

### Das erste Projekt

1. Wähle **Projekt**, gib `Aurora` ein und drücke die Eingabetaste. Luma Code legt einen Ordner mit `main.rs` an. **Starten** zeigt die erste Ausgabe.
2. Öffne **Projekt → Neue Datei**, gib `score.rs` ein und übernimm den Inhalt aus dem Beispiel unten. Speichere mit **Strg+S**.
3. Wähle im Projekt wieder `main.rs`, ersetze das Beispiel und speichere. Ein offener Entwurf verhindert den Wechsel. Mit **Starten** kompilierst du die ausgewählte Rust-Datei und ihre Module. Die Ausgabe erscheint im selben Fenster.
4. Über **Git → Status** siehst du die Änderungen des Ordners. Gib eine Nachricht ein und drücke die Eingabetaste. Der Commit enthält alle gespeicherten Projektdateien. **Diff** vergleicht die ausgewählte Datei. **Verlauf → Als Entwurf** öffnet deren früheren Inhalt unter dem gleichen Namen. Erst das Speichern verändert die Arbeitsdatei.
5. Öffne das Projekt nach dem Neustart über **F4 → Aurora → main.rs**. **Strg+F** im Code-Editor wechselt zur Projektansicht.

![Mehrere Dateien im Projekt Aurora](../Desktop/LumaCode-Project.png)

**main.rs**

```rust
mod score;

fn main() {
    score::show();
}
```

**score.rs**

```rust
pub fn show() {
    let days = 7;
    let pages = days * 6;
    println!("Reading goal");
    println!("{} pages in {} days", pages, days);
}
```

![Ausgabe des kompilierten Programms](../Desktop/LumaCode-Output.png)

Der [eigene Compiler](Rust.md) übersetzt eine begrenzte Rust-Teilmenge in Bytecode für die LumaOS-Laufzeit. Es gibt keine Cargo-Pakete, Rust-Standardbibliothek oder eigenständigen ARM64-Binärdateien aus diesem Compiler. Die LumaScript-Funktion bleibt erhalten. Erstelle in **LumaFLY → Aufgaben → LumaScript** eine Vorlage und öffne die gespeicherte Markdown-App im Hauptordner über **Code → Starten**.

### GitHub

Die **vollständige Mac-App ab 0.10.1** ergänzt zwei Terminalbefehle. Der [Update-Dienst](update/README.md#deutsch) liefert nur den Gast. Die Übertragung benötigt die Git-Installation auf dem Mac und für Schreibzugriffe einen passenden [GitHub-Zugang für HTTPS](https://docs.github.com/en/get-started/git-basics/about-remote-repositories) im macOS-Schlüsselbund. Eigene Git-Helfer, SSH-URLs und die Anmeldung der GitHub CLI werden nicht übernommen. Die App muss bereits einmal eingerichtet sein. Schließe vor jedem Transfer die VM und entsperre das LumaFS-Laufwerk auf Aufforderung im Terminal. Gib keine Zugangsdaten als Befehlsargumente ein.

**Ein bestehendes Projekt holen** · Ersetze `OWNER/REPO` durch ein GitHub-Repository mit einem passenden `main` und `Kopie` durch einen freien Ordnernamen.

```sh
LUMA=/Applications/LumaOS.app/Contents/MacOS/LumaOS
"$LUMA" --github pull OWNER/REPO Kopie
```

Der Befehl legt einen **neuen Ordner** mit dem aktuellen Stand und der Commit-ID der Basis an. Ein vorhandener Ordner bleibt unverändert. Die ältere Git-Historie bleibt beim Remote. Öffne die Dateien in Luma Code, bearbeite sie und erstelle einen Commit.

**Änderungen veröffentlichen** · Wähle **Git → Export**. Übernimm den angezeigten Bundle-Namen genau, etwa `Repo1.bundle` oder `R1-1.bundle`. Beende die VM. Prüfe den Empfänger und gib auf dem Mac folgenden Befehl für das gewünschte Repository ein.

```sh
LUMA=/Applications/LumaOS.app/Contents/MacOS/LumaOS
"$LUMA" --github push OWNER/REPO Repo1.bundle
```

Ein neu angelegtes Luma-Projekt braucht ein vorhandenes Ziel ohne `main`, beispielsweise ein leeres GitHub-Repository. Ein abgerufenes Projekt setzt die entfernte Historie fort. Der Push akzeptiert nur einen neuen Branch oder einen [Fast-Forward](https://git-scm.com/docs/git-push). Bei auseinanderlaufenden Änderungen hole den aktuellen Stand unter einem neuen Namen und übernimm deine Änderungen manuell. Es gibt weder automatische Merges noch erzwungene Pushes.

**Datenschutz** · Der Export enthält auch frühere lokale Fassungen. Prüfe alle Dateien und den Verlauf vor dem Push. Während der Übertragung liegen entschlüsselte Git-Objekte in einem privaten temporären Mac-Ordner. Der Starter entfernt ihn bei regulärem Ende und behandelten Fehlern. Ein harter Prozessabbruch kann Reste hinterlassen. Die GitHub-Anmeldung bleibt auf dem Mac. Der Gast startet für den Transfer ohne Netzwerk.

### Grenzen und Speicherung

- Je Projekt 1 bis 8 reguläre UTF-8-Textdateien mit je höchstens 4096 Byte, ohne Unterordner, Symlinks oder ausführbare Dateimodi. Namen beginnen mit einem ASCII-Buchstaben oder einer Ziffer, dürfen zusätzlich Punkt, Bindestrich und Unterstrich enthalten und haben höchstens 15 Zeichen. Kein abschließender Punkt. Groß- und Kleinschreibung allein unterscheidet keine zwei Dateinamen.
- Bis zu 32 lokale Commits auf `main` mit bis zu 64 druckbaren ASCII-Zeichen als Nachricht. Status und Diff sind begrenzte Vorschauen. Das große LumaOS-Repository selbst passt nicht in ein solches Projekt.
- Ein Projekt entsteht durch **Neues Projekt** oder **pull**. Ein gewöhnlicher Ordner wird beim Öffnen einer einzelnen Datei nicht automatisch versioniert. Die Journale im Hauptordner heißen `P<Nummer>-<Generation>.lg` für Projekte und `G<Nummer>-<Generation>.lg` für einzelne Dokumente. Behalte sie mit dem Laufwerk. Löschen oder Umbenennen trennt die Historie.
- Das [Git-Bundle v2](https://git-scm.com/docs/bundle-format) eines neuen Projekts lässt sich direkt klonen. Bei einem abgerufenen Projekt ist das Bundle inkrementell und setzt die ursprüngliche Commit-ID voraus. Die Commit-Identität verwendet eine lokale Platzhalteradresse. Die [Codex-Projektfreigabe](linux/Codex.md) hat eigene Zugriffsrechte.

## English

Press **Ctrl+E → Project** to create a folder with `main.rs`. Add `score.rs` and use the [two-file example](#das-erste-projekt) above. **Ctrl+S** saves a file, **Ctrl+F** opens the project panel and **Run** compiles the selected Rust entry point and its modules. The [built-in compiler](Rust.md) generates bounded VM bytecode for a Rust subset. Cargo, the standard library and native binary emission are outside this preview. Existing [LumaScript](LumaScript.md#english) apps still run from named Markdown documents at the root. Reopen a project through Files with **F4**.

A project holds 1–8 regular UTF-8 files of up to 4096 bytes each, with no subfolders or executable modes. Use unique ASCII names of 1–15 characters starting with a letter or digit, followed by letters, digits, dots, underscores or hyphens. No trailing dot or case-only duplicates. The LumaOS repository itself is larger than these limits. Use **Git** to review and commit all saved files together. Up to 32 linear local commits on `main` with 64 printable ASCII bytes per subject. Diff and draft restore apply to the selected file. Keep the encrypted drive and its root-level `.lg` journals together.

### GitHub transfer

Install the **full Mac app 0.10.1 or later** for the host commands. A guest update alone supplies the new IDE and compiler. Set up the app once, close the VM before each transfer, and unlock LumaFS when prompted. The launcher uses macOS Git over HTTPS and the `osxkeychain` helper. Custom Git settings and GitHub CLI sessions are not inherited. Substitute your own repository, new folder name and exact bundle name.

```sh
LUMA=/Applications/LumaOS.app/Contents/MacOS/LumaOS
"$LUMA" --github pull OWNER/REPO Copy
# Open the app, edit, save, commit, select Git → Export, then quit.
"$LUMA" --github push OWNER/REPO Repo1.bundle
```

Pull creates a **new** project at the current tip of `main`. Its Git ID becomes the first local commit’s parent. The earlier history stays remote. Bundles for these projects require that base commit. Newly created projects export complete bundles and can start an empty repository. Only branch creation and fast-forward pushes are supported. Resolve divergence manually in a fresh pull. No merge or force push. Review all revisions before publishing. Temporary decrypted files on the Mac are removed during normal cleanup but can remain after a forced termination. The guest has no network interface during transfer.

### Tests

Run from `Kernel/` on a Mac with the development tools installed. These commands exercise an isolated guest disk and local bare Git repository. The tests do not send commits to GitHub.

```sh
sh build.sh
sh macos/build.sh
python3 -B test_code.py
python3 -B test_code_projects.py
python3 -B test_code_github.py
rustc --edition=2021 --test -O test_git_trees.rs -o build/test-trees
build/test-trees
rustc --edition=2021 --test -O macos/main.rs -o build/launcher-tests
build/launcher-tests --include-ignored github::tests --skip local_transfer
```
