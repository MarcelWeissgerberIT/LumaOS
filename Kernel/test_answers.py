"""Lokaler HTTPS-Rundlauf der originalen Codex CLI für ask, edit und agent.

Benötigt das bereits geprüfte ELF aus linux/fetch_codex.py, die normale
Build-Umgebung, QEMU, Git, Node und OpenSSL. Keine Anmeldung an einem Dienst.
Das temporäre Gastabbild kennt für diese Sitzungen nur die Testgegenstelle.
"""
import argparse
import contextlib
import io
import json
import os
from pathlib import Path
import secrets
import select
import shutil
import subprocess
import sys
import tempfile
from unittest.mock import patch

import boot
import codex
import codex_changes
import codex_tree
import codex_workspace
import launch
from linux import fetch_codex
from test_tree_shell import fixture


ROOT = Path(__file__).resolve().parent
HOST = 'model.luma.invalid'
QUERY = codex.QUERY.replace('--ignore-user-config', f'-c openai_base_url=https://{HOST}/v1')

# Nur die Testgegenstelle erzeugt die SSE-Ereignisse. Ohne passenden
# Benutzertext und exakten Bearer-Wert gibt sie keine Antwort aus.
SERVER = r"""
const fs = require('fs'), https = require('https')
const t = JSON.parse(fs.readFileSync(0, 'utf8'))
let step = 0
const server = https.createServer({
  key: fs.readFileSync('key.pem'), cert: fs.readFileSync('cert.pem'),
  minVersion: 'TLSv1.3', maxVersion: 'TLSv1.3', ALPNProtocols: ['http/1.1']
}, (req, res) => {
  const reject = code => {res.writeHead(code, {'Connection': 'close'}); res.end()}
  if (req.url.split('?')[0] !== '/v1/responses') return reject(404)
  if (req.method !== 'POST' || req.socket.servername !== t.host ||
      req.headers.host !== t.host || req.headers.authorization !== 'Bearer ' + t.key)
    return reject(403)
  const chunks = []
  let size = 0
  req.on('data', chunk => {
    size += chunk.length
    if (size > 1024 * 1024) return req.destroy()
    chunks.push(chunk)
  })
  req.on('end', () => {
    let prompt, request
    try {
      request = JSON.parse(Buffer.concat(chunks).toString('utf8'))
      prompt = JSON.stringify(request.input.filter(m => m.role === 'user'))
    } catch {return reject(400)}
    const commands = ['cat src/a.txt', 'append src/a.txt ' + t.suffix,
                      'git diff src/a.txt', 'cat docs/a.txt']
    const kind = step < 2 ? ['ask', 'edit'][step] : step <= commands.length + 2 ? 'agent' : null
    if (!kind || JSON.stringify(request).includes(t.blocked) || (step <= 2 && !prompt.includes(t[kind])) ||
        prompt.includes(t.before) !== (kind === 'edit')) return reject(422)
    if (step === 2 && (JSON.stringify(request).includes(t.readToken) ||
        !request.tools?.some(ns => ns.name === 'mcp__luma' &&
                              ns.tools?.some(fn => fn.name === 'lsh')))) return reject(422)
    if (step >= 3) {
      const out = request.input.find(i => i.type === 'function_call_output' &&
                                          i.call_id === 'call_luma_' + (step - 1))
      const check = ['exit 0\n' + t.readToken, 'exit 0\nOK', '+' + t.suffix, 'User declined'][step - 3]
      const output = Array.isArray(out?.output) ? out.output.map(i => i.text).join('\n') : out?.output
      if (typeof output !== 'string' || !output.includes(check)) return reject(422)
      if (step === 5 && !output.includes('-Indexzeile')) return reject(422)
    }
    fs.appendFileSync('received', kind + '\n')
    const n = step++, id = 'resp_' + n
    const text = kind === 'ask' ? t.answer : kind === 'agent' ? t.reply :
      JSON.stringify({changes:[{index:0, text:t.after}]})
    const command = commands[n - 2]
    const msg = command ?
      {type:'function_call', name:'lsh', namespace:'mcp__luma', call_id:'call_luma_' + n,
       id:'fc_' + n, arguments:JSON.stringify({command}), status:'completed'} :
      {type:'message', id:'msg_' + n, role:'assistant', status:'completed',
       content:[{type:'output_text', text, annotations:[]}]}
    const events = [
      {type:'response.created', response:{id, object:'response', status:'in_progress', output:[]}},
      {type:'response.output_item.added', item:{...msg, ...(command ? {arguments:''} : {content:[]}),
                                               status:'in_progress'}, output_index:0},
      command ? {type:'response.function_call_arguments.delta', item_id:msg.id,
                 output_index:0, delta:msg.arguments} :
                {type:'response.output_text.delta', item_id:msg.id, output_index:0, content_index:0, delta:text},
      {type:'response.output_item.done', item:msg, output_index:0},
      {type:'response.completed', response:{id, status:'completed', output:[msg],
                                           usage:{input_tokens:2, output_tokens:3, total_tokens:5}}}
    ]
    const body = events.map((e, i) => 'event: ' + e.type + '\ndata: ' +
      JSON.stringify({...e, sequence_number:i}) + '\n\n').join('')
    res.writeHead(200, {'Content-Type':'text/event-stream', 'Content-Length':Buffer.byteLength(body),
                        'Connection':'close'})
    res.end(body)
  })
})
server.on('upgrade', (req, socket) => {
  socket.end('HTTP/1.1 426 Upgrade Required\r\nConnection: close\r\nContent-Length: 0\r\n\r\n')
})
server.listen(0, '127.0.0.1', () => console.log(server.address().port))
"""


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


