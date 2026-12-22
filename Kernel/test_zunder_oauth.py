"""Authorization code + PKCE with two pinned HTTPS peers on loopback only.

The application owns the verifier and the access token. The guest handles
normal browser redirects, a provider login form, and opaque session cookies.
The temporary test services use Node built-ins. There are no real accounts.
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
from test_system import require
from test_zunder import guest


SERVER = r"""
const https=require('node:https'), crypto=require('node:crypto'), fs=require('node:fs');
const input=require('node:readline').createInterface({input:process.stdin});
const client='nordlicht', badStateClient='nordlicht-negative', duplicateClient='nordlicht-duplicate';
const pickerClient='nordlicht-picker', denyClient='nordlicht-denied', mixedClient='nordlicht-mixed';
const probes=['/post307','/post308','/return308','/limit'];
const formType='application/x-www-form-urlencoded';
const loopback='127.0.0.1';
const tls={
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
  ciphers:'TLS_CHACHA20_POLY1305_SHA256'
};
function keys(folder){
  return {...tls,key:fs.readFileSync(folder+'/key.pem'),cert:fs.readFileSync(folder+'/cert.pem')};
}
const appKeys=keys('app'), idpKeys=keys('provider');
const event=name=>fs.appendFileSync('events',name+'\n');
const privateValues=new Set();
function random(bytes=32){
  const value=crypto.randomBytes(bytes).toString('base64url');
  privateValues.add(value);
  return value;
}
const s256=verifier=>crypto.createHash('sha256').update(verifier,'ascii').digest('base64url');
function same(a,b){
  const left=Buffer.from(a), right=Buffer.from(b);
  return left.length===right.length && crypto.timingSafeEqual(left,right);
}
function exact(params,keys){
  return [...params].length===keys.length && keys.every(k=>params.has(k));
}
function check(condition){
  if(!condition)throw Error('unexpected fixture request');
}
function send(res,status,body='',headers={}){
  res.writeHead(status,{'Content-Type':'text/html','Content-Length':Buffer.byteLength(body),
                        'Cache-Control':'no-store',...headers});
  res.end(body);
}
function json(res,status,object){
  send(res,status,JSON.stringify(object),{'Content-Type':'application/json'});
}
function cookie(name,value,policy='Lax'){
  return name+'='+value+'; Secure; HttpOnly; Path=/; SameSite='+policy+'; Max-Age='+(value?120:0);
}
function cookieId(req,name){
  const pair=req.headers.cookie||'';
  check(pair.startsWith(name+'=') && !pair.includes(';'));
  return pair.slice(name.length+1);
}
function peer(keys,handle){
  return https.createServer(keys,async(req,res)=>{
    try{
      let body='';
      for await (const chunk of req){
        body+=chunk.toString('ascii');
        check(body.length<=4096);
      }
      if(req.method==='POST'){
        check(req.headers['content-type']===formType && Number(req.headers['content-length'])===body.length);
      }else check(req.method==='GET' && !body);
      // The fixture only accepts origin-form request targets.
      check(req.url.startsWith('/') && !req.url.startsWith('//'));
      await handle(req,res,new URL(req.url,'https://'+req.headers.host),new URLSearchParams(body));
    }catch{
      event('unexpected request');
      if(!res.headersSent)send(res,500);
    }
  });
}
let appOrigin, providerOrigin, callback, providerPort;
// Optional wire-format fixtures run only with a private socket NIC. All
// token/profile traffic always uses numeric loopback, including in this mode.
let google, github, fixtureClient, tokenPath, profilePath, authorizePath, consentPath;
const picker=id=>id===pickerClient || id===fixtureClient;
const googleScope='openid email profile';
const githubScope='read:user user:email';
const grantedScope=()=>google?googleScope:github?'read:user,user:email':'profile';
const secret=random();
const chooser='<title>Nordlicht ID</title><form method="get" action="/accounts/select">'+
    '<button name="account" value="studio">Studio</button></form>';
const signInPath=()=>google?'/signin/v2/identifier':github?'/login':'/signin';
const continueKey=()=>github?'return_to':'continue';

