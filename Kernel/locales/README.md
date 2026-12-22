# LumaOS language packs

English · [Deutsch](README.de.md)

## Choose a language

All six languages are built into the desktop and Luma console. Press **F3**, open **Language** (the third tab in **System**) and click a language or press its key. In the interactive Luma console, enter the corresponding `lang` command. The change takes effect immediately.

| Catalog | Language | Key in the Language tab | Luma console |
|---|---|---|---|
| [en](en/) | English | E | `lang en` |
| [de](de/) | Deutsch | D | `lang de` |
| [zh](zh/) | 简体中文 (Simplified Chinese) | Z | `lang zh` |
| [fr](fr/) | Français | F | `lang fr` |
| [it](it/) | Italiano | I | `lang it` |
| [fi](fi/) | Suomi | S | `lang fi` |

On first launch the desktop uses the detected macOS or POSIX language. The interactive terminal [launcher](selection.py) suggests this language. Confirm with Enter, or type the number or code of another language. After unlocking the disk, the launcher saves the code in a separate `.language` file beside the VM disk. Desktop and Luma console changes update this preference. The kernel defaults to English.

Run all commands below from `Kernel/`. For a single launch, pass a language code or `auto` to detect the host language again. Close the first VM before starting another on the same disk.

```sh
sh Desktop.command --language zh
sh Start.command --language fi
sh Desktop.command --language auto
```

New ELF processes receive the current code in `LUMA_LANG`. Existing files keep their contents. Jobs already submitted keep their generation language.

### Input and model limits

- Luma's command grammar and the interactive app console use ASCII. Follow the examples in the selected language, including spellings without accents. Chinese uses English command words such as `open project` and `list`. The desktop displays the Chinese characters in the bundled catalogs. It has no Chinese input method editor (IME).
- The two bundled [small language models](../llm/README.md) generate text in German for `de` and English for the other five settings. The selected language still controls menus, command responses and project templates.

## Edit a translation

[English](en/) defines the keys in each catalog. Edit the matching UTF-8 JSON file in the language directory. For example, the [project shell](../linux/shell/main.rs) uses a named reference.

```rust
say!(shell::SEARCH_FAILED.ptr());
```

Its value in [en/shell.json](en/shell.json) is

```json
{
  "SEARCH_FAILED": "Search failed.\n"
}
```

| File | Text or behavior |
|---|---|
| [desktop.json](en/desktop.json) | Windows, app search, Luma, Notes, System and Help |
| [files.json](en/files.json) | File manager and dialogs |
| [web.json](en/web.json) | Browser, tabs and local HTML |
| [agent.json](en/agent.json) | Agent replies, jobs and project templates |
| [fly.json](en/fly.json) | [LumaFLY](../LumaFLY.md) commands, memory and scheduling. English commands such as `fly agenda` work in all six languages alongside localized commands. |
| [phrases.json](en/phrases.json) | Planner grammar and kernel checks |
| [console.json](en/console.json) | Terminal messages and suggestions |
| [commands.json](en/commands.json) | Interactive app console commands |
| [shell.json](en/shell.json) | Project shell and Git output |
| [summe.json](en/summe.json) | Example program diagnostics |
| [boot.json](en/boot.json) | Standalone Apple boot screen |
| [launcher.json](en/launcher.json) | Host launcher prompts and help |

- Keep keys identical across all six directories. For new messages, use uppercase English keys with digits and underscores, starting with a letter. The suffixes `_RAW` and `_LEN` are reserved. Missing entries fall back to English during development. Published packs should cover every key.
- Preserve placeholders, significant spaces, line endings, paths, flags and protocol tokens. When changing a phrase, update its quick action and help text and try the command in the guest. Keep [disk names](storage.json), [wire protocol](wire.json) and [test vectors](fixtures.json) outside translation catalogs.
- Check **encoded bytes** and available screen space. Desktop, file and web labels allow 104 bytes, local HTML pages 8192, agent entries 256, phrases 128 and app console commands 133. A Chinese character usually takes three UTF-8 bytes and two monospaced cells. Check the smallest window.
- [registry.json](registry.json) assigns language IDs by position. Keep the order stable, especially English at 0 and German at 1. Each entry has a unique two-letter code, native display name and shortcut.

The [catalog compiler](compile.py) uses the Python standard library on the host. It checks for duplicate and unknown keys, invalid characters and byte limits, then generates Rust constants in `build/text/`. The guest reads the embedded strings directly. [Entry](entry.rs) provides `.ptr()` for a NUL-terminated string and `.len()` for its byte count excluding the terminator.

Fields prefixed with `OBS_` in `fly.json` contain lowercase ASCII phrases separated by `|`. For learning, the kernel checks the phrases as well as the model category. Test new examples using `python3 -B test_fly_learning.py` from `Kernel`.

## Fonts

The guest reads UTF-8. [LumaOS Han](../../Desktop/fonts/README.md) contains a subset of GNU Unifont 18.0.02 under the [SIL Open Font License 1.1](../../Desktop/fonts/OFL-1.1.txt). The bitmap data ships in [han.hex](../../Desktop/fonts/han.hex) and [unifont.rs](../unifont.rs). Ordinary builds require no font download or font library.

When the set of characters above U+00FF changes in the guest catalogs or language names, obtain the source archive listed in the font guide. Regenerate both files with the first command. The second command checks the committed files offline. Keep the font license and copyright notice with the data.

```sh
python3 -B ../Desktop/cjk.py --source /path/to/unifont-18.0.02.hex.gz
python3 -B ../Desktop/cjk.py --check
```

## Build, test and export

Use the [kernel build environment](../README.md) with the ARM64 toolchain and QEMU. Rebuild and restart the VM after changing embedded catalogs. The kernel build updates the shell fingerprint. For an installed copy of `lsh`, follow the [update instructions](../linux/Codex.md).

```sh
sh build.sh
sh linux/examples/build.sh
python3 -B test_locales.py
python3 -B test_packs.py
python3 -B test_languages.py
python3 -B test_agent_languages.py
python3 -B test_shell.py
python3 -B verify.py --boot
```

[test_packs.py](../test_packs.py) switches through all six languages on the desktop. It also creates, searches and reads projects in the terminal. After a restart it checks that the console opens in Finnish and that the original Chinese project text is still readable.

The [Apple boot image](../apple/README.md) uses one language at build time, English by default. Set the same code for building and checking. The test compares simulated framebuffer output under QEMU.

```sh
LUMA_LANG=fr sh apple/build.sh
LUMA_LANG=fr python3 -B apple/test.py
LUMA_LANG=fr python3 -B apple/test_air.py
```

The [export tool](package.py) writes four reproducible source archives to the chosen directory, one each for `zh`, `fr`, `it` and `fi`.

```sh
python3 -B locales/package.py --out build/language-packs
```

Each archive, such as `LumaOS-zh.zip`, includes the LumaOS and [console lab](../../Labor/Konsole/README.md) catalogs, license and instructions. To apply a translation, review the extracted files, merge them into a checkout of LumaOS 0.10.13 with six-language support and rebuild. Selecting an existing language requires no download.