@contextlib.contextmanager
def server(tmp, sample):
    env = {'PATH': os.environ['PATH'], 'HOME': str(tmp)}
    subprocess.run(['openssl', 'req', '-new', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', 'key.pem', '-out', 'cert.pem', '-days', '1',
                    '-subj', '/CN=' + HOST, '-addext', 'subjectAltName=DNS:' + HOST,
                    '-addext', 'basicConstraints=critical,CA:FALSE',
                    '-addext', 'keyUsage=critical,digitalSignature',
                    '-addext', 'extendedKeyUsage=serverAuth'],
                   cwd=tmp, env=env, check=True, stderr=subprocess.PIPE, timeout=30)
    with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as node:
        try:
            node.stdin.write(json.dumps(sample).encode('ascii'))
            node.stdin.close()
            require(select.select([node.stdout], [], [], 10)[0], 'Lokaler TLS-Start abgelaufen.')
            port = int(node.stdout.readline())
            require(0 < port <= 65535, 'Ungültiger lokaler TLS-Port.')
            yield port
            require(node.poll() is None, 'Lokale TLS-Gegenstelle unerwartet beendet.')
        finally:
            node.terminate()
            try:
                node.wait(timeout=5)
            except subprocess.TimeoutExpired:
                node.kill()


def build(tmp, port):
    # Keine Rekursion über Daten, bestehende Builds oder fremde Projekte.
    dest = tmp / 'Kernel'
    files = [ROOT / f for f in (
        'build.sh', 'build_program.sh', 'virt.ld', 'program.ld', 'virt.S', 'cpu.S', 'user.S',
        'weights.inc', 'intent.inc', 'intent_weights.inc', 'ipc.inc', 'llm/model.bin', 'llm/model-en.bin', 'locales/entry.rs',
        'linux/shell/build.sh', 'linux/shell/start.S', 'locales/compile.py',
        'macos/viewport.rs', 'macos/screen.rs', 'llm/fly-model.bin', 'llm/script-model.bin', 'llm/search-model.bin')]
    for folder in ('locales', *('locales/' + code for code in launch.selection.LANGUAGES)):
        source = ROOT / folder
        require(source.resolve() == source, 'Verlinktes Quellverzeichnis.')
        files.extend(source.glob('*.json'))
    for folder in ('', 'agent', 'apps', 'apps/browser', 'apps/browser/assets',
                   'apps/browser/css', 'apps/browser/forms', 'apps/browser/image',
                   'apps/browser/layout', 'apps/javascript', 'browser', 'browser/authenticator',
                   'crypto', 'desktop', 'fs', 'linux', 'linux/shell', 'llm', 'llm/gguf',
                   'net', 'net/tls', 'rust_compiler', 'rust_compiler/compile', 'tasks',
                   'vault', 'vault/lumadb', 'wifi'):
        source = ROOT / folder
        require(source.resolve() == source, 'Verlinktes Quellverzeichnis.')
        files.extend(source.glob('*.rs'))
    budget = 8 << 20
    for source in files:
        require(source.resolve() == source and source.is_file(), 'Ungültige Testquelle.')
        budget -= source.stat().st_size
        require(budget >= 0, 'Grenze für temporäre Quellkopie überschritten.')
        path = dest / source.relative_to(ROOT)
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, path)

    def adapt(name, replacements):
        path = dest / name
        text = path.read_text(encoding='utf-8')
        for old, new, count in replacements:
            require(text.count(old) == count, 'Unbekannter Quellstand für ' + name)
            text = text.replace(old, new)
        path.write_text(text, encoding='utf-8')

    # QEMU-Usernet erreicht Host-Loopback über 10.0.2.2. Keine DNS-Anfrage,
    # kein zweites Ziel. Die CLI prüft das Zertifikat weiterhin selbst.
    adapt('net/wire.rs', [
        ('api.openai.com', HOST, 1),
        ('remote: 443,', f'remote: {port},', 2),
        ('let ip = dns::resolve(host, len);', 'if id != 1 { return 0; } let ip = 0x0a000202u64;', 1),
        ('if !public(ip) ||', 'if ip != 0x0a000202 || public(ip) ||', 1)])
    adapt('linux/session.rs', [
        ('api.openai.com', HOST, 1),
        (codex.QUERY, QUERY, 1),
        ('[mcp_servers.luma]', rf'openai_base_url = \"https://{HOST}/v1\"\n[mcp_servers.luma]', 1),
        (r'PWD=/project\0', rf'PWD=/project\0OPENAI_BASE_URL=https://{HOST}/v1\0'
         r'CODEX_CA_CERTIFICATE=/etc/ssl/certs/ca-certificates.crt\0', 1)])
    subprocess.run(['sh', 'build.sh'], cwd=dest, check=True, stdout=subprocess.PIPE)
    return dest / 'build/kernel.elf'


