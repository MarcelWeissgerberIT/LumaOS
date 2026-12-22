"""Verify native HTTPS document navigation in a temporary ARM64 guest.

Both origins use loopback TLS peers with independent leaf certificates.
The network driver must revalidate the destination and preserve the rules
for cookies, document ownership, subresources and explicit Fetch calls.
"""
from pathlib import Path
import secrets
import subprocess
import tempfile
import time

import desktop
from test_forms import wait_color
from test_https import certificate
from test_system import require
from test_zunder import guest, load, toggle


SERVER = r"""
const https=require('node:https'), fs=require('node:fs'), gzip=require('node:zlib').gzipSync;
const html='<p id="out" style="background:#abcddd">Über Größe und Glück</p>'+
           '<script>fetch("/proof").then(r=>r.text()).then(s => document.getElementById("out").innerText = s);</script>';
const type='text/html; Charset = "ISO-8859-1"';
const host=name=>'https://'+name+'.test:'+servers[name].address().port;
function server(name){
  const options={key:fs.readFileSync(name+'/key.pem'),cert:fs.readFileSync(name+'/cert.pem'),
                 minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
                 ciphers:'TLS_CHACHA20_POLY1305_SHA256'};
  return https.createServer(options,(req,res)=>{
    const send=(code,data='',headers={})=>{
      const body=Buffer.from(data);
      res.writeHead(code,{'Content-Type':'text/html','Content-Length':body.length,...headers});
      res.end(body);
    };
    fs.appendFileSync('events',name+' '+req.url+' '+(req.headers.cookie||'-')+'\n');
    if(req.method!=='GET'||req.headers.host!==host(name).slice(8))return send(400);
    const redirect=(code,to,headers={})=>send(code,'',{Location:to,...headers});
    if(name==='second'){
      switch(req.url){
        case '/seed': return send(200,'<p>Ready</p>',{'Set-Cookie':'strict=2; Secure; SameSite=Strict; Path=/'});
        case '/entry': return redirect(302,'/dir/a',{'Set-Cookie':'target=2; Secure; SameSite=Lax; Path=/'});
        case '/dir/a': return redirect(303,'../page');
        case '/page': return redirect(307,'./home');
        case '/home': return redirect(308,'?lang=de');
        case '/home?lang=de': return send(200,gzip(Buffer.from(html,'latin1')),
          {'Content-Type':type,'Content-Encoding':'gzip'});
        case '/proof': return send(200,'ok',{'Content-Type':'text/plain'});
        case '/utf8': return send(200,html,{'Content-Type':'text/html; charset=utf-8'});
        case '/latin': return send(200,Buffer.from(html,'latin1'),{'Content-Type':'text/html;charset=latin1'});
        case '/overflow': return send(200,gzip(Buffer.alloc(524289,233)),
          {'Content-Type':type,'Content-Encoding':'gzip'});
      }
    }else{
      switch(req.url){
        case '/begin':return redirect(301,host('second')+'/entry',
          {'Set-Cookie':'source=1; Secure; SameSite=Lax; Path=/'});
        case '/loop': return redirect(301,'/again');
        case '/again': return redirect(308,'/loop');
        case '/downgrade': return redirect(302,host('second').replace('https:','http:')+'/unsafe');
        case '/scheme': return redirect(307,'//second.test/unsafe');
        case '/unsafe': return redirect(301,'https://u@second.test/unsafe');
        case '/large': return redirect(303,'/'+'a'.repeat(512));
        case '/twice': return redirect(301,['/a','/b']);
        case '/foreign': return redirect(308,host('second')+'/entry?code=test');
        case '/other': return redirect(301,'https://unlisted.test/entry');
        case '/fetch': return send(200,'<p id="out">Ready</p><script>fetch("/start").then(r => r.text()).then(s => document.getElementById("out").innerText = s);</script>');
        case '/start': return redirect(301,'/not-allowed');
        case '/style': return send(200,'<link rel="stylesheet" href="/start.css"><p>CSS</p>');
        case '/start.css':return redirect(308,'/not-allowed');
      }
      if(/^\/step\d$/.test(req.url))return redirect(302,'/step'+(Number(req.url[5])+1));
    }
    send(404);
  });
}
const servers={first:server('first'),second:server('second')};
servers.first.listen(0,'127.0.0.1',()=>servers.second.listen(0,'127.0.0.1',()=>
  console.log(host('first'),host('second'))));
"""


