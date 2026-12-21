# Translating LumaOS

English · [Deutsch](README.de.md)

The [English catalog](en/shell.json) defines the keys. Use the same keys in the [German catalog](de/shell.json). A missing German entry falls back to English. Extra keys, duplicate keys, invalid characters and messages that exceed the guest's buffer limits fail the build. Published catalogs are checked for full coverage in both languages.

For example, the [shell](../linux/shell/main.rs) reports a failed search with a named reference.

```rust
say!(shell::SEARCH_FAILED.ptr());
```

```json
{
  "SEARCH_FAILED": "Search failed.\n"
}
```

Use uppercase English keys with underscores. Preserve significant whitespace, newline conventions, placeholders and command examples. Check how a translated label fits in the smallest window.

| English | German | Purpose |
|---|---|---|
| [desktop](en/desktop.json) | [desktop](de/desktop.json) | Window titles, app search, Luma, Notes, System and Help |
| [files](en/files.json) | [files](de/files.json) | File manager and dialogs |
| [web](en/web.json) | [web](de/web.json) | Browser, tabs and local HTML |
| [agent](en/agent.json) | [agent](de/agent.json) | Replies, jobs and project templates |
| [phrases](en/phrases.json) | [phrases](de/phrases.json) | Command grammar and its checks in the kernel |
| [console](en/console.json) | [console](de/console.json) | Terminal messages and suggestions |
| [commands](en/commands.json) | [commands](de/commands.json) | Interactive app console commands |
| [shell](en/shell.json) | [shell](de/shell.json) | Project shell and Git output |
| [summe](en/summe.json) | [summe](de/summe.json) | Example program diagnostics |
| [boot](en/boot.json) | [boot](de/boot.json) | Standalone Apple boot screen |
| [launcher](en/launcher.json) | [launcher](de/launcher.json) | Host launcher prompts |

When changing a phrase, update the matching quick action and help text. Exercise the actual command in the guest. The app launcher and kernel share a fixed [batch protocol](wire.json). [Disk names](storage.json) and [test vectors](fixtures.json) also stay identical across languages. Keep those three files out of translation catalogs.

## How it works

The host [compiler](compile.py) validates UTF-8 JSON files with the Python standard library. It emits Rust constants under `build/text/`. The kernel, desktop apps and project shell use [Entry](entry.rs) to select a read-only NUL-terminated string with `.ptr()` and its byte count excluding the terminator with `.len()`. The guest never parses JSON. Desktop labels use Latin-1, HTML and shell output use UTF-8, and Luma's command interface uses printable ASCII.

The launcher suggests a first language from local macOS preferences or the POSIX locale. A raw guest boots in English. A confirmed choice is stored beside the VM disk in a separate `.language` file after unlock. It contains only `en` or `de`. You can override it at launch with `--language en`, `--language de` or `--language auto`. A choice made in System or at the Luma console updates the saved preference.

The kernel passes a numeric language ID on every desktop event and planner request. New ELF processes get `LUMA_LANG` in their guest environment. Running tasks keep their original generation language. The [local models](../llm/README.md) and command grammar are language-specific. A third language would need additional language selection logic, grammar tests, font coverage and a suitable model.

## Build and verify

Run these commands from `Kernel`.

```sh
sh build.sh
sh linux/examples/build.sh
python3 -B test_locales.py
python3 -B test_languages.py
python3 -B test_agent_languages.py
python3 -B test_shell.py
python3 -B verify.py --boot
```

The shell fingerprint is rebuilt with the kernel. For a previously installed copy of `lsh` follow the [update instructions](../linux/Codex.md). The separate Apple target uses a build-time language. Use `sh apple/build.sh` for English, or `LUMA_LANG=de sh apple/build.sh` and `LUMA_LANG=de python3 -B apple/test.py` for German. The standalone [console lab](../../Labor/Konsole/README.md) has its own catalogs.