def exercise(tmp, elf, sample):
    disk = tmp / 'test.img'
    password = secrets.token_hex(24)

    def unlock(_):
        return password

    def run(*args, **kwargs):
        return codex.start(codex.options().parse_args(args), disk, unlock, **kwargs)

    install = launch.options(True).parse_args(['--install-app', str(elf), '--name', 'codex'])
    launch.start(install, disk, unlock)
    require(run('login', prompt=lambda: sample['key']) == 0, 'Testanmeldung fehlgeschlagen.')
    answer = []
    status = run('ask', '--online', question=lambda _: sample['ask'], display=answer.append)
    require(status == 0 and len(answer) == 1 and answer[0].strip() == sample['answer'],
            'Die Antwort aus ask stimmt nicht überein.')

    demo = tmp / 'sample.txt'
    before = sample['before'].encode('ascii')
    after = sample['after'].encode('ascii')
    demo.write_bytes(before)
    original = demo.stat()
    approved = False

    def approve(target, data):
        nonlocal approved
        require(not approved and target.path == str(demo) and target.before == before
                and data == after and demo.lstat().st_ino == original.st_ino
                and demo.read_bytes() == before, 'Unerwartete Freigabe im Test.')
        approved = True
        return True

    with patch.object(codex_changes, '_ask', approve), \
            patch.object(sys.stdin, 'isatty', return_value=True), \
            patch.object(sys.stdout, 'isatty', return_value=True):
        status = run('edit', '--online', '--write', str(demo), question=lambda _: sample['edit'])
    require(status == 0 and approved and demo.read_bytes() == after,
            'Die Änderung aus edit stimmt nicht überein.')

    root, _, _ = fixture(tmp)
    (root / 'docs/a.txt').write_text(sample['blocked'], encoding='utf-8')
    demo = root / 'src/a.txt'
    before = (sample['readToken'] + '\n').encode()
    after = before + (sample['suffix'] + '\n').encode()
    demo.write_bytes(before)
    original = demo.stat()
    approved = False
    pending = ['cat src/a.txt', 'append src/a.txt ' + sample['suffix'], 'git diff src/a.txt', 'cat docs/a.txt']
    shown = []

    def authorize(command):
        require(pending and pending.pop(0) == command and demo.read_bytes() == before,
                'Unerwartete Shell-Anfrage oder vorzeitige Übernahme.')
        return command != 'cat docs/a.txt'

    inp, out = io.StringIO('ja\n'), io.StringIO()
    with patch.object(sys, 'stdin', inp), patch.object(sys, 'stdout', out), \
            patch.object(inp, 'isatty', return_value=True), patch.object(inp, 'fileno', return_value=0), \
            patch.object(out, 'isatty', return_value=True), patch.object(codex_tree.termios, 'tcflush'), \
            patch.object(codex_workspace, 'approve', authorize), patch.object(codex_changes, '_ask', approve):
        status = run('agent', '--online', '--project', str(root), '--git', '--write', 'src/a.txt',
                     question=lambda _: sample['agent'], display=shown.append)
    require(status == 0 and not pending and approved and demo.read_bytes() == after and
            len([s for s in shown if s.startswith('lsh · Status 0')]) == 3 and
            sample['reply'] in [item.strip() for item in shown], 'Rundlauf durch lsh fehlgeschlagen.')
    require((tmp / 'received').read_bytes() == b'ask\nedit\n' + b'agent\n' * 5,
            'Unerwartete Anfragen.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?', default=fetch_codex.DEST)
    elf = parser.parse_args().elf
    require(QUERY != codex.QUERY and len(QUERY) <= 127, 'Unbekannter CLI-Aufruf.')
    with elf.open('rb') as stream:
        fetch_codex.verify_elf(stream)
    sample = {name: name + '_' + secrets.token_hex(16)
              for name in ('ask', 'edit', 'answer', 'before', 'after', 'agent', 'readToken', 'suffix', 'reply', 'blocked')}
    sample.update(host=HOST, key='sk-MOCK-' + secrets.token_hex(25))
    sample['after'] += '\n'
    with tempfile.TemporaryDirectory(prefix='luma-answers-') as name:
        tmp = Path(name).resolve()
        with server(tmp, sample) as port:
            kernel = build(tmp, port)
            machine = boot.machine

            def isolated(*args, **kwargs):
                kwargs['kernel'] = kernel
                return machine(*args, **kwargs)

            with patch.object(boot, 'machine', isolated), patch.object(launch, 'KERNEL', kernel), \
                    patch.object(launch, 'ROOT', tmp / 'Kernel'), \
                    patch.dict(codex.COMMANDS, {'ask': (7, QUERY), 'edit': (7, QUERY)}), \
                    patch.object(codex, 'certificate_bundle', (tmp / 'cert.pem').read_bytes):
                exercise(tmp, elf, sample)
    print('ANSWERS PASS · Originale CLI im Gast, lokales TLS 1.3, ask, edit, agent mit cat, append, git diff und Ablehnung in lsh.')


if __name__ == '__main__':
    main()
