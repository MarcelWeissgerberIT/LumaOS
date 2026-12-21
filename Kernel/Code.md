# Luma Code

[Deutsch](#deutsch) · [English](#english) · [LumaScript](LumaScript.md) · [Git](git_bundle.rs)

## Deutsch

Öffne **Luma Code** mit **Strg+E** oder über **Notizen → Code**. Die beiden Ansichten verwenden denselben Entwurf. Die Umgebung läuft im isolierten Editorprozess des ARM64-Gasts. Du brauchst weder ein Git-Programm im Gast noch einen Cloud-Zugang.

![Luma Code mit einer ausführbaren Markdown-App](../Desktop/LumaCode.png)

1. Wähle in **LumaFLY → Aufgaben → LumaScript** die Zählervorlage. Vergib einen Namen, etwa `Ember`, und öffne den Quelltext. Alternativ öffne eine bestehende kleine Markdown-Datei in Dateien.
2. Wähle **Code**. Bearbeite die Datei mit dem Editor und speichere mit **Strg+S**. Mit **Starten** öffnet sich die gespeicherte LumaScript-App in einem eigenen Fenster. Sie muss als benannte Markdown-Datei im Hauptordner liegen. Automatisierungen benötigen weiterhin die Vorschau in LumaFLY.
3. Unter **Git** siehst du den Status der Datei. Gib eine Commit-Nachricht ein und drücke die Eingabetaste. Ändere einen Wert im Quelltext und prüfe unter **Diff** die markierten Zeilen. Speichere und erstelle einen zweiten Commit.
4. Wähle unter **Verlauf** einen Commit und **Als Entwurf**. Erst das Speichern verändert die Arbeitsdatei. Ein bereits geänderter Entwurf bleibt geschützt.
5. Mit **Export** entsteht in Dateien ein Git-Bundle mit der gesamten Historie dieses Dokuments, bei zwei Commits zum Beispiel `Repo2.bundle`. Teile es nur mit Personen, die auch frühere Fassungen lesen dürfen.

![Zwei lokale Commits für Lesen.md](../Desktop/LumaCode-Git.png)

### Umfang in 0.10.0

Ein Dokument ist ein eigenständiges Projekt mit einem Branch `main`, höchstens 32 Commits, je 4096 Byte Quelltext und 64 druckbaren ASCII-Zeichen als Nachricht. Diff zeigt einen begrenzten Ausschnitt. Bei langen Änderungen vergleiche die vollständigen Dateien aus dem Bundle. Die Historie liegt im verschlüsselten LumaFS als Datei `G<Nummer>-<Generation>.lg`. Sie bleibt an die Datei gebunden, wenn du diese umbenennst. Löschen oder Umbenennen der Historie trennt sie vom Dokument. Sichere das Laufwerk vor Änderungen.

Diese erste Umgebung führt LumaScript aus. Ein Compiler für Rust im Gast, projektübergreifende Commits, Remote-Zugriffe, Branchwechsel und Merges gehören noch nicht dazu. Die [Shell-Ansicht für freigegebene Codex-Projekte](linux/Codex.md) hat getrennte Zugriffsrechte.

## English

Press **Ctrl+E** or choose **Notes → Code** on a small Markdown document. Edit and save with **Ctrl+S**. Run a saved [LumaScript](LumaScript.md#english) app in the root directory to open its own window. Use the Studio preview for automations. Git status, a compact diff, commits, history, restoring as an unsaved draft and export work locally on the encrypted guest volume.

Each Markdown file is a separate single-branch project with at most 32 revisions of 4096 bytes each and printable ASCII subjects of up to 64 bytes. LumaFS holds the append-only revision records in a separate `.lg` file. Keep that file with the encrypted volume. The guest reconstructs standard Git blobs, trees and parent-linked commits with stable IDs. Author and committer use a local placeholder address. SHA-1 is used for Git v2 interoperability only. The [bundle writer](git_bundle.rs) emits a complete [Git bundle v2](https://git-scm.com/docs/bundle-format) with `HEAD` and `refs/heads/main`. Bundles include old source revisions. No remote, merge or multi-file operations are provided.

### Export to a Mac

Close the VM first. Adjust the bundle name to match the one shown in Files. The exported file on the Mac contains plaintext history. These optional host commands use Git only to read a bundle which the guest already created.

```sh
cd /Applications/LumaOS.app/Contents/Resources/Kernel
python3 -B launch.py --export-file Repo2.bundle --to "$HOME/Downloads/Repo2.bundle"
cd "$HOME/Downloads"
git clone ./Repo2.bundle Luma-Checkout
git -C Luma-Checkout fsck --strict
git -C Luma-Checkout log --oneline
```

From a built checkout, run `python3 -B test_code.py` in `Kernel/`. The offline test uses a disposable encrypted drive, a real ARM64 guest and the host Git reader to check the exported contents, history and branch.
