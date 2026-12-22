"""Zunder Fetch API im ARM64-Gast mit zwei lokalen TLS-Testdiensten.

Die Testdaten sind erfunden. Nur die Gegenstelle auf dem Entwicklungsrechner
verwendet Node.js. Die Auswertung vergleicht sichtbare Schrift und GET-Pfade.
"""
from pathlib import Path
import json
import subprocess
import tempfile
import time

import desktop
from test_forms import wait_color
from test_https import certificate
from test_javascript import BASE, MARKS, REF, check, glyphs
from test_system import require
from test_zunder import guest, load, toggle


def page(source):
    return BASE + '<script>const out = document.querySelector("#out");' + source + '</script>'


PAGES = {
    '/ref': REF,
    '/async': page("""async function load() {
        try {
            const r = await fetch('/items?limit=2');
            if (!r.ok) { throw 'http'; }
            const data = await r.json();
            out.textContent = data.label + ' ' + (data.items[1].number + 2);
        } catch (e) { out.textContent = 'Error'; }
    }
    load();
    document.getElementById('inc').onclick = async () => {
        const r = await fetch('/plain');
        const data = await r.text();
        out.innerText = data;
    };"""),
    '/async-failed': page("""const load = async () => {
        try {
            const r = await fetch('/syntax');
            const data = await r.json();
            out.textContent = 'Error';
        } catch (e) { out.textContent = e === 'SyntaxError' ? 'Wert 43' : 'Error'; }
    }; load();"""),
    '/async-cancel': page("""async function load() {
        try {
            const r = await fetch('/never');
            out.textContent = 'Error';
        } catch (e) { out.textContent = e === 'TypeError' ? 'Wert 43' : 'Error'; }
    } load();"""),
    '/async-repeat': page("""async function load() {
        try {
            const r = await fetch('/plain');
            const once = await r.text();
            const twice = await r.text();
            out.textContent = twice;
        } catch (e) { out.textContent = e === 'TypeError' ? 'Wert 43' : 'Error'; }
    } load();"""),
    '/async-http': page("""async function load() {
        try {
            const r = await fetch('/absent');
            if (!r.ok) { throw 'http ' + r.status; }
            out.textContent = 'Error';
        } catch (e) { out.textContent = e === 'http 404' ? 'Wert 43' : 'Error'; }
    } load();"""),
    '/async-invalid': page("""async function load() {
        const r = await fetch('/never');
        if (r.ok) { const next = await fetch('/never'); }
    } load();"""),
    '/dashboard': page("""async function show() {
        const response = await fetch('/items?limit=2');
        const data = await response.json();
        const open = data.items.flatMap(row => row.done ? [] : [row.number]);
        const totals = {points: open.reduce((sum,n) => sum + n,0), adjustment: -data.offset};
        const labels = Object.keys(totals);
        const copy = Object.fromEntries(Object.entries({...totals, title: data.label}));
        if (labels.join() === 'points,adjustment' && Object.hasOwn(copy,'title')) {
            out.textContent = copy.title + ' ' + Object.values(totals).reduce((a,b) => a+b);
        }
    } show();"""),
    '/sequence': page("""async function load() {
        try {
            const endpoint = '/items?limit=2';
            const prefs = {label:'Wert'};
            const r = await fetch(endpoint);
            const data = await r.json();
            const offset = 2;
            const numbers = data.items.filter(item => !item.done).map(item => item.number + offset);
            const count = numbers.join(', ');
            const label = data.label;
            const next = await fetch('/plain');
            const text = await next.text();
            if (text.startsWith('<a>') && data.label === label && data.offset === -2
                && prefs.label === label && endpoint.startsWith('/items') && numbers[0] === 42
                && Array.isArray(data.items) && data.items.at(-1).number === 40) {
                out.textContent = label + ' ' + count;
            }
        } catch (e) { out.textContent = e === 'TypeError' ? 'Wert 43' : 'Error'; }
    } load();"""),
    '/chained': page("""fetch('/items?limit=2')
        .then(r => r.json()).then(data => fetch('/plain'))
        .then(r => r.text()).then(s => out.textContent=s);"""),
    '/home': page(r"""
        let current;
        function read(r) {
            if (!r.ok || r.status !== 200) { throw 'status'; }
            return r.json();
        }
        fetch("./items?limit=2")
          .then(read)
          .then(data => {
              if (data.items.length === 2 && data.items[0].done === true
                  && data.extra === null && data.missing === undefined
                  && data['label'] === 'Wert' && data.icon.length === 2
                  && data.literal === '&amp;' && data.offset === -2) {
                  current = data;
                  return data.items[1].number + 2;
              }
              throw 'json';
          })
          .then(n => out.textContent = `${current.label} ${n}`)
          .catch(() => out.textContent = "Fehler");
        document.getElementById("inc").onclick = () => {
            if (current.items[1].number === 40) {
                fetch("/plain").then(r => r.text()).then(s => out.innerText = s);
            }
        };
        out.textContent = "Statisch";
    """),
    '/cancel': page("""fetch('/never').then(r => r.text(), () => 'Wert 43')
                       .then(message => out.textContent = message);"""),
    '/broken': page("""fetch('/syntax').then(r => r.json())
                       .then(v => out.textContent = v.title)
                       .catch(error => out.textContent = error === 'SyntaxError' ? 'Wert 42' : 'Fehler');"""),
    '/missing': page("""fetch('/absent').then(r => {
                         if (r.status === 404 && !r.ok) { throw 'Wert 44'; }
                         return r.text();
                       }).catch(reason => out.textContent = reason);"""),
    '/wrong': page("""fetch('/html').then(r => r.text())
                     .catch(() => out.textContent = 'Wert 43');"""),
    '/oversize': page("""fetch('/large').then(r => r.json())
                        .catch(() => out.textContent = 'Wert 43');"""),
    '/foreign': page("""fetch('https://10.0.2.2:PEER/never')
                      .then(r => r.text()).catch(() => out.textContent = 'Wert 43');"""),
    '/options': page("""fetch('/never', {credentials:'include'}).then(r => r.text());"""),
    '/twice': page("""fetch('/never').then(r => r.text()); fetch('/never').then(r => r.json());"""),
    '/steps': page("fetch('/never')" + ".then(x => x)" * 9 + ";"),
    '/timeout': page("""fetch('/plain').then(r => {
                          out.textContent = 'Wert 43'; while (true) {}
                       });"""),
    '/again': page("""document.getElementById('inc').onclick = () => {
                        fetch('/never').catch(() => out.textContent = 'Wert 42');
                      };"""),
    '/depth': page("""fetch('/nested').then(r => r.json())
                     .catch(() => out.textContent = 'Wert 43');"""),
    '/repeat': page("""let response;
        fetch('/plain').then(r => { response = r; return r.text(); })
        .then(s => response.text()).catch(() => out.textContent = 'Wert 43');"""),
    '/callback-request': page("""
        const denied = [1].map(n => fetch('/never').then(r => r.text()));"""),
}

