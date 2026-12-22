"""Fetch POST through Zunder's real ARM64 UI, on loopback only.

Two disposable TLS origins and a plain HTTP listener run on the test host
using Node's built-ins. Test credentials, cookies and payloads stay out of
command arguments, event traces, errors and logs. The optional screenshots
show a fictional magazine task and the public sample JSON used to create it.
"""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import secrets
import subprocess
import tempfile
import time

import desktop
from test_https import certificate
from test_javascript import BASE, MARKS, REF, glyphs
from test_system import require
from test_zunder import guest


BOARD = """<html><head><title>Atelier</title><style>
body {color:#213453}
.top {display:flex; background:#253459; color:white; padding:12px 18px; gap:24px}
.top b {flex:1; color:#b9daff}
h1 {color:#253459}
section {display:grid; grid-template-columns:1fr 1fr 1fr; gap:12px}
article {background:#e5f6ef; padding:12px 16px}
article b {color:#05664f}
.paper {background:#fff0d9}
.paper b {color:#8e4a16}
.blue {background:#e6edff}
.blue b {color:#38579b}
.summary {padding:12px 0; grid-template-columns:2fr 1fr}
.summary article {background:#126159; color:white}
.summary b {color:#adffda}
.summary .next {background:#f0f3f8; color:#213453}
.next b {color:#253459}
</style></head>
<body><div class="top"><b>ATELIER</b><span>Magazin Aurora</span><span>Ausgabe 07</span></div>
<h1>Redaktionsplan</h1>
<section>
  <article><b>Heute</b><p id="task">Freier Termin</p><p id="slot">Noch offen</p></article>
  <article class="paper"><b>Mittwoch</b><p>Fotos auswählen</p><p>10:00 Uhr</p></article>
  <article class="blue"><b>Freitag</b><p>Heft freigeben</p><p>15:00 Uhr</p></article>
</section>
<section class="summary">
  <article><b>Aktivität</b><p id="note">Entwurf liegt vor</p></article>
  <article class="next"><b>Diese Woche</b><p id="summary">2 Aufgaben</p></article>
</section>
<script>
fetch('/api/tasks', {
    method:'POST',
    headers:{'Content-Type':'application/json'},
    body:JSON.stringify({project:'Aurora',task:'Titelseite prüfen',tags:['Studio','Print'],priority:2})
}).then(r=>{
    if (!r.ok || r.status !== 201) {throw 'status';}
    return r.json();
}).then(data=>{
    document.getElementById('task').textContent=data.task;
    document.getElementById('slot').textContent=data.slot;
    document.getElementById('note').textContent=data.note;
    document.getElementById('summary').textContent=data.summary;
});
</script></body></html>"""

TEXT = 'Entwurf: Grüße aus dem Studio! 2 + 3 = 5 & 10%'
FORM = 'project=Aurora&task=Titel+pr%C3%BCfen&label=A%2BB%26C'
# Exactly 1 KiB. Distinct rows let us compare a full round trip across pages.
LONG = ''.join(f'Atelier-{n:02d}/0123456789abcdefghij/' for n in range(32))
assert len(LONG.encode()) == 1024


def page(path, body, result, headers=''):
    header = f'headers:{{{headers}}},' if headers else ''
    return BASE + f"""<script>const out = document.querySelector('#out');
        fetch('{path}',{{method:'POST',{header}body:{json.dumps(body, ensure_ascii=False)}}})
        {result};</script>"""


