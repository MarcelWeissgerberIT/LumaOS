"""Disposable HTTPS account and a separate origin, driven through the guest UI.

Only the loopback test peer uses Node's built-in HTTPS server. The real guest
builds the form body, verifies TLS and stores and sends the session cookie.
"""
import argparse
from contextlib import contextmanager
from pathlib import Path
import subprocess
import tempfile
import time

import desktop
from test_forms import POST_BLOCKED, check_blocked_post, check_login_fields, wait_color
from test_https import certificate
from test_zunder_inline import wait_boxes
from test_system import require
from test_zunder import guest, load, toggle

SERVER = r"""
const https=require('node:https'), fs=require('node:fs'), crypto=require('node:crypto');
const options={
  key:fs.readFileSync('key.pem'), cert:fs.readFileSync('cert.pem'),
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
  ciphers:'TLS_CHACHA20_POLY1305_SHA256'
};
const form='<title>Nordlicht</title><form method="post" action="/session">'+
  '<input type="hidden" name="csrf" value="test&amp;nonce">'+
  '<input type="email" name="user" required placeholder="Benutzername">'+
  '<input type="password" name="password" autocomplete="current-password" required placeholder="Passwort">'+
  '<button>Anmelden</button></form>';
const page='<title>Nordlicht</title><link rel="stylesheet" href="/private/site.css">'+
  '<main class="account"><h1 id="welcome">Nordlicht</h1>'+
  '<p id="out">Projekte</p><p class="item">Aurora     /     Heute   14 Uhr</p>'+
  '<p class="item">Fjord      /     Freitag   10 Uhr</p>'+
  '<p>Angemeldet als Alice</p></main><form method="post" action="/logout">'+
  '<input type="hidden" name="csrf" value="end"><button>Abmelden</button></form>'+
  '<script defer src="/private/app.js"></script>';
const css=':root{--accent:#116c64} main.account > h1#welcome{background:#11525d;color:white} '+
  'main.account #out{font-weight:bold;color:var(--accent)} .item{background:#e3f6f1}';
const js='const format=(who,n)=>`Hallo ${who}   /   ${n} Projekte`;'+
  'document.querySelector("#out").textContent=format("Alice",2);';
const log = msg => fs.appendFileSync('events',msg+'\n');
let token='', other;
const peer=https.createServer(options,(req,res)=>{
  log(req.headers.cookie || req.method!=='GET' ? 'unexpected' : 'peer isolated');
  res.writeHead(200,{'Content-Type':'text/html'}).end('<p>Separate origin</p>');
});
const primary=https.createServer(options,(req,res)=>{
  let data='';
  req.on('data',d=>data+=d);
  req.on('end',()=>{
    const send=(code,body,headers={})=>{
      res.writeHead(code,{'Content-Type':'text/html','Content-Length':Buffer.byteLength(body),...headers});
      res.end(body);
    };
    const cookie=req.headers.cookie||'';
    const list=cookie.split('; ');
    const ok=token!=='' && list.includes('__Host-session='+token);
    const post=req.method==='POST', url=req.url;
    if(post && (req.headers.origin!=='https://'+req.headers.host ||
       req.headers['content-type']!=='application/x-www-form-urlencoded' ||
       Number(req.headers['content-length'])!==data.length)) {
      log('unexpected'); return send(400,'');
    }
    if(!post && (data || req.method!=='GET')) {log('unexpected');return send(400,'');}
    if(!post && url==='/blocked'){
      log('blocked');return send(200,fs.readFileSync('blocked.html','utf8'));
    }
    if(!post && url==='/workspace'){
      log('workspace');
      return send(200,'<style>main{width:100%;max-width:480px;margin:0 auto}'+
        'select{width:100%;background:#e6f4f3}button{background:#265e7c;color:white}</style>'+
        '<main><form method=post action="/choose"><select name="org" required>'+
        '<option value="" disabled selected>Choose</option><option disabled>Closed</option>'+
        '<option hidden>Private</option><option value="Sea &amp; sky">Coast</option>'+
        '<option label="City">Urban</select><button>Continue</button></form></main>');
    }
    if(post && url==='/choose' && data==='org=Sea+%26+sky'){
      log('chosen'); return send(200,'<form action="/filter"><select name="view">'+
        '<option value="1">One</option><option label="All" selected> Both  &#32; teams </option>'+
        '</select><button>Review</button><input type=reset value="Reset"></form>');
    }
    if(!post && url==='/filter?view=Both+teams'){
      log('filtered'); return send(200,'<p>Ready</p>');
    }
    if(!post && url==='/access/challenge'){
      log('challenge');
      return send(200,'<form method=post action="/unused"><input type=hidden name=proof value=sample>'+
        '<input type=tel name=pin autocomplete=one-time-code minlength=6 maxlength=6 required>'+
        '<button formaction="verify?flow=web&amp;step=2" name=choice value=primary>Confirm</button>'+
        '<input type=submit formaction="/alternate" name=choice value=backup></form>');
    }
    if(post && url==='/access/verify?flow=web&step=2' && data==='proof=sample&pin=067521&choice=primary'){
      log('confirmed'); return send(200,'<p>Ready</p>');
    }
    if(post && url==='/alternate' && data==='proof=sample&pin=126771&choice=backup'){
      log('alternate'); return send(200,'<p>Ready</p>');
    }
    if(!post && url==='/steps'){
      log('start steps');
      return send(200,'<form method=post action="/identify?ui&#x3d;compact&#38;lang&#61;de">'+
        '<input type=hidden name=proof value="A&#x2b;B&#x2F;C&#61;&#x1F30A;">'+
        '<input type=email name=user required placeholder="Account">'+
        '<button name=action value=next><span>Continue <strong>securely</strong></span></button></form>'+
        '<form action="/language"><select name=hl multiple><option>Deutsch</option></select></form>');
    }
    if(post && url==='/identify?ui=compact&lang=de' &&
       data==='proof=A%2BB%2FC%3D%F0%9F%8C%8A&user=mira&action=next'){
      log('identifier');
      return send(200,'<form method=post action="/verify">'+
        '<input name=user readonly value="mira">'+
        '<input type=password name=pass required>'+
        '<input type=text autocomplete=one-time-code maxlength=6 name=otp required>'+
        '<button name=action value=login><span>Sign in</span></button></form>',
        {'Set-Cookie':'step=next; Secure; HttpOnly; Path=/verify; SameSite=Lax'});
    }
    if(post && url==='/verify' && cookie==='step=next' &&
       data==='user=mira&pass=local%2Btest&otp=042861&action=login'){
      log('verified steps');
      token=crypto.randomBytes(24).toString('hex');
      return send(303,'',{'Location':'/private/home','Set-Cookie':[
         'step=; Secure; HttpOnly; Path=/verify; Max-Age=0',
         '__Host-session='+token+'; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=600',
         'view=compact; Path=/private; Secure; HttpOnly; SameSite=Lax']});
    }
    if(!post && url==='/incomplete'){
      log('incomplete');
      return send(200,'<form method=post action="/incomplete">'+
        '<button><span>Hold</span></button><select name=hl><option disabled selected>Auto</option></select></form>'+
        '<form method=post action="&#47;&#47;other.example/"><button>Other</button></form>');
    }
    if(!post && url==='/login') {
      log(cookie?'unexpected':'login');
      return send(200,form,{'Set-Cookie':['pending=yes; Secure; HttpOnly; Path=/session',
          'wrong=1; Domain=invalid.example; Secure; Path=/',
          'past=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/',
          '__Host-invalid=1; Path=/','__Secure-invalid=1; Path=/']});
    }
    if(post && url==='/session' && data==='csrf=test%26nonce&user=alice&password=wrong'
       && cookie==='pending=yes') {
      log('rejected');return send(401,'',{'Set-Cookie':'pending=; Path=/session; Max-Age=0'});
    }
    if(post && url==='/session' && data==='csrf=test%26nonce&user=alice&password=demo%2Bpass'
       && cookie==='pending=yes') {
      log('authenticated'); token=crypto.randomBytes(24).toString('hex');
      return send(303,'',{'Location':'/private/home','Set-Cookie':[
         'pending=; Secure; Path=/session; Max-Age=0',
         '__Host-session='+token+'; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=600',
         'view=compact; Path=/private; Secure; HttpOnly; SameSite=Lax']});
    }
    if(!post && url==='/private/home') {
      if(!ok){log(cookie?'unexpected':'denied'); return send(401,'');}
      log(cookie==='view=compact; __Host-session='+token ? 'profile' : 'unexpected');
      return send(200,page);
    }
    if(!post && ok && url==='/private/site.css'){
      log('css'); return send(200,css,{'Content-Type':'text/css'});
    }
    if(!post && ok && url==='/private/app.js'){
      log('script'); return send(200,js,{'Content-Type':'text/javascript'});
    }
    if(!post && url==='/privately'){
      log(cookie==='' ? 'strict suppressed' : ok && list.length===1 ? 'path boundary' : 'unexpected');
      return send(200,'<p>OK</p>');
    }
    if(post && ok && url==='/logout' && data==='csrf=end' && list.length===1) {
      token='';log('logout');
      return send(200,'<p>Logged out</p>',{'Set-Cookie':[
        '__Host-session=gone; Path=/; Secure; HttpOnly; Max-Age=0',
        'view=; Path=/private; Expires=Thu, 01 Jan 1970 00:00:00 GMT']});
    }
    if(!post && url==='/new') {
      log(cookie?'unexpected':'new');
      return send(200,'<form method=post action="/leave"><button>Go</button></form>',
        {'Set-Cookie':'temp=ok; Secure; Path=/'});
    }
    if(post && url==='/leave' && !data && cookie==='temp=ok'){
      log('empty post');return send(302,'',{'Location':'https://10.0.2.2:'+other+'/forbidden'});
    }
    if(!post && url==='/clean'){
      log(cookie?'unexpected':'clean');return send(200,'<p>Clean</p>');
    }
    if(!post && url==='/long') {
      return send(200,'<form method=post action="/long">'+
        '<input type=hidden name=q value="'+'x'.repeat(120)+'"><button>Go</button></form>',
        {'Set-Cookie':['long='+'a'.repeat(2600)+'; Secure; Path=/long',
                        'other='+'b'.repeat(2100)+'; Secure; Path=/long']});
    }
    if(post && url==='/long' && data==='q='+'x'.repeat(120) && cookie.length===4713) {
      log('large request'); return send(200,'<p>OK</p>');
    }
    log('unexpected');send(403,'');
  });
});
peer.listen(0,'127.0.0.1',()=>{
  other=peer.address().port;
  primary.listen(0,'127.0.0.1',()=>console.log(primary.address().port,other));
});
"""