CREATE = dict(
    challenge='AAAAAAAAAAAAAAAAAAAAAA',
    rp={'name': 'Atelier'},
    user={'name': 'demo', 'displayName': 'User', 'id': 'AQIDBA'},
    pubKeyCredParams=[{'type': 'public-key', 'alg': -8}],
)
REQUEST = dict(challenge=CREATE['challenge'], userVerification='required')
PAGES['/passkey-options'] = page("""
    const create = PublicKeyCredential.parseCreationOptionsFromJSON(%s);
    const preferred = PublicKeyCredential.parseCreationOptionsFromJSON(%s);
    const legacy = PublicKeyCredential.parseCreationOptionsFromJSON(%s);
    const omitted = PublicKeyCredential.parseRequestOptionsFromJSON(%s);
    const empty = PublicKeyCredential.parseRequestOptionsFromJSON(%s);
    if (create.user.id === 'AQIDBA' && omitted.challenge === create.challenge
        && empty.allowCredentials.length === 0) { out.textContent = 'Wert 42'; }
""" % tuple(json.dumps(o, separators=(',', ':')) for o in [
    dict(CREATE, authenticatorSelection=dict(residentKey='required', userVerification='required')),
    dict(CREATE, authenticatorSelection=dict(residentKey='preferred')),
    dict(CREATE, authenticatorSelection=dict(requireResidentKey=True)),
    REQUEST, dict(REQUEST, allowCredentials=[]),
]))
# Each request below must fail before the browser or authenticator is contacted.
for key, extra in {
    'uv': dict(authenticatorSelection={'userVerification': 'unknown'}),
    'resident': dict(authenticatorSelection={'residentKey': 'unknown'}),
    'legacy': dict(authenticatorSelection={'requireResidentKey': 1}),
    'pin': dict(authenticatorSelection={'pin': 'invalid'}),
    'padding': dict(challenge=CREATE['challenge'] + '=='),
    'tail': dict(challenge=CREATE['challenge'][:-1] + 'B'),
    'short': dict(challenge='AA'),
    'algorithm': dict(pubKeyCredParams=[{'type': 'public-key', 'alg': -7}]),
    'extensions': dict(extensions={'unknown': True}),
    'excluded': dict(excludeCredentials=[{'type': 'public-key', 'id': 'AA'}]),
}.items():
    options = json.dumps({**CREATE, **extra}, separators=(',', ':'))
    PAGES['/key-' + key] = page(
        'navigator.credentials.create({publicKey:PublicKeyCredential.parseCreationOptionsFromJSON('
        + options + ')}).then(c => out.textContent=c.id);')