def run(vm, tmp, first, second):
    def events():
        return (tmp / 'events').read_text('ascii').splitlines()

    def visit(origin, path, status=200):
        load(vm, origin + path, f'BROWSER HTTP status={status:#x} ')

    def body():
        wait_color(vm, 790, 254, 'abcddd')
        return desktop.crop(desktop.capture(vm), 390, 251, 425, 18)

    def address():
        return desktop.crop(desktop.capture(vm), 570, 178, 500, 24)

    def fetch():
        desktop.expect_event(vm, lambda: vm.key('f7'), 'ZUNDER FETCH REVIEW')
        wait_color(vm, 390, 185, 'e3f6f1')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'ZUNDER FETCH RESPONSE')

    toggle(vm, 'ONLINE')
    visit(second, '/seed')
    visit(first, '/begin')
    expected = ['second /seed -', 'first /begin -', 'second /entry -',
                'second /dir/a target=2', 'second /page target=2', 'second /home target=2',
                'second /home?lang=de target=2']
    require(events() == expected, 'Unexpected navigation or cross-origin cookie')
    require(vm.log().count('ZUNDER HTTPS REDIRECT') == 5, 'Redirect count')
    rendered = body()
    final = address()
    fetch()
    require(events()[-1].startswith('second /proof '), 'Wrong proof or final origin')
    visit(second, '/home?lang=de')
    require(body() == rendered and address() == final, 'Final address did not commit')
    visit(second, '/utf8')
    require(body() == rendered, 'Compressed ISO-8859-1 display differs from UTF-8')
    visit(second, '/latin')
    require(body() == rendered, 'ISO-8859-1 display differs from UTF-8')
    visit(second, '/overflow')
    time.sleep(.25)
    require(desktop.crop(desktop.capture(vm), 390, 251, 425, 18) != rendered,
            'Oversized conversion reused prior document')
    print('HTTPS NAVIGATION PASS | 301, 302, 303, 307, 308, origin, cookies, relative paths, proof and Latin-1')
    for path in ('/loop', '/step0', '/downgrade', '/scheme', '/unsafe', '/large', '/twice', '/foreign'):
        start = len(events())
        visit(first, path, 13)
        seen = [item.split()[1] for item in events()[start:]]
        want = {'/loop': ['/loop', '/again'], '/step0': [f'/step{i}' for i in range(6)]}.get(path, [path])
        require(seen == want, f'Unexpected traffic for {path}')
    visit(first, '/other', 10)
    visit(first, '/fetch')
    fetch()
    visit(first, '/style')
    desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), 'ZUNDER ASSET REFUSED')
    require(all('/not-allowed' not in e for e in events()), 'Redirect escaped document navigation')
    print('HTTPS REDIRECT POLICY PASS | cycle, limit, downgrade, untrusted destination, Fetch and asset rules')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        certs = []
        for name in ('first', 'second'):
            (tmp / name).mkdir()
            certs.append(certificate(tmp / name, 'cert.pem', san='127.0.0.1,DNS:' + name + '.test'))
        with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdout=subprocess.PIPE, text=True) as peer:
            try:
                first, second = peer.stdout.readline().split()
                pins = [(host[8:], cert) for host, cert in zip([first, second], certs)]
                with guest(tmp, pins, test_drive=(tmp / 'disk.img', secrets.token_hex(16))) as vm:
                    run(vm, tmp, first, second)
            finally:
                peer.terminate()