CAUGHT = """.then(() => out.textContent='Wert 44').catch(() => out.textContent='Wert 43')"""
PAGES = {
    '/ref': REF,
    '/plan': BOARD,
    '/login': """<form method="post" action="/session">
        <input type="text" name="user" required placeholder="Benutzername">
        <input type="password" name="password" required placeholder="Passwort">
        <button>Anmelden</button></form>""",
    '/text': page('/api/text', TEXT, """.then(r=>r.text()).then(s=>out.textContent=s)"""),
    '/form': page('/api/form', FORM, """.then(r=>{
        if (r.status===202 && r.ok) {return r.json();}
        throw 'status';
    }).then(data=>out.textContent=data.label)""", "'Content-Type':'application/x-www-form-urlencoded'"),
    '/long': page('/api/long', LONG, """.then(r=>{
        if (r.ok && r.status===204) {out.textContent='Wert 43';}
    })"""),
    '/empty': page('/api/empty', '', """.then(r=>{
        if (r.ok && r.status===204) {out.textContent='Wert 42';}
    })"""),
    '/invalid': page('/api/validate', '{"task":""}', """.then(r=>{
        if (!r.ok && r.status===422) {return r.json();}
        throw 'status';
    }).then(data=>out.textContent=data.error)""", "'Content-Type':'application/json'"),
    '/cancel': page('/api/text', TEXT.replace('Entwurf', 'Bilder!'), CAUGHT),
    '/redirect': page('/api/redirect', TEXT, CAUGHT),
    '/see-other': page('/api/see-other', TEXT, CAUGHT),
    '/foreign': page('https://10.0.2.2:OTHER/never', TEXT, CAUGHT),
    '/http': page('/never', TEXT, CAUGHT),
    '/header': page('/never', TEXT, CAUGHT, "'X-Extra':'test'"),
    '/oversize': page('/never', LONG + 'a', CAUGHT),
    '/signed-out': page('/api/text', TEXT, """.then(r=>{
        if (!r.ok && r.status===401) {out.textContent='Wert 44';}
    })"""),
}

SERVER = r"""
const https=require('node:https'), http=require('node:http'), fs=require('node:fs');
const {account,pages,text,form,long}=JSON.parse(fs.readFileSync('site.json','utf8'));
const tls={
  key:fs.readFileSync('key.pem'), cert:fs.readFileSync('cert.pem'),
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
  ciphers:'TLS_CHACHA20_POLY1305_SHA256'
};
const local='127.0.0.1', plain='text/plain;charset=UTF-8', encoded='application/x-www-form-urlencoded';
const cookie='__Host-atelier='+account.session;
let created, signedIn=false;
function send(res,event,status,body='',type='text/html',extra={}){
  fs.appendFileSync('events',event+'\n');
  res.writeHead(status,{'Content-Type':type,'Content-Length':Buffer.byteLength(body),
                        'Cache-Control':'no-store',...extra});
  res.end(body);
}
const bad=res=>send(res,'unexpected',400);
const other=https.createServer(tls,(_,res)=>bad(res));
const clear=http.createServer((req,res)=>{
  if(req.method!=='GET' || req.url!=='/http' || req.headers.cookie)return bad(res);
  send(res,'/http',200,pages['/http']);
});
const server=https.createServer(tls,async(req,res)=>{
  try{
    const chunks=[];
    for await(const chunk of req)chunks.push(chunk);
    const bytes=Buffer.concat(chunks), path=req.url, h=req.headers;
    const valid=signedIn && h.cookie===cookie;
    if(h.host!=='10.0.2.2:'+server.address().port || h.authorization || (h.cookie && !valid))return bad(res);
    if(req.method==='GET'){
      if(bytes.length || !Object.hasOwn(pages,path) || path==='/http')return bad(res);
      if(valid===(path==='/login'||path==='/signed-out'))return bad(res);
      let html=pages[path].replace('OTHER',String(other.address().port));
      if(path==='/plan' && created){
        html=html.replace('Freier Termin',created.task).replace('Noch offen',created.slot)
                 .replace('Entwurf liegt vor',created.note).replace('2 Aufgaben',created.summary);
      }
      return send(res,path,200,html);
    }
    if(req.method!=='POST' || h.origin!=='https://'+h.host || h['content-length']!==String(bytes.length)
       || h['transfer-encoding'] || h['x-extra'])return bad(res);
    const matches=(type,value)=>h['content-type']===type && bytes.equals(Buffer.from(value));
    if(path==='/session' && !signedIn){
      const login=new URLSearchParams({user:account.user,password:account.password});
      if(!matches(encoded,login.toString()))return bad(res);
      signedIn=true;
      return send(res,'login',303,'','text/html',{Location:'/plan',
                  'Set-Cookie':cookie+'; Secure; HttpOnly; SameSite=Strict; Path=/'});
    }
    if(path==='/api/text' && matches(plain,text)){
      if(!valid)return send(res,'denied',401,'Signed out','text/plain');
      return send(res,'text',200,'Wert 42','text/plain');
    }
    if(!valid)return bad(res);
    if(path==='/api/tasks' && !created){
      const task={project:'Aurora',task:'Titelseite prüfen',tags:['Studio','Print'],priority:2};
      if(!matches('application/json',JSON.stringify(task)))return bad(res);
      const data=JSON.parse(bytes.toString('utf8'));
      created={task:data.task,slot:'14:30 Uhr',summary:'3 Aufgaben',
               note:'Aufgabe 31 für das Team '+data.tags[0]+' angelegt'};
      return send(res,'created',201,JSON.stringify(created),'application/json');
    }
    if(path==='/api/form' && matches(encoded,form))
      return send(res,'form',202,'{"label":"Wert 44"}','application/json');
    if(path==='/api/long' && matches(plain,long))
      return send(res,'long',204,'','text/plain');
    if(path==='/api/empty' && matches(plain,''))
      return send(res,'empty',204,'','text/plain');
    if(path==='/api/validate' && matches('application/json','{"task":""}'))
      return send(res,'invalid',422,'{"error":"Wert 44"}','application/json');
    if((path==='/api/redirect'||path==='/api/see-other') && matches(plain,text))
      return send(res,'redirect',path==='/api/redirect'?307:303,'','text/plain',{Location:'/never'});
    bad(res);
  }catch{bad(res);}
});
other.listen(0,local,()=>clear.listen(0,local,()=>server.listen(0,local,()=>{
  console.log(server.address().port,other.address().port,clear.address().port);
})));
"""