for key, request in {
    'no-challenge': dict(allowCredentials=[]),
    'invalid-list': dict(REQUEST, allowCredentials=None),
    'invalid-id': dict(REQUEST, allowCredentials=[{'type': 'public-key', 'id': 'AA'}]),
    'invalid-uv': dict(REQUEST, userVerification=False),
}.items():
    PAGES['/key-' + key] = page(
        'navigator.credentials.get({publicKey:PublicKeyCredential.parseRequestOptionsFromJSON('
        + json.dumps(request, separators=(',', ':')) + ')}).then(c => out.textContent=c.id);')

SERVER = r"""
const https=require('node:https'), fs=require('node:fs'), zlib=require('node:zlib');
const tls={
  key:fs.readFileSync('key.pem'), cert:fs.readFileSync('cert.pem'),
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
  ciphers:'TLS_CHACHA20_POLY1305_SHA256'
};
const pages=JSON.parse(fs.readFileSync('pages.json','utf8'));
const log=entry=>fs.appendFileSync('events',entry+'\n');
const other=https.createServer(tls, (req,res)=>{
  log('unexpected origin');
  res.writeHead(200).end();
});
const server=https.createServer(tls,(req,res)=>{
  const path=req.url;
  log(req.method==='GET' ? path : 'unexpected method');
  let status=200, type='text/html', body='unexpected', encoding='identity';
  if(Object.hasOwn(pages,path)) {
      body=pages[path].replace('PEER',String(other.address().port));
  } else if(path==='/items?limit=2') {
      type='application/json; charset=utf-8';
      body='{"items":[{"done":true},{"number":40}],"label":"\\u0057ert","extra":null,'+
           '"offset":-2,"icon":"\\ud83d\\ude42","literal":"&amp;"}';
      body=zlib.gzipSync(Buffer.from(body)); encoding='gzip';
  } else if(path==='/plain') {
      type='text/plain'; body='<a>Text</a>';
  } else if(path==='/syntax') {
      type='application/json'; body='{"title":"broken","bad":[1,]}';
  } else if(path==='/absent') {
      type='text/plain'; status=404; body='absent';
  } else if(path==='/nested') {
      type='application/json'; body='['.repeat(16)+'1'+']'.repeat(16);
  } else if(path==='/large') {
      type='application/json'; body=' '.repeat(4096)+'0';
  }
  res.writeHead(status,{'Content-Type':type, 'Content-Encoding':encoding,
                        'Content-Length': Buffer.byteLength(body)});
  res.end(body);
});
other.listen(0,'127.0.0.1',()=>server.listen(0,'127.0.0.1',()=>
  console.log(server.address().port,other.address().port)));
"""


