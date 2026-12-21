"""Pack the offline console, its language catalogs and the local WebAssembly build."""
import base64
import html
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
LANGUAGES = {
    'en': 'English',
    'de': 'Deutsch',
    'zh': '简体中文',
    'fr': 'Français',
    'it': 'Italiano',
    'fi': 'Suomi',
}


def check_shape(value, reference, key):
    """Keep the per-state labels aligned with the state machine."""
    if isinstance(reference, list):
        if not isinstance(value, list) or len(value) != len(reference):
            raise ValueError(f'Unexpected shape for {key}')
        for item, original in zip(value, reference):
            check_shape(item, original, key)
    elif not isinstance(reference, str) or not isinstance(value, str):
        raise ValueError(f'Expected text for {key}')


def pack(wasm):
    src = (ROOT / 'konsole.html').read_text(encoding='utf-8')
    catalogs = {}
    options = []
    for language, name in LANGUAGES.items():
        tag = 'zh-Hans' if language == 'zh' else language
        options.append(f'<option value="{language}" lang="{tag}">{html.escape(name)}</option>')
        path = ROOT / 'locales' / f'web.{language}.json'
        catalog = json.loads(path.read_text(encoding='utf-8'))
        fallback = catalogs.get('en', catalog)
        for key, value in catalog.items():
            check_shape(value, fallback[key], key)
        catalogs[language] = {**fallback, **catalog}

    src = src.replace('%%LANGUAGES%%', '\n'.join(options))

    # The initial HTML also works while WebAssembly is loading or disabled.
    def translated(match):
        return html.escape(catalogs['en'][match[1]])

    src = re.sub(r'data-text="(\w+)">', lambda m: m[0] + translated(m), src)
    src = re.sub(r'data-aria="(\w+)"', lambda m: m[0] + ' aria-label="' + translated(m) + '"', src)
    # A translated string must never be able to close the script element.
    payload = json.dumps(catalogs, ensure_ascii=True).replace('<', r'\u003c')
    encoded = base64.b64encode(wasm).decode('ascii')
    return src.replace('%%MODULE%%', encoded).replace('%%CATALOGS%%', payload)


if __name__ == '__main__':
    data = pack(Path(sys.argv[1]).read_bytes())
    Path(sys.argv[2]).write_text(data, encoding='utf-8')
