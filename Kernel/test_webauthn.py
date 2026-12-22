"""WebAuthn through the actual Zunder UI. All credentials are disposable.
No public connections. The relying party verifies the registration and
signed assertion independently using Node's built-in crypto on loopback.
"""
import argparse
from contextlib import contextmanager
from pathlib import Path
import secrets
import subprocess
import tempfile
import time

import desktop
from test_system import require
from test_zunder import guest, toggle

PAGE = """<html><head><title>Atelier</title><style>
body {color:#213453}
.top {display:flex; background:#253459; color:white; padding:12px 18px; gap:24px}
.top b {flex:1; color:#b9daff}
h1 {color:#253459}
section {display:grid; grid-template-columns:2fr 1fr; gap:12px}
article {background:#e5f6ef; padding:16px}
article b {color:#05664f}
.blue {background:#e6edff}
.blue b {color:#38579b}
.summary {padding:12px 0; grid-template-columns:1fr}
.summary article {background:#126159; color:white}
.summary b {color:#adffda}
</style></head>
<body><div class="top"><b>ATELIER</b><span>Magazin Aurora</span><span>Studio</span></div>
<h1>Mein Konto</h1>
<section>
  <article><b>Zugang</b><p id="status">Bitte bestätigen</p></article>
  <article class="blue"><b>Methode</b><p>WebAuthn</p></article>
</section>
<section class="summary">
  <article><b>Redaktion</b><p id="detail">Anmeldung ausstehend</p></article>
</section>
<script>SCRIPT</script></body></html>"""

REGISTER = """const options = OPTIONS;
navigator.credentials.create({
            publicKey:PublicKeyCredential.parseCreationOptionsFromJSON(options)
        })
        .then(cred => fetch('/verify',{
            method:'POST',headers:{'Content-Type':'application/json'},
            body:JSON.stringify(cred.toJSON())
        }))
        .then(r => r.json())
        .then(data => {
            document.getElementById('status').textContent = data.status;
            document.getElementById('detail').textContent = data.detail;
        })
        .catch(e => {
            document.getElementById('status').textContent = 'Abgebrochen';
        });"""

SIGN_IN = """async function run(){
    try {
        const prefix = '/options';
        const first = await fetch(prefix);
        if (!first.ok) { throw 'http'; }
        const dataIn = await first.json();
        const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(dataIn);
        const cred = await navigator.credentials.get({publicKey});
        const r = await fetch('/verify',{
            method:'POST',headers:{'Content-Type':'application/json'},
            body:JSON.stringify(cred.toJSON())
        });
        const data = await r.json();
        document.getElementById('status').textContent = data.status;
        document.getElementById('detail').textContent = data.detail;
    } catch(e) {
        document.getElementById('status').textContent = 'Abgebrochen';
    }
}
run();"""