def exercise(vm, root, origin):
    sent = []

    def verify():
        paths = (root / 'events').read_text().splitlines()
        require(paths == sent, f'GET-Pfade {paths}, erwartet {sent}')

    def visit(path):
        sent.append(path)
        load(vm, origin + path, 'BROWSER HTTP status=0xc8 ')
        verify()

    def review(click=False):
        trigger = (lambda: vm.click(420, 286)) if click else (lambda: vm.key('f7'))
        desktop.expect_event(vm, trigger, 'ZUNDER FETCH REVIEW')
        wait_color(vm, 390, 185, 'e3f6f1')
        verify()

    def confirm(path, result, state='F7 JS an'):
        sent.append(path)
        desktop.expect_event(vm, lambda: vm.key('ret'), 'ZUNDER FETCH RESPONSE')
        check(vm, expected, result, state)
        verify()

    toggle(vm, 'ONLINE')
    visit('/ref')
    until = time.monotonic() + 4
    while True:
        frame = desktop.capture(vm)
        expected = {s: glyphs(frame, i) for i, s in enumerate(MARKS)}
        if len(set(expected.values())) == len(MARKS) and all(map(any, expected.values())):
            break
        require(time.monotonic() < until, 'Unvollständige Referenzzeilen')
        time.sleep(.025)
    vm.key('t', 'ctrl')
    visit('/home')
    check(vm, expected, 'Statisch', 'F7 JS aus')
    review()
    confirm('/items?limit=2', 'Wert 42')
    # Beim Schließen von Tab 1 ziehen Quelle und JSON-Daten in den ersten Platz.
    vm.click(420, 230)
    vm.key('w', 'ctrl')
    check(vm, expected, 'Wert 42', 'F7 JS an')
    review(click=True)
    confirm('/plain', '<a>Text</a>')
    print('FETCH PASS | explicit HTTPS GET, promise chain, gzip, JSON, tab move, click, plain text')

    visit('/async')
    review()
    confirm('/items?limit=2', 'Wert 42')
    review(click=True)
    confirm('/plain', '<a>Text</a>')
    for path, target in [('/async-failed', '/syntax'), ('/async-repeat', '/plain'),
                         ('/async-http', '/absent')]:
        visit(path)
        review()
        confirm(target, 'Wert 43')
    for path in ('/cancel', '/async-cancel'):
        visit(path)
        review()
        vm.key('esc')
        check(vm, expected, 'Wert 43', 'F7 JS an')
        verify()
    print('FETCH ASYNC PASS | suspended functions, click, JSON, catch and cancellation')
    visit('/dashboard')
    review()
    confirm('/items?limit=2', 'Wert 42')
    print('FETCH COLLECTIONS PASS | gzip JSON, flatMap, reduce, object projection and spread')
    for path, cancel in [('/sequence', False), ('/sequence', True), ('/chained', False)]:
        visit(path)
        review()
        sent.append('/items?limit=2')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'ZUNDER FETCH REVIEW')
        wait_color(vm, 390, 185, 'e3f6f1')
        verify()
        if cancel:
            vm.key('esc')
            check(vm, expected, 'Wert 43', 'F7 JS an')
            verify()
        else:
            confirm('/plain', '<a>Text</a>' if path == '/chained' else 'Wert 42')
    print('FETCH SEQUENCE PASS | approval per step, async locals, returned requests, cancel')
    visit('/passkey-options')
    vm.key('f7')
    check(vm, expected, 'Wert 42', 'F7 JS an')
    verify()
    print('WEBAUTHN OPTIONS PASS | required UV, resident keys, legacy fallback and discovery')
    for path in PAGES:
        if path.startswith('/key-'):
            visit(path)
            vm.key('f7')
            check(vm, expected, 'Statisch', 'JS blockiert')
            verify()
    print('WEBAUTHN JS PASS | malformed IDs, noncanonical challenges, unsupported requirements')
    for path, body in [('/foreign', 'F7 JS an'), ('/options', 'JS blockiert'),
                       ('/async-invalid', 'JS blockiert'), ('/callback-request', 'JS blockiert'),
                       ('/twice', 'JS blockiert'), ('/steps', 'JS Grenze')]:
        visit(path)
        vm.key('f7')
        check(vm, expected, 'Wert 43' if path == '/foreign' else 'Statisch', body)
        verify()
    print('FETCH POLICY PASS | no traffic on cancel, other origin, options or excessive requests')

    for path, target, result in [('/missing', '/absent', 'Wert 44'),
                                 ('/broken', '/syntax', 'Wert 42'),
                                 ('/depth', '/nested', 'Wert 43'),
                                 ('/repeat', '/plain', 'Wert 43'),
                                 ('/wrong', '/html', 'Wert 43'),
                                 ('/oversize', '/large', 'Wert 43')]:
        visit(path)
        review()
        confirm(target, result)
    print('FETCH ERRORS PASS | 404, rejection recovery, syntax, depth, body reuse, MIME and size')
    visit('/timeout')
    review()
    confirm('/plain', 'Statisch', 'JS Zeitlimit')
    visit('/again')
    vm.key('f7')
    check(vm, expected, 'Statisch', 'F7 JS an')
    for _ in range(8):
        review(click=True)
        vm.key('esc')
        check(vm, expected, 'Wert 42', 'F7 JS an')
    vm.click(420, 286)
    check(vm, expected, 'Statisch', 'JS Grenze')
    verify()
    print('FETCH LIMITS PASS | callback timeout, rollback, eight requests, no traffic on rejection')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        (tmp / 'pages.json').write_text(json.dumps(PAGES))
        cert = certificate(tmp, 'cert.pem')
        with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdout=subprocess.PIPE) as process:
            try:
                a, b = [f'10.0.2.2:{int(x)}' for x in process.stdout.readline().split()]
                with guest(tmp, [(a, cert), (b, cert)]) as machine:
                    exercise(machine, tmp, 'https://' + a)
            finally:
                process.terminate()