// Issuer state never shares objects with the web application. Bind a form
// to the initiating browser, then bind a short-lived code to this PKCE
// challenge and the exact registered redirect URI.
function provider(account){
  const forms=new Map(), codes=new Map(), access=new Set();
  let declined=false, prior;
  function grant(res,form,repeat){
    const code=(google?'4/0_':'')+random();
    privateValues.add(code);
    codes.set(code,{challenge:form.challenge,client:form.client,redirect:form.redirect,
                    until:Date.now()+60000});
    event(repeat?'authorized again':'approved');
    const result=new URLSearchParams({code,state:form.state});
    if(google){
      result.set('iss',providerOrigin);
      result.set('scope',googleScope);
      result.set('authuser','0');
      result.set('prompt',repeat?'none':'consent');
    }
    if(form.client===duplicateClient)result.append('state',form.state);
    // Only the explicit consent in the private two-origin test can
    // establish a provider session. Rotate its ID on a verified return.
    if(fixtureClient){
      check(repeat ? prior : form.authenticated && form.selected);
      prior={id:random(),form,until:Date.now()+120000};
    }
    send(res,repeat?302:303,'',{Location:form.redirect+(fixtureClient?'&':'?')+result,
         'Set-Cookie':cookie('__Host-provider',prior?prior.id:'')});
  }
  return peer(idpKeys,(req,res,url,body)=>{
    if(url.pathname===tokenPath || url.pathname===profilePath){
      check(url.origin==='https://'+loopback+':'+providerPort && !url.search && !req.headers.cookie);
      if(url.pathname===profilePath){
        check(req.method==='GET' && access.has(req.headers.authorization));
        event('profile');
        if(google)return json(res,200,{sub:'100000000000000000001',name:'Studio'});
        if(github)return json(res,200,{id:100001,login:'studio'});
        return json(res,200,{name:'Nordlicht',projects:2,aurora:'Freigabe erteilt',fjord:'2 neue Skizzen'});
      }
      const fields=['grant_type','code','client_id','redirect_uri','code_verifier'];
      if(fixtureClient){
        fields.push('client_secret');
        check(same(body.get('client_secret'),secret) && req.headers.accept==='application/json');
      }
      check(req.method==='POST' && exact(body,fields));
      check(body.get('grant_type')==='authorization_code' &&
            (fixtureClient ? body.get('client_id')===fixtureClient : [client,pickerClient].includes(body.get('client_id'))));
      const code=body.get('code'), grant=codes.get(code);
      // Consume in the same event-loop turn, including on rejected requests.
      codes.delete(code);
      if(!grant || Date.now()>grant.until || grant.client!==body.get('client_id') ||
          body.get('redirect_uri')!==grant.redirect || !same(grant.challenge,s256(body.get('code_verifier')))){
        event('grant rejected');
        return json(res,400,{error:'invalid_grant'});
      }
      const token=random();
      access.add('Bearer '+token);
      event('exchanged');
      return json(res,200,{access_token:token,token_type:'Bearer',scope:grantedScope()});
    }

    check(url.origin===providerOrigin && !req.headers.authorization);
    if(req.method==='GET' && url.pathname==='/cycle'){
      event('cycle');
      return send(res,302,'',{Location:'/cycle'});
    }
    if(!fixtureClient && probes.includes(url.pathname)){
      if(req.method==='GET'){
        check(url.searchParams.get('redirect_uri')===callback);
        event('probe');
        if(url.pathname==='/return308'){
          const query=new URLSearchParams({error:'access_denied',state:url.searchParams.get('state')});
          return send(res,308,'',{Location:callback+'?'+query});
        }
        if(url.pathname==='/limit'){
          const length=2049-providerOrigin.length-url.pathname.length;
          return send(res,307,'',{Location:'?step='.padEnd(length,'x')});
        }
        return send(res,200,'<form method="post" action="'+url.pathname+'">'+
          '<button name="review" value="once">OK</button></form>');
      }
      check(req.headers.origin===providerOrigin && exact(body,['review']) && body.get('review')==='once');
      event('one post');
      return send(res,req.url==='/post307'?307:308,'',{Location:'/unused'});
    }
    if(req.method==='GET' && url.pathname===authorizePath){
      const q=url.searchParams;
      const repeat=fixtureClient && req.headers.host===account.fixture+':443';
      const fields=['client_id','redirect_uri','scope','state','code_challenge','code_challenge_method'];
      if(!github || repeat){
        fields.push('response_type');
        check(q.get('response_type')==='code');
      }
      if(google){
        fields.push('response_mode');
        check(q.get('response_mode')==='query');
      }
      if(repeat){
        fields.push(google?'prompt':'allow_signup');
        check(q.get('scope')===(google?googleScope:githubScope) &&
              (google?q.get('prompt')==='none':q.get('allow_signup')==='false'));
      }else if(google){
        fields.push('nonce','prompt','include_granted_scopes','access_type','login_hint','hl','hd',
                    'display','enable_granular_consent');
        check(/^\+\/[A-Za-z0-9+/]{41}=$/.test(q.get('nonce')) &&
              q.get('scope')===googleScope && q.get('display')==='page' &&
              q.get('enable_granular_consent')==='true' && q.get('prompt')==='consent select_account');
      }else if(github){
        fields.push('allow_signup','prompt','login');
        check(q.get('scope')===githubScope && q.get('allow_signup')==='false' &&
              q.get('prompt')==='select_account' && q.get('login')==='studio');
      }else check(q.get('scope')==='profile');
      if(fixtureClient){
        check(q.get('client_id')===fixtureClient && q.get('state').length===1024 &&
              q.get('state').startsWith('+/') && q.get('state').endsWith('=='));
      }else{
        check([client,badStateClient,duplicateClient,pickerClient,denyClient,mixedClient].includes(q.get('client_id')) &&
              /^[A-Za-z0-9_-]{32}$/.test(q.get('state')));
      }
      check(exact(q,fields) && q.get('redirect_uri')===callback &&
            q.get('code_challenge_method')==='S256' && /^[A-Za-z0-9_-]{43}$/.test(q.get('code_challenge')));
      const id=random(), csrf=random();
      // A deliberately nonconforming fixture client exercises the
      // browser's refusal to request a callback with a different state.
      const state=q.get('client_id')===badStateClient ? random(24) : q.get('state');
      const pending={csrf,state,challenge:q.get('code_challenge'),
                     client:q.get('client_id'),redirect:q.get('redirect_uri')};
      event('authorize');
      if(repeat && req.headers.cookie){
        check(prior && Date.now()<prior.until &&
              same(cookieId(req,'__Host-provider'),prior.id) && prior.form.client===pending.client &&
              prior.form.redirect===pending.redirect && prior.form.state!==pending.state &&
              prior.form.challenge!==pending.challenge);
        return grant(res,pending,true);
      }
      check(!req.headers.cookie);
      if(repeat && google){
        // prompt=none cannot initiate a login when there is no session.
        const answer=new URLSearchParams({error:'login_required',state,iss:providerOrigin});
        event('no provider session');
        return send(res,302,'',{Location:pending.redirect+'&'+answer});
      }
      forms.set(id,pending);
      if(fixtureClient && !declined){
        // The first attempt offers cancellation before any credentials.
        // A second attempt must start from a new app-issued authorization.
        return send(res,200,'<title>Nordlicht ID</title><form method="post" action="/cancel">'+
          '<input type="hidden" name="csrf" value="'+csrf+'">'+
          '<button name="decision" value="deny">Abbrechen</button></form>',
          {'Set-Cookie':cookie('__Host-provider',id,'Strict')});
      }
      if(q.get('client_id')===pickerClient){
        // The generic test also exercises a pre-existing sign-in.
        return send(res,200,chooser,{'Set-Cookie':cookie('__Host-provider',id,'Strict')});
      }
      if([denyClient,mixedClient].includes(q.get('client_id'))){
        const answer=new URLSearchParams({error_description:'The user denied access.',state});
        if(q.get('client_id')===denyClient)answer.set('error','access_denied');
        else answer.set('code',random());
        return send(res,302,'',{Location:callback+'?'+answer});
      }
      // Keep the entire private continuation out of EL0. It is longer
      // than the public 512-byte address bar and needs an origin cookie.
      const continuation=fixtureClient?req.url:random(480);
      forms.get(id).continuation=continuation;
      const redirect=signInPath()+'?'+new URLSearchParams({[continueKey()]:continuation});
      check(redirect.length>512 && redirect.length+providerOrigin.length<=2048);
      // The reviewed authorization is a GET, even at the first response.
      return send(res,fixtureClient?307:302,'',{Location:redirect,'Set-Cookie':cookie('__Host-provider',id)});
    }
    if(req.method==='GET' && url.pathname===signInPath()){
      const id=cookieId(req,'__Host-provider'), pending=forms.get(id);
      check(pending && exact(url.searchParams,[continueKey()]) &&
            url.searchParams.get(continueKey())===pending.continuation);
      event('sign in');
      const csrf=pending.csrf;
      const html='<title>Nordlicht ID</title><form method="post" action="/login">'+
          '<input type="hidden" name="csrf" value="'+csrf+'">'+
          '<input type="text" name="user" required placeholder="Benutzername">'+
          '<input type="password" name="password" required placeholder="Passwort">'+
          '<button>Anmelden</button></form>';
      return send(res,200,html,{'Set-Cookie':cookie('__Host-provider',id,'Strict')});
    }
    if(req.method==='GET' && req.url==='/accounts?step=signed-in'){
      const pending=forms.get(cookieId(req,'__Host-provider'));
      check(fixtureClient && pending && pending.authenticated);
      event('handoff');
      return send(res,301,'',{Location:'accounts'});
    }
    if(req.method==='GET' && req.url==='/accounts'){
      const pending=forms.get(cookieId(req,'__Host-provider'));
      check(fixtureClient && pending && pending.authenticated);
      event('accounts');
      return send(res,200,chooser);
    }
    if(req.method==='GET' && req.url==='/accounts/select?account=studio'){
      const id=cookieId(req,'__Host-provider'), pending=forms.get(id);
      check(pending && picker(pending.client) && !pending.selected &&
            (!fixtureClient || pending.authenticated));
      event('select');
      pending.selected=random(480);
      if(fixtureClient)return send(res,307,'',{Location:'approval?step=selected'});
      return send(res,302,'',{Location:'/consent?continue='+pending.selected});
    }
    if(req.method==='GET' && req.url==='/accounts/approval?step=selected'){
      const pending=forms.get(cookieId(req,'__Host-provider'));
      check(fixtureClient && pending && pending.authenticated && pending.selected);
      event('decision');
      // Exactly 2,048 bytes after replacing the query on the new path.
      const base=providerOrigin+url.pathname+'?continue=';
      pending.selected=pending.selected.padEnd(2048-base.length,'x');
      return send(res,308,'',{Location:'?continue='+pending.selected});
    }
    if(req.method==='GET' && url.pathname===(fixtureClient?'/accounts/approval':'/consent')){
      const pending=forms.get(cookieId(req,'__Host-provider'));
      check(pending && pending.selected && exact(url.searchParams,['continue']) &&
            pending.selected===url.searchParams.get('continue') && (!fixtureClient || url.href.length===2048));
      event('consent');
      return send(res,200,'<title>Nordlicht ID</title><form method="post" action="'+consentPath+'">'+
        '<input type="hidden" name="authenticity_token" value="'+pending.csrf+'">'+
        '<button name="decision" value="allow">Profil freigeben</button></form>');
    }
    check(req.method==='POST' && req.headers.origin===providerOrigin);
    const id=cookieId(req,'__Host-provider'), form=forms.get(id);
    if(req.url==='/cancel'){
      check(fixtureClient && !declined && form && exact(body,['csrf','decision']) &&
            body.get('csrf')===form.csrf && body.get('decision')==='deny');
      declined=true;
      forms.delete(id);
      const answer=new URLSearchParams({error:'access_denied',state:form.state});
      if(google)answer.set('iss',providerOrigin);
      if(github){
        answer.set('error_description','The user declined the authorization request.');
        answer.set('error_uri','/apps/oauth-apps/troubleshooting-authorization-request-errors/#access-denied');
      }
      event('cancelled');
      return send(res,303,'',{Location:form.redirect+'&'+answer,
                              'Set-Cookie':cookie('__Host-provider','','Strict')});
    }
    if(req.url===consentPath){
      check(form && picker(form.client) && form.selected &&
            exact(body,['authenticity_token','decision']) && body.get('authenticity_token')===form.csrf &&
            body.get('decision')==='allow');
    }else{
      check(req.url==='/login' && form && !form.authenticated && form.client!==pickerClient &&
            exact(body,['csrf','user','password']) && body.get('csrf')===form.csrf &&
            body.get('user')===account.user && body.get('password')===account.password);
      if(fixtureClient){
        form.authenticated=true;
        form.csrf=random();
        event('signed in');
        return send(res,303,'',{Location:'accounts?step=signed-in'});
      }
    }
    forms.delete(id);
    grant(res,form,false);
  });
}

