"""Packt die lokal kompilierte WebAssembly-Datei ohne externe Abhängigkeiten."""
import base64
import sys
from pathlib import Path
src = Path(__file__).with_name('konsole.html').read_text(encoding='utf-8')
wasm = base64.b64encode(Path(sys.argv[1]).read_bytes()).decode('ascii')
Path(sys.argv[2]).write_text(src.replace('%%MODULE%%', wasm), encoding='utf-8')