@contextmanager
def site(tmp):
    account = {'user': 'u' + secrets.token_hex(4), 'password': 'p+' + secrets.token_hex(6),
               'session': secrets.token_hex(24)}
    data = dict(account=account, pages=PAGES, text=TEXT, form=FORM, long=LONG)
    (tmp / 'site.json').write_text(json.dumps(data), encoding='ascii')
    cert = certificate(tmp, 'cert.pem')
    with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, text=True) as process:
        try:
            tls, peer, http = [f'10.0.2.2:{int(x)}' for x in process.stdout.readline().split()]
            with guest(tmp, [(tls, cert), (peer, cert)]) as machine:
                yield machine, 'https://' + tls, 'http://' + http, account
            uart = (tmp / 'uart.log').read_bytes()
            markers = (*account.values(), 'Titelseite', '"priority"', 'Entwurf:', 'Bilder!',
                       'project=Aurora', 'Atelier-00/', '__Host-atelier=')
            require(all(value.encode() not in uart for value in markers), 'Unexpected POST data on UART')
        finally:
            process.terminate()


def exercise(tmp, vm, origin, http, account, screens):
    expected = []
    ok = 'BROWSER HTTP status=0xc8 '

    def verify(*events):
        expected.extend(events)
        actual = (tmp / 'events').read_text('ascii').splitlines()
        require(actual == expected, f'Unexpected request at step {len(expected)}')

    # Avoid dumping raw serial output even when a test fails.
    def expect(action, marker):
        offset = len(vm.log())
        action()
        end = time.monotonic() + 15
        while marker not in vm.log()[offset:]:
            require(time.monotonic() < end, f'Missing {marker}')
            time.sleep(.025)

    def wait(match, message):
        end = time.monotonic() + 5
        while True:
            frame = desktop.capture(vm)
            if match(frame):
                return frame
            require(time.monotonic() < end, message)
            time.sleep(.025)

    def visit(path):
        vm.key('l', 'ctrl')
        vm.type((http if path == '/http' else origin) + path)
        expect(lambda: vm.key('ret'), ok)
        verify(path)

    def color(frame, x, y, value):
        return desktop.crop(frame, x, y, 1, 1).hex() == value

    def panel(frame):
        return color(frame, 390, 185, 'e3f6f1')

    def approved(frame):
        # The desktop darkens a button under the pointer.
        return panel(frame) and desktop.crop(frame, 1140, 178, 1, 1).hex() in ('006e65', '026b65')

    def review(path=None):
        if path:
            visit(path)
        expect(lambda: vm.key('f7'), 'ZUNDER FETCH REVIEW')
        frame = wait(panel if path == '/long' else approved, 'Missing fetch review')
        verify()
        return desktop.crop(frame, 390, 225, 808, 365)

    def confirm(event, click=False):
        action = (lambda: vm.click(1197, 195)) if click else (lambda: vm.key('ret'))
        expect(action, 'ZUNDER FETCH RESPONSE')
        verify(event)

    # Authenticate with a disposable native form. A 303 opens the private
    # planner. Only the API calls below use scripted POST.
    expect(lambda: vm.click(1122, 643), 'ZUNDER ONLINE')
    visit('/login')
    wait(lambda f: color(f, 755, 264, 'f6f9fa'), 'Missing login form')
    vm.click(428, 270)
    vm.type(account['user'])
    vm.click(428, 320)
    vm.type(account['password'])
    vm.click(422, 364)
    wait(panel, 'Missing login review')
    verify()
    expect(lambda: vm.click(1197, 195), ok)
    verify('login', '/plan')

    # Compare each DOM change against a separate, server-rendered page.
    def task(frame):
        return [desktop.crop(frame, x, y, w, h) for x, y, w, h in (
            (409, 402, 220, 49), (409, 509, 470, 32), (950, 509, 205, 32))]

    draft = wait(lambda f: color(f, 400, 254, '253459'), 'Missing planner')
    review()
    if screens:
        (screens / 'Zunder-post-review.ppm').write_bytes(vm.snap())
    confirm('created', click=True)
    updated = wait(lambda f: color(f, 400, 254, '253459')
                   and all(x != y for x, y in zip(task(draft), task(f))), 'Missing returned task')
    address = desktop.crop(draft, 568, 176, 520, 26)
    require(address == desktop.crop(updated, 568, 176, 520, 26), 'Fetch changed the address bar')
    combined = vm.snap() if screens else None

    visit('/ref')

    def palette(frame):
        return {s: glyphs(frame, i) for i, s in enumerate(MARKS)}

    reference = wait(lambda f: len(set(palette(f).values())) == len(MARKS)
                     and all(map(any, palette(f).values())), 'Missing text reference')
    marks = palette(reference)
    visit('/plan')
    wait(lambda f: task(f) == task(updated), 'Returned JSON differs from saved task')
    if screens:
        (screens / 'Zunder-post.ppm').write_bytes(combined)
    print('FETCH POST JSON PASS | sign-in, session cookie, JSON.stringify, 201 and saved task')

    def check(message, state='F7 JS an'):
        wait(lambda f: glyphs(f, 0) == marks[message] and glyphs(f, -1) == marks[state],
             f'Missing visible result {message} / {state}')
        verify()

    # Equal URL, content type and body length, but different text. Ensure
    # that the review actually displays the proposed payload.
    first = review('/cancel')
    vm.key('esc')
    check('Wert 43')
    require(review('/text') != first, 'Review failed to distinguish equal-length POST bodies')
    confirm('text')
    check('Wert 42')
    review('/form')
    confirm('form')
    check('Wert 44')
    print('FETCH POST TEXT PASS | cancellation, UTF-8 byte length, text/plain 200 and encoded form 202')

    first = review('/long')
    require(not approved(desktop.capture(vm)), 'Long body accepted on first page')
    vm.key('ret')
    vm.key('right')
    last = wait(approved, 'Last page did not enable confirmation')
    require(desktop.crop(last, 390, 225, 808, 365) != first, 'Review never paged')
    vm.key('left')
    wait(lambda f: panel(f) and not approved(f) and desktop.crop(f, 390, 225, 808, 365) == first,
         'Back did not restore first page')
    vm.key('down')
    wait(approved, 'Cannot return to last page')
    verify()
    confirm('long')
    check('Wert 43')
    print('FETCH POST LIMIT PASS | 1024 bytes, paged review, early Enter ignored, 204')

    review('/empty')
    confirm('empty')
    check('Wert 42')
    review('/invalid')
    confirm('invalid')
    check('Wert 44')
    print('FETCH POST RESPONSE PASS | explicit zero-byte POST and visible 422 JSON error')

    for path in ('/redirect', '/see-other'):
        review(path)
        confirm('redirect')
        check('Wert 43')
    for path, state in [('/foreign', 'F7 JS an'), ('/header', 'JS blockiert'),
                        ('/oversize', 'JS Grenze'), ('/http', 'JS blockiert')]:
        visit(path)
        offset = len(vm.log())
        vm.key('f7')
        check('Wert 43' if path == '/foreign' else 'Statisch', state)
        require('ZUNDER FETCH REVIEW' not in vm.log()[offset:], f'Unexpected review for {path}')
    expect(lambda: vm.key('k', 'ctrl'), 'ZUNDER COOKIES CLEARED')
    review('/signed-out')
    confirm('denied')
    check('Wert 44')
    print('FETCH POST POLICY PASS | no redirects, other origin, custom header, oversize or HTTP, signed-out 401')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path, help='existing folder for review and saved planner frames')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name:
        root = Path(name)
        with site(root) as session:
            exercise(root, *session, args.screens)
    print('FETCH POST PRIVACY PASS | exact request targets, no credentials or bodies on UART')