SERVER = r"""
const https=require('node:https'), crypto=require('node:crypto'), fs=require('node:fs');
const page=fs.readFileSync('site.html','utf8');
const registration=fs.readFileSync('new.js','utf8');
const signIn=fs.readFileSync('login.js','utf8');
const tls={key:fs.readFileSync('key.pem'),cert:fs.readFileSync('cert.pem'),
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',ciphers:'TLS_CHACHA20_POLY1305_SHA256'};
const check=x=>{if(!x)throw Error('check')};
const sha=b=>crypto.createHash('sha256').update(b).digest();
function decode(s){
  const b=Buffer.from(s,'base64url');
  check(b.toString('base64url')===s);
  return b;
}
function send(res,event,status,body,mime='text/html',extra={}){
  fs.appendFileSync('events',event+'\n');
  res.writeHead(status,{'Content-Type':mime,'Content-Length':Buffer.byteLength(body),
                        'Cache-Control':'no-store',...extra});
  res.end(body);
}
let current,session;
const rp='atelier.test';
const resident=process.argv[1]==='resident';
const primary={account:resident?'Mira':'Studio',handle:resident?crypto.randomBytes(17).toString('base64url'):'AQIDBA'};
const second={account:'Noa',handle:crypto.randomBytes(23).toString('base64url')};
// Visitors 3 through 17 exercise all sixteen slots plus one overflow.
const extra=Array.from({length:15},(_,i)=>({
  index:i+3,account:'Reader'+(i+3),handle:crypto.randomBytes(18).toString('base64url')
}));
// The same account can enroll again after local removal. The RP keeps
// the original public key to test that the previous ID is inaccessible.
const replacement={account:primary.account,handle:primary.handle};
function options(path,host){
  const record=resident&&/^\/(add|key)([3-9]|1[0-7])$/.exec(path);
  const create=['/new','/duplicate','/add','/renew'].includes(path)||!!(record&&record[1]==='add');
  const profile=record?extra[Number(record[2])-3]:resident&&['/add','/second'].includes(path)?second:
    resident&&['/renew','/renewed'].includes(path)?replacement:primary;
  const discoverable=profile===primary||profile===replacement;
  const {account,handle,id}=profile;
  const challenge=crypto.randomBytes(32).toString('base64url');
  current={create,challenge,profile};
  const item={type:'public-key',id};
  const opts=create?{
    rp:{name:'Atelier',id:rp},user:{id:handle,name:account.toLowerCase(),displayName:account},
    challenge,pubKeyCredParams:[{type:'public-key',alg:-8}],
    authenticatorSelection:{userVerification:'discouraged'}
  }:{challenge,rpId:host,allowCredentials:[item],userVerification:'discouraged'};
  if(resident&&create){
    opts.authenticatorSelection={residentKey:discoverable?'required':'discouraged',
      requireResidentKey:discoverable,userVerification:'required'};
  }else if(resident&&path!=='/explicit'){
    opts.userVerification='required';
    if(path==='/empty')opts.allowCredentials=[];
    else if(discoverable)delete opts.allowCredentials;
  }
  if(path==='/duplicate')opts.excludeCredentials=[item];
  if(path==='/mismatch')opts.rpId='wrong.test';
  if(path==='/expired')opts.timeout=1;
  if(path==='/unknown')item.id=crypto.randomBytes(32).toString('base64url');
  current.host=host;
  current.opts=opts;
  return page.replace('Mira',account).replace('SCRIPT',create?registration.replace('OPTIONS',JSON.stringify(opts)):signIn);
}
function verify(cred,origin){
  const {create,challenge,profile}=current;
  const {handle,key,id}=profile;
  current=null;
  check(cred.type==='public-key'&&cred.id===cred.rawId&&decode(cred.id).length===32);
  const r=cred.response, client=decode(r.clientDataJSON), data=JSON.parse(client);
  check(data.type===(create?'webauthn.create':'webauthn.get')&&data.challenge===challenge);
  check(data.origin===origin&&data.crossOrigin===false);
  const a=decode(r.authenticatorData);
  const flags=(create?0x41:0x01)|(resident?0x04:0);
  check(a.subarray(0,32).equals(sha(rp))&&a[32]===flags&&a.readUInt32BE(33)===0);
  if(create){
    check(!key&&a.length===129&&a.readUInt16BE(53)===32&&a.subarray(37,53).equals(Buffer.alloc(16)));
    const att=decode(r.attestationObject);
    check(att.length===159&&att.subarray(0,30).toString('hex')==='a363666d74646e6f6e656761747453746d74a06861757468446174615881');
    check(att.subarray(30).equals(a)&&a.subarray(55,87).equals(decode(cred.id)));
    check(a.subarray(87,97).toString('hex')==='a4010103272006215820'&&r.publicKeyAlgorithm===-8);
    const pub=decode(r.publicKey);
    check(pub.length===44&&pub.subarray(12).equals(a.subarray(97)));
    profile.key=crypto.createPublicKey({key:pub,format:'der',type:'spki'});
    check(profile.key.asymmetricKeyType==='ed25519');
    profile.id=cred.id;
    if(profile===second){
      check(primary.id&&primary.id!==profile.id&&!primary.key.equals(profile.key));
      return 'registered-second';
    }
    if(profile===replacement){
      for(const old of [primary,second])check(old.id&&old.id!==profile.id&&!old.key.equals(profile.key));
      return 'registered-replacement';
    }
    if(profile.index){
      for(const old of [primary,second,...extra.slice(0,profile.index-3)])
        check(old.id&&old.id!==profile.id&&!old.key.equals(profile.key));
      return 'registered-'+profile.index;
    }
    return 'registered';
  }
  check(id===cred.id&&a.length===37&&(resident?r.userHandle===handle:r.userHandle==null));
  const sig=decode(r.signature);
  check(crypto.verify(null,Buffer.concat([a,sha(client)]),key,sig));
  check(!crypto.verify(null,Buffer.concat([a,sha('different challenge')]),key,sig));
  if(profile.index)return 'verified-'+profile.index;
  return profile===second?'verified-second':profile===replacement?'verified-replacement':'verified';
}
const server=https.createServer(tls,async(req,res)=>{
  try{
    const host=req.headers.host.split(':')[0], path=req.url, origin='https://'+rp+':'+server.address().port;
    check(req.headers.host===host+':'+server.address().port&&[rp,'other.test'].includes(host));
    if(req.method==='GET'){
      if(path==='/options'){
        check(current&&!current.create&&current.host===host);
        return send(res,'/options',200,JSON.stringify(current.opts),'application/json');
      }
      if(path==='/home'){
        check(host===rp&&session&&req.headers.cookie==='__Host-login='+session.token);
        return send(res,'/home',200,page.split('<script>')[0]
          .replace('Mira',session.account).replace('Bitte bestätigen','Angemeldet als '+session.account)
          .replace('Anmeldung ausstehend','Willkommen zurück. Die neue Ausgabe ist bereit.')+'</body></html>');
      }
      return send(res,path,200,options(path,host));
    }
    check(req.method==='POST'&&path==='/verify'&&host===rp);
    check(req.headers.origin===origin&&req.headers['content-type']==='application/json');
    const chunks=[];
    for await(const chunk of req)chunks.push(chunk);
    const {account}=current.profile;
    const result=verify(JSON.parse(Buffer.concat(chunks)),origin);
    const ok=/^verified(?:-(?:second|replacement|[3-9]|1[0-7]))?$/.test(result);
    if(ok)session={account,token:crypto.randomBytes(24).toString('hex')};
    send(res,result,200,JSON.stringify({status:ok?'Angemeldet als '+account:'Schlüssel erstellt',
      detail:ok?'Willkommen zurück. Die neue Ausgabe ist bereit.':'Der Zugang ist eingerichtet.'}),
      'application/json',ok?{'Set-Cookie':'__Host-login='+session.token+'; Secure; HttpOnly; Path=/; SameSite=Lax'}:{});
  }catch{send(res,'unexpected',400,'');}
});
server.listen(0,'127.0.0.1',()=>console.log(server.address().port));
"""