// Back-channel HTTPS validates the issuer's distinct loopback certificate.
// A token or verifier never reaches the browser, even on a failed exchange.
function backchannel(path,body,headers){
  return new Promise((resolve,reject)=>{
    const req=https.request({...tls,hostname:loopback,port:providerPort,ca:idpKeys.cert,
        method:body?'POST':'GET',path,headers,agent:false},res=>{
      let text='';
      res.on('data',chunk=>text+=chunk);
      res.on('error',reject);
      res.on('end',()=>{
        try{resolve({status:res.statusCode,data:JSON.parse(text)});}
        catch(err){reject(err);}
      });
    });
    req.on('error',reject);
    req.setTimeout(5000,()=>req.destroy(Error('fixture timeout')));
    req.end(body);
  });
}
// Serve the same cards filled in on the next authenticated page load. The
// guest test can then verify the exact pixels from both textContent writes.
function dashboard(data,filled){
  return `<html><head><title>Nordlicht</title><style>
    body { color:#173b54; }
    .top {display:flex; background:#135855; color:white; padding:12px 18px; gap:18px}
    .top b {flex:1; color:#a0f2ce}
    h1 {color:#173b54}
    section {display:grid; grid-template-columns:1fr 1fr; gap:12px}
    article {background:#e3f6f1; padding:12px 16px}
    article b {color:#006557}
    .blue {background:#e9f1fb}
    .blue b {color:#365b91}
    .bottom {display:flex; background:#edf2f5; padding:12px 18px; gap:12px}
    .bottom b {flex:1}
    </style></head><body>
    <div class="top"><b>NORDLICHT</b><span>Angemeldet</span></div>
    <h1>Deine Projekte</h1>
    <section>
      <article><b>Aurora</b><p>Startseite</p><p id="a">${filled?data.aurora:'Status abrufen'}</p></article>
      <article class="blue"><b>Fjord</b><p>Illustration</p><p id="b">${filled?data.fjord:'Status abrufen'}</p></article>
    </section>
    <h2>Heute im Studio</h2>
    <div class="bottom"><b>Entwürfe gemeinsam ansehen</b><span>15:00 Uhr</span></div>
    <script>fetch('/api/projects').then(r=>r.json()).then(data=>{
      document.getElementById('a').textContent=data.aurora;
      document.getElementById('b').textContent=data.fjord;
    });</script></body></html>`;
}
function application(){
  const flows=new Map(), sessions=new Map();
  return peer(appKeys,async(req,res,url,fields)=>{
    check(url.origin===appOrigin && !req.headers.authorization);
    if(fixtureClient && (req.url==='/signout' || req.url==='/logout')){
      const id=cookieId(req,'__Host-app'), session=sessions.get(id);
      check(session);
      if(req.url==='/signout'){
        check(req.method==='GET');
        session.csrf=random();
        event('sign out');
        return send(res,200,'<title>Nordlicht</title><form method="post" action="/logout">'+
            '<input type="hidden" name="csrf" value="'+session.csrf+'">'+
            '<button>Abmelden</button></form>');
      }
      check(req.method==='POST' && req.headers.origin===appOrigin && session.csrf &&
            exact(fields,['csrf']) && same(fields.get('csrf'),session.csrf));
      sessions.delete(id);
      event('logged out');
      return send(res,200,'<p>Abgemeldet</p>',{'Set-Cookie':cookie('__Host-app','')});
    }
    if(req.url==='/connect'){
      check(req.method==='GET' && !req.headers.cookie);
      event('connect');
      return send(res,200,'<title>Nordlicht</title><form action="/start-post" method="post">'+
        '<button name="provider" value="id">Mit Nordlicht ID anmelden</button></form>');
    }
    if(req.url==='/start-post'){
      check(req.method==='POST' && req.headers.origin===appOrigin && exact(fields,['provider']) &&
            fields.get('provider')==='id');
    }else check(req.method==='GET');
    const repeat=fixtureClient && req.url==='/resume';
    const mismatch=fixtureClient && req.url==='/mismatch';
    if(repeat || mismatch || probes.includes(req.url) ||
       ['/start','/invalid-state','/invalid-verifier','/duplicate','/plain','/wrong-port',
        '/google','/github','/bad-option','/wrong-endpoint','/cycle','/start-post','/deny','/mixed'].includes(req.url)){
      check(!req.headers.cookie);
      const id=random(), verifier=random();
      // Exercise exactly 1024 decoded bytes including escaped +, / and ==.
      // The inner base64url keeps even the nested login continuation bounded.
      const state=fixtureClient ?
          Buffer.concat([Buffer.from([251,255]),Buffer.from(random(573))]).toString('base64') : random(24);
      privateValues.add(state);
      // One negative trial loses the verifier on the application side.
      const client_id=fixtureClient || ({'/invalid-state':badStateClient,'/duplicate':duplicateClient,
                        '/start-post':pickerClient,'/deny':denyClient,'/mixed':mixedClient})[req.url]||client;
      flows.set(id,{state,client_id,repeat,verifier:req.url==='/invalid-verifier'?random():verifier,
                    until:Date.now()+120000});
      const query=new URLSearchParams({response_type:'code',client_id,
          redirect_uri:req.url==='/wrong-port'?providerOrigin+'/callback':callback,
          scope:'profile',state,code_challenge:s256(verifier),
          code_challenge_method:req.url==='/plain'?'plain':'S256'});
      // Public endpoints are never contacted. The ordinary test cancels
      // here. test_zunder_providers.py uses an isolated two-service NIC.
      let target=providerOrigin+'/authorize';
      if(repeat || mismatch){
        target=providerOrigin+':443'+authorizePath;
        query.set('scope',google?googleScope:githubScope);
        query.set(google?'prompt':'allow_signup',google?'none':'false');
        if(mismatch)query.set('redirect_uri',callback.replace(google?'=google':'=github',
                                                             google?'=github':'=google'));
      }else if(req.url==='/google' || req.url==='/wrong-endpoint'){
        target='https://accounts.google.com/o/oauth2/v2/auth';
        if(req.url==='/wrong-endpoint')target+='/other';
        query.set('client_id','sample.apps.googleusercontent.com');
        query.set('scope',googleScope);
        query.set('display','page');
        query.set('enable_granular_consent','true');
        const nonce=Buffer.concat([Buffer.from([251,255]),crypto.randomBytes(30)]).toString('base64');
        privateValues.add(nonce);
        query.set('nonce',nonce);
        query.set('prompt','consent select_account');
        query.set('include_granted_scopes','true');
        query.set('access_type','online');
        query.set('login_hint','user@example.invalid');
        query.set('hl','de-DE');
        query.set('hd','*');
      }else if(req.url==='/github' || req.url==='/bad-option'){
        target='https://github.com/login/oauth/authorize';
        query.delete('response_type');
        query.set('scope',githubScope);
        query.set('login','studio');
        query.set('allow_signup',req.url==='/github'?'false':'maybe');
        query.set('prompt','select_account');
      }else if(req.url==='/cycle' || probes.includes(req.url)){
        target=providerOrigin+req.url;
      }
      if(google)query.set('response_mode','query');
      event('start');
      return send(res,req.method==='POST'?303:302,'',{Location:target+'?'+query,
                              'Set-Cookie':cookie('__Host-flow',id)});
    }
    if(url.pathname===new URL(callback).pathname){
      const q=url.searchParams;
      if(fixtureClient){
        const key=google?'loginSocial':'authclient';
        check(url.href.startsWith(callback+'&') && q.getAll(key).length===1 &&
              q.getAll('tenant').length===1);
        q.delete(key);
        q.delete('tenant');
      }
      const id=cookieId(req,'__Host-flow'), flow=flows.get(id);
      flows.delete(id);
      check(flow && Date.now()<flow.until);
      if(!same(q.get('state'),flow.state)){
        event('state rejected');
        return send(res,400);
      }
      if(fixtureClient && q.get('error')==='access_denied'){
        check(google ? exact(q,['state','error','iss']) && q.get('iss')===providerOrigin :
              exact(q,['state','error','error_description','error_uri']) &&
              q.get('error_uri').endsWith('#access-denied'));
        event('denied');
        return send(res,200,'<p>Freigabe abgelehnt</p>',{'Set-Cookie':cookie('__Host-flow','')});
      }
      if(google && q.get('error')==='login_required'){
        check(flow.repeat && exact(q,['state','error','iss']) && q.get('iss')===providerOrigin);
        event('login required');
        return send(res,200,'<p>Bitte anmelden</p>',{'Set-Cookie':cookie('__Host-flow','')});
      }
      if(flow.client_id===denyClient){
        check(exact(q,['state','error','error_description']) && q.get('error')==='access_denied' &&
              q.get('error_description')==='The user denied access.');
        event('denied');
        return send(res,200,'<p>Freigabe abgelehnt</p>',{'Set-Cookie':cookie('__Host-flow','')});
      }
      if(google){
        check(exact(q,['code','state','iss','scope','authuser','prompt']) &&
              q.get('iss')===providerOrigin && q.get('scope')===googleScope &&
              q.get('authuser')==='0' && q.get('prompt')===(flow.repeat?'none':'consent') &&
              /^4\/0_[A-Za-z0-9_-]{43}$/.test(q.get('code')));
      }else check(exact(q,['code','state']) && /^[A-Za-z0-9_-]{43}$/.test(q.get('code')));
      event('callback');
      const params=new URLSearchParams({grant_type:'authorization_code',code:q.get('code'),
          client_id:flow.client_id,redirect_uri:callback,code_verifier:flow.verifier});
      if(fixtureClient)params.set('client_secret',secret);
      const body=params.toString();
      const redeem=()=>backchannel(tokenPath,body,{'Content-Type':formType,'Content-Length':body.length,
                                                  Accept:'application/json'});
      const reply=await redeem();
      if(reply.status===400 && reply.data.error==='invalid_grant')return send(res,400);
      check(reply.status===200 && reply.data.token_type==='Bearer' && reply.data.scope===grantedScope());
      const token=reply.data.access_token;
      if(fixtureClient){
        // Resolve the test identity from the authenticated profile before
        // granting an application session. No ID token is simulated.
        const user=await backchannel(profilePath,'',{Authorization:'Bearer '+token});
        check(user.status===200 && (google ? user.data.sub==='100000000000000000001' :
                                    user.data.id===100001 && user.data.login==='studio'));
      }
      const session=random();
      sessions.set(session,{token,filled:false,repeat:flow.repeat});
      event('session');
      // The callback is a GET even after the provider's consent POST.
      // Exercise framework-style relative redirects from both /wp-login.php
      // and /site/auth. The repeat sign-in keeps the older 303/302 path.
      const framework=fixtureClient && !flow.repeat;
      const target=framework?'finish?tenant=studio':fixtureClient?'/finish?tenant=studio':'/dashboard';
      return send(res,framework?307:303,'',{Location:target,'Set-Cookie':[
          cookie('__Host-flow',''),cookie('__Host-app',session)]});
    }
    if(fixtureClient && url.pathname.endsWith('/finish')){
      const session=sessions.get(cookieId(req,'__Host-app'));
      check(session && !req.headers.origin && req.method==='GET');
      const path=github && !session.repeat?'/site/finish':'/finish';
      if(req.url===path+'?tenant=studio'){
        event('tenant');
        return session.repeat ? send(res,302,'',{Location:'/dashboard?locale=de'}) :
                                send(res,308,'',{Location:'?locale=de'});
      }
      check(!session.repeat && req.url===path+'?locale=de');
      event('locale');
      return send(res,301,'',{Location:'/dashboard'});
    }
    check(req.url==='/dashboard' || req.url==='/api/projects' || (fixtureClient && req.url==='/dashboard?locale=de'));
    if(!req.headers.cookie){
      event('signed out');
      return send(res,401);
    }
    const session=sessions.get(cookieId(req,'__Host-app'));
    check(session);
    if(fixtureClient){
      check(url.pathname==='/dashboard');
      event('dashboard');
      return send(res,200,dashboard({},false));
    }
    const profile=await backchannel(profilePath,'',{Authorization:'Bearer '+session.token});
    check(profile.status===200 && profile.data.name==='Nordlicht' && profile.data.projects===2);
    if(req.url==='/api/projects'){
      session.filled=true;
      event('api');
      return json(res,200,{aurora:profile.data.aurora,fjord:profile.data.fjord});
    }
    event('dashboard');
    send(res,200,dashboard(profile.data,session.filled));
  });
}
input.once('line',line=>{
  const account=JSON.parse(line);
  privateValues.add(account.user);
  privateValues.add(account.password);
  google=account.fixture==='accounts.google.com';
  github=account.fixture==='github.com';
  fixtureClient=google?'sample.apps.googleusercontent.com':github?'studio-fixture':null;
  authorizePath=google?'/o/oauth2/v2/auth':github?'/login/oauth/authorize':'/authorize';
  consentPath=google?'/signin/oauth/consent':'/login/oauth/authorize';
  tokenPath=github?'/login/oauth/access_token':'/token';
  profilePath=google?'/v1/userinfo':github?'/user':'/profile';
  const auth=provider(account), app=application();
  auth.listen(0,loopback,()=>{
    providerPort=auth.address().port;
    providerOrigin=fixtureClient?'https://'+account.fixture:'https://10.0.2.2:'+providerPort;
    app.listen(0,loopback,()=>{
      appOrigin=fixtureClient?'https://studio.test:8443':'https://10.0.2.2:'+app.address().port;
      callback=appOrigin+(google?'/wp-login.php?loginSocial=google&tenant=studio':
                          github?'/site/auth?authclient=github&tenant=studio':'/callback');
      console.log(app.address().port,providerPort);
    });
  });
  input.once('line',()=>{
    const uart=fs.readFileSync('uart.log','utf8');
    const clean=![...privateValues].some(value=>uart.includes(value)) &&
      !/code_challenge=|code_verifier=|[?&](code|state|continue|return_to|step)=|__Host-|password=/.test(uart);
    console.log(clean?'clean':'sensitive');
  });
});
"""


@contextmanager
def services(tmp, fixture=None):
    # Browser requests arrive via QEMU's host alias or a private socket
    # fixture. Only the app makes the independent loopback token request.
    require(fixture in (None, 'github.com', 'accounts.google.com'), 'Unknown test fixture')
    certs = []
    for name, host in [('app', 'studio.test'), ('provider', fixture)]:
        folder = tmp / name
        folder.mkdir()
        san = '127.0.0.1,DNS:' + host if fixture else '10.0.2.2,IP:127.0.0.1'
        certs.append(certificate(folder, 'cert.pem', san=san))
    account = {'user': 'u' + secrets.token_hex(4), 'password': 'p+' + secrets.token_hex(6), 'fixture': fixture}
    with subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True) as child:
        try:
            # Nothing private is placed in the process arguments or events file.
            print(json.dumps(account), file=child.stdin, flush=True)
            ports = child.stdout.readline().split()
            require(len(ports) == 2 and ports[0] != ports[1], 'OAuth fixture did not start')
            pins = [(f'10.0.2.2:{int(port)}', cert) for port, cert in zip(ports, certs)]
            yield pins, account
            print('audit', file=child.stdin, flush=True)
            require(child.stdout.readline().strip() == 'clean', 'Unexpected private data in guest output')
        finally:
            child.terminate()


def exercise(tmp, vm, origin, account, screens, profile=None):
    def events():
        return (tmp / 'events').read_text('ascii').splitlines()

    # Avoid echoing raw guest output on failure.
    def wait(check, description, timeout=16):
        until = time.monotonic() + timeout
        while time.monotonic() < until:
            if check():
                return
            time.sleep(.025)
        raise RuntimeError(description)

    def expect(action, marker):
        offset = len(vm.log())
        path = tmp / 'events'
        before = path.stat().st_size if path.exists() else 0
        action()
        # A single confirmation can require several independent TLS
        # connections. Bound each idle period as well as total elapsed
        # time. Only fixed guest milestones or new fixture events count.
        started = time.monotonic()
        deadline = started + 16
        seen = (0, 0)
        while time.monotonic() < deadline:
            report = vm.log()[offset:]
            if marker in report:
                return report
            queued = report.partition('ZUNDER QUEUED')[2]
            # UART reads can split one line across polls. Accept only the
            # status field of a complete result, never print the raw log.
            raw, complete, _ = queued.partition('BROWSER HTTP status=')[2].partition(' bytes=')
            if marker.startswith('BROWSER HTTP') and complete:
                status_code = (int(raw, 16) if raw.startswith('0x') and 2 < len(raw) <= 5
                               and all(ch in '0123456789abcdef' for ch in raw[2:]) else 'unknown')
                raise RuntimeError(f'Unexpected status {status_code} waiting for {marker} '
                                   f'after {queued.count("ZUNDER OAUTH STEP")} provider steps')
            progress = (sum(report.count(code) for code in (
                'ZUNDER QUEUED', 'ZUNDER OAUTH STEP', 'ZUNDER OAUTH RETURN')),
                path.stat().st_size - before if path.exists() else 0)
            if progress != seen:
                seen = progress
                deadline = min(started + 60, time.monotonic() + 16)
            time.sleep(.025)
        raise RuntimeError(f'Missing {marker} (guest steps {seen[0]}, fixture progressed {seen[1] > 0})')

    def status(code):
        return f'BROWSER HTTP status={code:#x} '

    def color(x, y, value):
        return desktop.crop(desktop.capture(vm), x, y, 1, 1) == bytes.fromhex(value)

    def review():
        return color(390, 185, 'e3f6f1')

    def address_active():
        return color(700, 169, '00776d')

    def visit(path, marker):
        vm.key('l', 'ctrl')
        wait(address_active, 'Address bar did not gain focus')
        vm.type(origin + path)
        expect(lambda: vm.key('ret'), marker)

    def clear():
        expect(lambda: vm.key('k', 'ctrl'), 'ZUNDER COOKIES CLEARED')

    def begin(path):
        start = len(events()) if (tmp / 'events').exists() else 0
        log = len(vm.log())
        visit(path, 'ZUNDER OAUTH REVIEW')
        expected = profile if path == '/resume' else path[1:]
        if expected in ('google', 'github'):
            require('ZUNDER OAUTH ' + expected.upper() in vm.log()[log:], 'Missing provider profile')
        wait(review, 'Missing authorization review')
        require(events()[start:] == ['start'], 'Provider contacted before user consent')
        return start

    def sign_in(path, result):
        start = begin(path)
        if path == '/invalid-state':
            # Different client_id, state and S256 challenge, same two public
            # endpoints. No query parameter should change this panel.
            require(initial_panel == desktop.crop(desktop.capture(vm), 390, 222, 805, 375),
                    'Authorization panel depends on private parameters')
            if screens:
                (screens / 'Zunder-oauth-review.ppm').write_bytes(vm.snap())
        expect(lambda: vm.key('ret'), status(200))
        login_form(start)
        reply = expect(lambda: vm.key('ret'), result)
        if result == 'ZUNDER OAUTH BLOCKED':
            require('ZUNDER OAUTH RETURN' not in reply, 'Returned to the app with unverified state')
        else:
            require('ZUNDER OAUTH RETURN' in reply, 'Callback validation missing')
        return events()[start:]

    def login_form(start):
        wait(lambda: color(755, 264, 'f6f9fa'), 'Missing provider login form')
        vm.click(428, 270)
        wait(lambda: color(755, 264, 'ffffff'), 'Provider user field did not gain focus')
        vm.type(account['user'])
        vm.click(428, 320)
        wait(lambda: color(755, 315, 'ffffff'), 'Provider password field did not gain focus')
        vm.type(account['password'])
        vm.click(422, 364)
        wait(review, 'Missing POST confirmation')
        require(events()[start:] == ['start', 'authorize', 'sign in'], 'Unexpected request before login confirmation')

    def button():
        # The pointer may hover here after the previous submission.
        wait(lambda: color(406, 264, '006e65') or color(406, 264, '026b65'), 'Missing form button')
        vm.click(428, 270)

    def sign_out():
        visit('/signout', status(200))
        button()
        wait(review, 'Missing sign-out confirmation')
        require(events()[-1] == 'sign out', 'Sign-out POST sent before approval')
        expect(lambda: vm.key('ret'), status(200))
        visit('/dashboard', status(401))
        require(events()[-2:] == ['logged out', 'signed out'], 'Sign-out did not end browser access')

    expect(lambda: vm.click(1122, 643), 'ZUNDER ONLINE')
    if profile:
        visit('/mismatch', 'ZUNDER OAUTH BLOCKED')
        require(events() == ['start'], 'Wrong callback selector reached the provider')
        clear()
        denied = begin('/' + profile)
        expect(lambda: vm.key('ret'), status(200))
        button()
        wait(review, 'Missing cancellation confirmation')
        require(events()[denied:] == ['start', 'authorize'], 'Premature cancellation')
        result = expect(lambda: vm.key('ret'), status(200))
        require('ZUNDER OAUTH RETURN' in result, 'Missing callback on cancellation')
        visit('/dashboard', status(401))
        require(events()[denied:] == ['start', 'authorize', 'cancelled', 'denied', 'signed out'],
                'Cancellation issued a grant or opened a session')
        print(f'OAUTH {profile.upper()} DENIAL PASS | confirmed cancellation, exact callback, no session')
        start = begin('/' + profile)
    else:
        begin('/start')
        initial_panel = desktop.crop(desktop.capture(vm), 390, 222, 805, 375)
        vm.key('esc')
        wait(lambda: not review(), 'Escape did not dismiss authorization')
        clear()
        require(events() == ['start'], 'Cancellation contacted the provider')
        print('OAUTH CANCEL PASS | declined before provider navigation')

        start = len(events())
        visit('/connect', status(200))

        button()
        wait(review, 'Missing initial POST review')
        require(events()[start:] == ['connect'], 'Initial POST was not confirmed')
        expect(lambda: vm.key('ret'), 'ZUNDER OAUTH REVIEW')
        wait(review, 'Missing authorization review after POST')
        require(events()[start:] == ['connect', 'start'], 'POST followed to another origin')
    expect(lambda: vm.key('ret'), status(200))
    prefix = ['start', 'authorize'] if profile else ['connect', 'start', 'authorize']
    if profile:
        # The private test issuer starts signed out. The only account is a
        # randomly generated fixture. No public account is involved.
        login_form(start)
        reply = expect(lambda: vm.key('ret'), status(200))
        require(reply.count('ZUNDER OAUTH STEP') == 2 and 'ZUNDER OAUTH RETURN' not in reply,
                'Provider sign-in did not continue to account selection')
        prefix += ['sign in', 'signed in', 'handoff', 'accounts']
    button()
    # The account chooser submits a GET. Wait for Zunder's address-preview
    # border before confirming, just as we wait for the POST review.
    wait(address_active, 'Missing account-choice preview')
    require(events()[start:] == prefix, 'Premature account choice')
    selection = expect(lambda: vm.key('ret'), status(200))
    require('ZUNDER OAUTH CONTINUE' in selection, 'Provider GET lost the authorization')
    button()
    wait(review, 'Missing consent review')
    if profile:
        require(selection.count('ZUNDER OAUTH STEP') == 2 and 'ZUNDER OAUTH RETURN' not in selection,
                'Provider did not resolve both redirects after account selection')
    picker = prefix + (['select', 'decision', 'consent'] if profile else ['select', 'consent'])
    require(events()[start:] == picker, 'Unexpected traffic before consent')
    # Keep the pointer above the review panel used in pixel comparisons.
    result = expect(lambda: vm.click(1160, 190), status(200))
    require('ZUNDER OAUTH RETURN' in result, 'Missing return after consent')
    completed = picker + ['approved', 'callback', 'exchanged']
    completed += ['profile', 'session', 'tenant', 'locale'] if profile else ['session', 'profile']
    require(events()[start:] == completed + ['dashboard'], 'Incomplete sign-in after account choice')
    if profile:
        print(f'OAUTH {profile.upper()} PROVIDER PASS | 303 after POST, 301, 307 relative path, 308 query, 2048 bytes')
        print(f'OAUTH {profile.upper()} ROUTING PASS | callback GET, 307 relative path, 308 query, 301, dashboard')
        wait(lambda: color(700, 254, '135855'), 'Missing authenticated dashboard')
        visit('/dashboard', status(200))
        require(events()[-2:] == ['dashboard', 'dashboard'], 'Session cookie missing')
        sign_out()
        # The app session ended. Review a new request before the separate
        # provider session can authorize a fresh code with new PKCE.
        again = begin('/resume')
        result = expect(lambda: vm.key('ret'), status(200))
        require('ZUNDER OAUTH RETURN' in result, 'Missing direct return from provider')
        require(events()[again:] == ['start', 'authorize', 'authorized again', 'callback',
                                     'exchanged', 'profile', 'session', 'tenant', 'dashboard'],
                'Unexpected authenticated provider flow')
        wait(lambda: color(700, 254, '135855'), 'Missing dashboard after new authorization')
        sign_out()
        print(f'OAUTH {profile.upper()} REPEAT PASS | bound callback, :443, new review, direct code, S256, profile, logout')
        clear()
        # Neither the previous app session nor the issuer's cookie
        # survives the user's explicit decision to clear browsing data.
        empty = begin('/resume')
        result = expect(lambda: vm.key('ret'), status(200))
        if profile == 'google':
            require('ZUNDER OAUTH RETURN' in result and events()[empty:] ==
                    ['start', 'authorize', 'no provider session', 'login required'],
                    'Expected login_required on prompt=none without cookies')
        else:
            require('ZUNDER OAUTH STEP' in result and 'ZUNDER OAUTH RETURN' not in result and
                    events()[empty:] == ['start', 'authorize', 'sign in'],
                    'Expected a fresh provider login after clearing cookies')
            wait(lambda: color(755, 264, 'f6f9fa'), 'Missing login after clearing cookies')
        clear()
        visit('/dashboard', status(401))
        require(events()[-1] == 'signed out', 'Cookie clear left a session')
        print(f'OAUTH {profile.upper()} RESET PASS | no direct sign-in after clearing cookies')
        return
    clear()
    print('OAUTH PICKER PASS | app POST, review, account GET, consent POST, PKCE and profile')

    start = begin('/deny')
    expect(lambda: vm.key('ret'), status(200))
    require(events()[start:] == ['start', 'authorize', 'denied'], 'Denial did not end authorization')
    clear()
    start = begin('/mixed')
    expect(lambda: vm.key('ret'), 'ZUNDER OAUTH BLOCKED')
    require(events()[start:] == ['start', 'authorize'], 'Mixed code and error reached callback')
    clear()
    print('OAUTH DENIAL PASS | explicit error returned, code with error details blocked')

    for path in ('/google', '/github'):
        start = begin(path)
        if screens:
            (screens / ('Zunder-' + path[1:] + '.ppm')).write_bytes(vm.snap())
        vm.key('esc')
        wait(lambda: not review(), 'Cannot cancel provider review')
        clear()
        require(events()[start:] == ['start'], 'Provider cancellation')
    print('OAUTH PROFILES PASS | Google and GitHub URL review only, no public sign-in')
    start = begin('/cycle')
    expect(lambda: vm.key('ret'), 'ZUNDER OAUTH BLOCKED')
    require(events()[start:] == ['start'] + ['cycle'] * 5, 'Unexpected redirect budget')
    clear()
    print('OAUTH STEPS PASS | four intermediate redirects, loop stopped')
    for path in ('/return308', '/limit'):
        start = begin(path)
        refused = expect(lambda: vm.key('ret'), 'ZUNDER OAUTH BLOCKED')
        require('ZUNDER OAUTH RETURN' not in refused and events()[start:] == ['start', 'probe'],
                'Unexpected callback or oversized provider URL')
        clear()
    for code in (307, 308):
        start = begin('/post' + str(code))
        expect(lambda: vm.key('ret'), status(200))
        button()
        wait(review, 'Missing review before provider POST')
        require(events()[start:] == ['start', 'probe'], 'Unconfirmed provider POST')
        # Keep the pointer outside the panel compared in sign_in().
        refused = expect(lambda: vm.click(1160, 190), status(code))
        require('ZUNDER OAUTH STEP' not in refused and 'ZUNDER OAUTH RETURN' not in refused and
                events()[start:] == ['start', 'probe', 'one post'], 'Provider POST was followed')
        clear()
    print('OAUTH METHOD PASS | no POST replay on 307/308, callback 308 and 2049-byte target rejected')
    for path in ('/plain', '/wrong-port', '/wrong-endpoint', '/bad-option'):
        start = len(events())
        visit(path, 'ZUNDER OAUTH BLOCKED')
        clear()
        require(events()[start:] == ['start'], 'Invalid authorization attempt reached provider')
    accepted = ['start', 'authorize', 'sign in', 'approved']
    for path in ('/invalid-state', '/duplicate'):
        rejected = sign_in(path, 'ZUNDER OAUTH BLOCKED')
        require(rejected == accepted, 'Mismatched or duplicate state reached the callback')
        clear()
    rejected = sign_in('/invalid-verifier', status(400))
    require(rejected == accepted + ['callback', 'grant rejected'], 'PKCE failure was not enforced')
    clear()
    print('OAUTH REJECT PASS | plain PKCE, wrong port, changed or repeated state, wrong verifier')

    complete = sign_in('/start', status(200))
    require(complete == accepted + ['callback', 'exchanged', 'session', 'profile', 'dashboard'],
            'Missing authorization, token exchange or authenticated profile')
    wait(lambda: color(700, 254, '135855'), 'Dashboard not rendered')

    def cards(frame):
        return [desktop.crop(frame, x, 427, 355, 25) for x in (409, 817)]

    def updated():
        frame = desktop.capture(vm)
        return (desktop.crop(frame, 400, 370, 1, 1).hex() == 'e3f6f1'
                and desktop.crop(frame, 805, 370, 1, 1).hex() == 'e9f1fb'
                and all(left != right for left, right in zip(original, cards(frame))))

    frame = desktop.capture(vm)
    original = cards(frame)
    address = desktop.crop(frame, 568, 176, 520, 26)
    start = len(events())
    expect(lambda: vm.key('f7'), 'ZUNDER FETCH REVIEW')
    wait(review, 'Missing fetch confirmation')
    require(len(events()) == start, 'API contacted before user consent')
    expect(lambda: vm.click(1160, 190), 'ZUNDER FETCH RESPONSE')
    wait(updated, 'Signed-in API did not update both project cards')
    require(events()[start:] == ['profile', 'api'], 'Signed-in API request missing')
    rendered = cards(desktop.capture(vm))
    combined = vm.snap() if screens else None
    # A direct visit to the clean URL fills both cards on the server. Compare
    # them against the exact browser-rendered API response, including the URL.
    visit('/dashboard', status(200))
    wait(lambda: cards(desktop.capture(vm)) == rendered, 'API and server-rendered cards differ')
    require(address == desktop.crop(desktop.capture(vm), 568, 176, 520, 26),
            'Address bar differs from the clean dashboard URL')
    require(events()[start:] == ['profile', 'api', 'profile', 'dashboard'], 'Session cookie missing')
    if screens:
        (screens / 'Zunder-oauth.ppm').write_bytes(combined)
    print('OAUTH API PASS | reviewed fetch, session cookie and both grid cards updated')
    clear()
    visit('/dashboard', status(401))
    require(events()[-1] == 'signed out', 'Cookie clearing did not end browser access')
    print('OAUTH LOGIN PASS | two TLS origins, code, PKCE S256, profile, clean URL and sign-out')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path, help='existing folder for verified review and dashboard frames')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        with services(root) as (targets, identity):
            with guest(root, targets) as machine:
                exercise(root, machine, 'https://' + targets[0][0], identity, args.screens)
    print('OAUTH PRIVACY PASS | no query parameters, credentials, codes or tokens found in guest output')
