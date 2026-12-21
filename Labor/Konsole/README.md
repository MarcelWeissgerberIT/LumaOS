# LumaOS agent console lab

English · [Deutsch](README.de.md)

Open [Agentenkonsole.html](../../Agentenkonsole.html) locally in a browser with JavaScript and WebAssembly enabled. This offline demo runs on the development machine. Its graphical views and embedded terminal share a Rust state machine. You can also build a separate terminal program with the same logic. Neither program is linked into the kernel.

English is the default. Choose **Deutsch** in the browser header or type `lang de` in either terminal. Use `lang en` to switch back. Switching languages keeps pending requests, app counters and the current diagnosis. Past terminal output and log entries stay in their original language. **Restart** clears the demo session and keeps the selected language. Reopening the file starts a fresh English session.

## Try it

| View | Commands and behavior |
|---|---|
| System agent | `diagnose`, `preview`, then `send 23` or `deny 23`. Use `stop system` to stop the agent. |
| Project | `inspect 17`, `allow 17`, `inspect 18`, then `allow 18` or `deny 18`. Cancel with `stop atlas`. |
| Browser | View a sample file, a local guide and the app studio. The file version reflects your decision on the proposed change. |
| App studio | `app new Builds`, `app preview`, `app add`, `app install`, `app open`, `app add`, `app close`, `app open`, `app remove`. |
| Terminal | `status`, `audit`, `help`, `lang de`, `lang en`. The native terminal also accepts `exit`. |

All roles, substitutions and scenarios use fictional sample data. The demo has no inference, host control, web requests or automatic personal data detection. Its log keeps up to 64 events in memory. It provides no tamper protection or security boundary.

## Edit the catalogs

The terminal and WebAssembly share [locales/en.inc](locales/en.inc) and [locales/de.inc](locales/de.inc). Rust validates the named placeholders in both languages at build time. Keep command spellings unchanged in help text.

Browser labels are in [locales/web.en.json](locales/web.en.json) and [locales/web.de.json](locales/web.de.json). Missing German labels fall back to English when the page is packaged. Preserve the order and dimensions of state arrays. Keep system headings and messages on one line each because the UI reads `system` and `app status` line by line.

## Build and test

Run these commands here with a recent Rust compiler. Tested with rustc 1.100.1 on ARM64 macOS. The lab uses the standard library. The browser build additionally requires Rust's `wasm32-unknown-unknown` target and Python 3. The final step replaces the HTML file at the project root. Rerun just that step for changes to browser labels. Rebuild both binaries after changes to the Rust catalogs.

```sh
rustc --edition 2021 --test main.rs -o tests
./tests
rustc --edition 2021 -O main.rs -o Agentenkonsole
./Agentenkonsole
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib \
  -C opt-level=z -C panic=abort -C strip=symbols web.rs -o console.wasm
python3 pack.py console.wasm ../../Agentenkonsole.html
```

The WebAssembly module imports no host functions. The interface uses text and standard controls. Future icons and other visual assets are reserved for Higgsfield.