@contextmanager
def site(tmp, *, resident=False):
    page = PAGE.replace('WebAuthn', 'Passkey mit PIN').replace('Studio', 'Mira') if resident else PAGE
    (tmp / 'site.html').write_text(page)
    (tmp / 'new.js').write_text(REGISTER)
    (tmp / 'login.js').write_text(SIGN_IN)
    cert = tmp / 'cert.pem'
    subprocess.run(['openssl', 'req', '-new', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(tmp / 'key.pem'), '-out', str(cert), '-days', '1',
                    '-subj', '/CN=Atelier', '-addext', 'subjectAltName=DNS:atelier.test,DNS:other.test',
                    '-addext', 'basicConstraints=critical,CA:FALSE',
                    '-addext', 'keyUsage=critical,digitalSignature',
                    '-addext', 'extendedKeyUsage=serverAuth'], check=True, stderr=subprocess.PIPE)
    with subprocess.Popen(['node', '-e', SERVER, 'resident' if resident else 'legacy'],
                          cwd=tmp, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, text=True) as process:
        try:
            port = int(process.stdout.readline())
            yield [(f'{name}.test:{port}', cert) for name in ('atelier', 'other')]
        finally:
            process.terminate()


def select_post(vm, *, fullscreen=False):
    x, y = (vm.WIDTH - 86, 79) if fullscreen else (1140, 178)
    for _ in range(10):
        time.sleep(.15)
        frame = desktop.capture(vm)
        if desktop.crop(frame, x, y, 1, 1).hex() in ('006e65', '026b65'):
            break
        vm.key('right')