@contextmanager
def site(tmp):
    (tmp / 'blocked.html').write_text(POST_BLOCKED, encoding='utf8')
    cert = certificate(tmp, 'cert.pem')
    with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdout=subprocess.PIPE) as proc:
        try:
            a, b = [f'10.0.2.2:{int(x)}' for x in proc.stdout.readline().split()]
            with guest(tmp, [(a, cert), (b, cert)]) as vm:
                yield vm, 'https://' + a, 'https://' + b
        finally:
            proc.terminate()


def exercise(tmp, vm, origin, peer, screens):
    def events():
        return (tmp / 'events').read_text().splitlines()

    def status(code=200):
        return f'BROWSER HTTP status={code:#x} '

    def expect(send, marker=status()):
        desktop.expect_event(vm, send, marker)

    def visit(path, code=200):
        load(vm, origin + path, status(code))

    def snap(filename):
        if screens:
            (screens / (filename + '.ppm')).write_bytes(vm.snap())

    def confirm():
        wait_color(vm, 390, 185, 'e3f6f1')

    toggle(vm, 'ONLINE')
    visit('/login')
    check_login_fields(vm)
    def sign_in(value):
        wait_color(vm, 755, 264, 'f6f9fa')
        vm.click(428, 270)
        vm.type('alice')
        vm.click(428, 320)
        vm.type(value)
        vm.click(422, 364)
        confirm()

    sign_in('wrong')
    require(events() == ['login'], 'Request before confirmation')
    expect(lambda: vm.key('ret'), status(401))
    visit('/private/home', 401)
    require(events()[-2:] == ['rejected', 'denied'], events())
    visit('/login')
    sign_in('demo+pass')
    snap('Zunder-post')
    expect(lambda: vm.click(1163, 191))
    require(events()[-3:] == ['login', 'authenticated', 'profile'], events())
    require('ZUNDER POST REDIRECT GET' in vm.log(), 'Missing POST to GET navigation')
    expect(lambda: vm.key('s', 'ctrl'), 'ZUNDER CSS PASS')
    wait_color(vm, 700, 254, '11525d')
    before = desktop.crop(desktop.capture(vm), 394, 301, 490, 23)
    expect(lambda: vm.key('f7'), 'ZUNDER SCRIPT PASS')
    until = time.monotonic() + 3
    while before == desktop.crop(desktop.capture(vm), 394, 301, 490, 23):
        require(time.monotonic() < until, 'No JS result')
        time.sleep(.025)
    snap('Zunder-session')
    require(events()[-2:] == ['css', 'script'], events())
    print('LOGIN PASS | TLS POST, CSRF field, cookie, 303 GET, authenticated CSS and script')
    vm.key('t', 'ctrl')
    load(vm, peer + '/isolated', status())
    visit('/privately')
    visit('/privately')
    require(events()[-3:] == ['peer isolated', 'strict suppressed', 'path boundary'], events())
    vm.key('w', 'ctrl')
    wait_color(vm, 700, 254, '11525d')
    vm.click(426, 413)
    confirm()
    expect(lambda: vm.key('ret'))
    visit('/private/home', 401)
    require(events()[-2:] == ['logout', 'denied'], events())
    print('LOGOUT PASS | host, port, path, expiry, logout and denied access')
    visit('/new')
    vm.click(426, 269)
    confirm()
    expect(lambda: vm.key('ret'), status(302))
    expect(lambda: vm.key('k', 'ctrl'), 'ZUNDER COOKIES CLEARED')
    visit('/clean')
    visit('/new')
    toggle(vm, 'OFFLINE')
    toggle(vm, 'ONLINE')
    visit('/clean')
    require(events()[-5:] == ['new', 'empty post', 'clean', 'new', 'clean'], events())
    visit('/long')
    vm.click(426, 269)
    confirm()
    expect(lambda: vm.key('ret'))
    require(events()[-1] == 'large request' and 'unexpected' not in events(), events())
    visit('/blocked')
    check_blocked_post(vm)
    require(events()[-1] == 'blocked', events())
    for private in ['demo', 'csrf=', '__Host-session', 'alice', 'pending=yes']:
        require(private not in vm.log(), 'Private data in UART output')
    print('COOKIES PASS | blocked foreign redirect, clear, disconnect, multi-packet request')

    visit('/workspace')
    field, send = wait_boxes(vm, ['e6f4f3', '265e7c'])
    require(field[0] == 556 and field[2] == 1033 and send[0] == 555,
            f'Centered 480px form expected, got {field}, {send}')
    vm.click(send[0] + 30, send[1] + 14)
    wait_color(vm, 555, 270, 'ab442a')
    require(events()[-1] == 'workspace', 'Required placeholder submitted')
    vm.click(1018, 270)
    wait_color(vm, 555, 270, '02736c')
    coast = desktop.crop(desktop.capture(vm), 710, 258, 170, 28)
    vm.key('right')
    time.sleep(.2)
    city = desktop.crop(desktop.capture(vm), 710, 258, 170, 28)
    require(coast != city, 'Arrow key did not change selection')
    vm.click(570, 270)
    require(desktop.wait_crop(vm, 710, 258, coast), 'Previous option not restored')
    vm.key('tab')
    vm.key('ret')
    confirm()
    require(events()[-1] == 'workspace', 'Selection posted before review')
    expect(lambda: vm.key('ret'))
    require(events()[-1] == 'chosen', events())
    wait_color(vm, 755, 265, 'f6f9fa')
    original = desktop.crop(desktop.capture(vm), 595, 258, 170, 28)
    vm.click(822, 270)
    wait_color(vm, 394, 270, '02736c')
    require(desktop.crop(desktop.capture(vm), 595, 258, 170, 28) != original, 'Wrap failed')
    vm.click(440, 367)
    require(desktop.wait_crop(vm, 595, 258, original), 'Reset did not restore selected label')
    vm.click(430, 317)
    wait_color(vm, 558, 186, '00776d')
    require(events()[-1] == 'chosen', 'GET submitted without reviewing the address')
    expect(lambda: vm.key('ret'))
    require(events()[-2:] == ['chosen', 'filtered'], events())
    print('SELECT PASS | required, skipped options, arrows, POST, wrap, reset and GET')
    visit('/access/challenge')
    wait_color(vm, 755, 265, 'f6f9fa')
    vm.click(437, 270)
    vm.type('06752')
    vm.key('ret')
    vm._move(1110, 488)
    wait_color(vm, 394, 270, 'ab442a')
    vm.type('1')
    vm.key('ret')
    confirm()
    first_review = desktop.crop(desktop.capture(vm), 398, 267, 654, 26)
    require(events()[-1] == 'challenge', 'Implicit POST before confirmation')
    expect(lambda: vm.key('ret'))
    require(events()[-2:] == ['challenge', 'confirmed'], events())
    visit('/access/challenge')
    wait_color(vm, 755, 265, 'f6f9fa')
    vm.click(430, 268)
    vm.type('126771')
    vm.click(430, 366)
    confirm()
    require(first_review != desktop.crop(desktop.capture(vm), 398, 267, 654, 26),
            'Two independent submitters displayed the same target')
    require(events()[-1] == 'challenge', 'Explicit POST before confirmation')
    expect(lambda: vm.key('ret'))
    require(events()[-2:] == ['challenge', 'alternate'], events())
    require(all(pin not in vm.log() for pin in ('067521', '126771')), 'OTP on UART')
    print('SUBMIT PASS | short code, first button on Enter, reviewed same-origin paths, selected value')
    visit('/incomplete')
    wait_color(vm, 407, 270, '006e65')
    vm.click(420, 270)
    wait_color(vm, 755, 270, 'ffeee6')
    wait_color(vm, 755, 342, 'ffeee6')
    require(events()[-1] == 'incomplete', 'An unsupported field must block its own form')
    visit('/steps')
    wait_color(vm, 755, 265, 'f6f9fa')
    vm.click(430, 268)
    vm.type('mira')
    vm.key('tab')
    vm.key('ret')
    confirm()
    require(events()[-1] == 'start steps', 'No requests until approved')
    expect(lambda: vm.key('ret'))
    require(events()[-1] == 'identifier', events())
    wait_color(vm, 755, 315, 'f6f9fa')
    vm.click(434, 270)
    vm.type('ignored')
    vm.key('tab')
    vm.type('local+test')
    vm.key('tab')
    wait_color(vm, 755, 361, 'ffffff')
    blank = desktop.crop(desktop.capture(vm), 405, 354, 170, 28)
    vm.type('111111')
    vm.key('tab', 'shift')
    wait_color(vm, 755, 315, 'ffffff')
    mask = desktop.crop(desktop.capture(vm), 405, 354, 170, 28)
    vm.key('tab')
    for _ in range(6):
        vm.key('backspace')
    require(desktop.wait_crop(vm, 405, 354, blank), 'Could not clear the code')
    vm.type('0428619')  # Input must stop at maxlength=6.
    vm.key('tab', 'shift')
    require(desktop.wait_crop(vm, 405, 354, mask), 'Code exposed character shapes')
    vm.key('tab')
    wait_color(vm, 755, 361, 'ffffff')
    vm.key('ret')
    confirm()
    require(events()[-1] == 'identifier', 'Unexpected POST before review')
    expect(lambda: vm.key('ret'))
    require(events()[-2:] == ['verified steps', 'profile'], events())
    visit('/private/home')
    require(events()[-1] == 'profile' and 'unexpected' not in events(), events())
    for private in ['mira', 'local+test', '042861', 'step=next', 'proof=A']:
        require(private not in vm.log(), 'Private data in UART output')
    expect(lambda: vm.key('k','ctrl'), 'ZUNDER COOKIES CLEARED')
    visit('/private/home', 401)
    require(events()[-1] == 'denied', 'Session still active after cookie clear')
    print('LOGIN STEPS PASS | independent forms, styled button, entities, readonly, Tab, masked OTP, profile and clear')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        with site(root) as (machine, base, second):
            try:
                exercise(root, machine, base, second, args.screens)
            except Exception:
                if args.screens:
                    (args.screens / 'login-failure.ppm').write_bytes(machine.snap())
                if (root / 'events').exists():
                    print((root / 'events').read_text())
                raise