def exercise(tmp, pins, screens):
    expected = []
    drive = (tmp / 'studio.img', secrets.token_hex(16))

    def verify(*events):
        expected.extend(events)
        actual = (tmp / 'events').read_text('ascii').splitlines()
        require(actual == expected, f'Unexpected request at step {len(expected)}')

    def visit(path, other=False):
        vm.key('l', 'ctrl')
        vm.type('https://' + pins[int(other)][0] + path)
        expect('ret', 'BROWSER HTTP status=0xc8 ')
        verify(path)

    def expect(key, marker):
        offset = len(vm.log())
        vm.key(key)
        wait_log(offset, marker)

    def wait_log(offset, marker):
        end = time.monotonic() + 16
        while marker not in vm.log()[offset:]:
            require(time.monotonic() < end, f'Missing {marker}')
            time.sleep(.025)

    def capture(name):
        time.sleep(.25)
        if screens:
            (screens / ('WebAuthn-' + name + '.ppm')).write_bytes(vm.snap())

    def review(path, other=False):
        visit(path, other)
        if path in ('/new', '/duplicate'):
            expect('f7', 'ZUNDER WEBAUTHN REVIEW')
        else:
            expect('f7', 'ZUNDER FETCH REVIEW')
            time.sleep(.25)
            expect('ret', 'ZUNDER WEBAUTHN REVIEW')
            verify('/options')
        time.sleep(.25)
        verify()

    def confirm(event, click=False):
        offset = len(vm.log())
        if click:
            vm.click(1112, 592)
        else:
            vm.key('spc')
        wait_log(offset, 'ZUNDER WEBAUTHN COMPLETE')
        wait_log(offset, 'ZUNDER FETCH REVIEW')
        verify()
        select_post(vm)
        expect('ret', 'ZUNDER FETCH RESPONSE')
        verify(event)
        time.sleep(.35)

    @contextmanager
    def machine(folder, disk):
        path = tmp / folder
        path.mkdir()
        with guest(path, pins, test_drive=disk) as machine:
            toggle(machine, 'ONLINE')
            yield machine
            require(not any(word in machine.log() for word in
                            ('clientDataJSON', 'attestationObject', '__Host-login=', '"signature"')),
                    'Unexpected credential data in guest output')

    with machine('registration', drive) as vm:
        review('/new')
        capture('create')
        start = len(vm.log())
        vm.key('ret')
        time.sleep(.25)
        require('WEBAUTHN COMPLETE' not in vm.log()[start:], 'Enter approved a key')
        expect('esc', 'ZUNDER WEBAUTHN CANCEL')
        verify()
        review('/new')
        confirm('registered')
        print('WEBAUTHN REGISTER PASS | explicit presence, Ed25519 COSE key, none attestation')
        review('/duplicate')
        expect('spc', 'ZUNDER WEBAUTHN REFUSED')
        verify()
    with machine('return', drive) as vm:
        for path in ('/mismatch', '/unknown', '/expired', '/other'):
            review(path, path == '/other')
            expect('spc', 'ZUNDER WEBAUTHN REFUSED')
            verify()
        print('WEBAUTHN SCOPE PASS | RP ID, unknown key, timeout, excluded credential and origin isolation')
        review('/login')
        capture('get')
        confirm('verified', click=True)
        capture('signed-in')
        frame = desktop.capture(vm)
        visit('/home')
        time.sleep(.3)
        require(desktop.crop(frame, 402, 393, 485, 132) ==
                desktop.crop(desktop.capture(vm), 402, 393, 485, 132),
                'Signed-in UI differs from the protected page')
        print('WEBAUTHN LOGIN PASS | reboot, fresh challenge, verified signature, HTTPS session and DOM')
    with machine('separate', (tmp / 'other.img', secrets.token_hex(16))) as vm:
        review('/login')
        expect('spc', 'ZUNDER WEBAUTHN REFUSED')
        verify()
    print('WEBAUTHN VOLUME PASS | separate encrypted volume cannot use previous credential')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path, help='existing folder for public UI screenshots')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        with site(tmp) as pins:
            exercise(tmp, pins, args.screens)
