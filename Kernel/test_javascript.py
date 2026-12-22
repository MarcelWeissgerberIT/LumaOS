"""EL0-Integrationstest per VirtIO-Eingabe und echten Bildschirmzeilen.

Die einzige HTTP-Gegenstelle ist ein kurzlebiger lokaler Python-Server.
Weder JavaScript-Hostbibliothek noch Zugriff auf den Browser-Speicher.
"""
import gzip
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import secrets
import tempfile
import threading
import time

import boot
import desktop
from guest import Guest
import launch
from test_system import require


# Die Referenzzeilen werden als statisches HTML gerendert. Das Ergebnis
# des dynamischen Knotens muss danach pixelgenau dieselbe Schrift zeigen.
MARKS = ['Statisch', 'Wert 42', 'Wert 43', 'Wert 44', '<a>Text</a>', 'F7 JS aus',
         'F7 JS an', 'JS blockiert', 'JS Grenze', 'JS Zeitlimit', 'Kein Skript',
         'JS nicht geladen']
BASE = '<p id="out">Statisch</p><button id="inc">Plus</button>'
JS = """<head><script>
    // Im Kopf, noch vor der Ausgabe
    const el = document.getElementById("out");
    let n = 0;
    for (let i=0; i<5; i++) { n += i; }
    while (n < 12) { n++; }
    var name = "Wert ";
</script></head>""" + BASE + """
<!-- <script>bad()</script> -->
<script src="https://invalid.invalid/extern.js">bad()</script>
<script type="application/json">bad()</script>
<style>hidden</style>
<script type="text/javascript">
    /* Vorrang, Vorzeichen, Rest, boolesche Logik, DOM lesen */
    if (el.textContent === 'Statisch' && name.length === 5 && !false
        && (-14 % 3) === -2 && (true || missing)) {
        n = n * 4 - 18 / 3;
        el.textContent = name + n;
    } else { el.textContent = 'Falsch'; }
    document.getElementById("inc").addEventListener('click', () => {
        n++;
        el.textContent = name + n;
    });
</script>"""
WRITE = "document.getElementById('out').textContent="
REF = ''.join(f'<p>{escape(s)}</p>' for s in MARKS)
CASES = {
    '/ref': REF, '/ok': JS,
    '/source': BASE + '<script src="https://invalid.invalid/never.js">' + WRITE + '7</script>'
               '<!-- <script src="/comment.js">bad()</script> -->'
               '<script type="module" src="/module.js">bad()</script>'
               '<script src="/a.js" src="/b.js">bad()</script>'
               '<script integrity="sha256-dummy" src="/untrusted.js">bad()</script>'
               '<script async src="/async.js">bad()</script>',
    '/bundle': BASE + '<script defer src="/later.js">bad()</script>'
               '<script src=/early.js type="application/javascript" charset="UTF-8"></script>'
               '<script>score++;</script>',
    '/early.js': '\ufeffconst el = document.querySelector("#out"); let score=40;',
    '/later.js': """const label = n => `Wert ${n}`;
        const step = () => score += 1;
        el.textContent = label(step());
        document.querySelector("#inc").onclick = e => {
            if (e.target.id === 'inc') { el.textContent = label(step()); }
        };""",
    '/retry': BASE + '<script>' + WRITE + '"Wert 43";</script><script src="/retry.js"></script>',
    '/retry.js': WRITE + '"Wert 42";',
    '/rollback': BASE + '<script>' + WRITE + '"Wert 42";</script><script src="/blocked.js"></script>',
    '/blocked.js': WRITE + '"Wert 43";fetch("/never");',
    '/huge': BASE + '<script src="/big.js"></script>',
    '/big.js': WRITE + '"Wert 42";' + ' ' * 65536,
    '/unicode': BASE + """<script>
        if ("é中🙂".length === 4) {
            document.querySelector("#out").textContent="Wert 42";
        }
    </script>""",
    '/click': BASE + """<script>
        document.getElementById("inc").onclick = function() {
            document.getElementById("out").textContent = '<a>Text</a>';
        };
    </script>""",
    '/budget': BASE + '<script>' + WRITE + "7; while (true) {}</script>",
    '/late': BASE + """<script>
        document.getElementById("inc").onclick = () => {for (;;) {}};
    </script>""",
    '/modern': BASE + """<script>
        const out = document.querySelector('#out'), button = document.querySelector('#inc');
        let score;
        const label = (name, n) => `${name} ${n < 10 ? `0${n}` : n}`;
        function increment(n) {
            if (n > 0) { return n + 1; }
            else if (n === 0) { return 1; }
            return 0;
        }
        function render(e) {
            const title = "  WERT  ".trim().toLowerCase();
            if (e.type === "click" && e.target.id === 'inc'
                && e.currentTarget === button && title.includes('er')
                && title.startsWith('w') && title.toUpperCase().endsWith('RT')) {
                out.innerText = label("Wert", score);
                e.currentTarget.innerText = `Plus ${score}`;
            }
        }
        document.addEventListener("DOMContentLoaded", ev => {
            if (ev.type === 'DOMContentLoaded' && score === undefined
                && document.querySelector('#missing') === null) {
                score = increment(seed);
                out.innerText = label("Wert", score);
                button.addEventListener('click', render);
                button.addEventListener('click', render);
            }
        });
        button.addEventListener('click', e => score = increment(score));
        const seed = 41;
    </script>""",
    '/objects': BASE + r"""<script>
        const out = document.querySelector('#out');
        const name = "Aurora", count = 40;
        const task = {name, count, tags:['Studio','Review'], title:'Titelseite prüfen'};
        const wire = JSON.stringify(task);
        const restored = JSON.parse(wire);
        const tags = restored.tags;
        let current = {project:restored, count:42};
        const clone = current;
        if (wire === '{"name":"Aurora","count":40,"tags":["Studio","Review"],"title":"Titelseite prüfen"}'
            && restored?.tags?.[1] === "Review" && (restored.nothing?.text ?? "ok") === "ok"
            && (false ?? missing) === false && (0 ?? missing) === 0
            && (null?.[missing] ?? 7) === 7 && (undefined ?? 1+1) === 2) {
            out.textContent = "Wert " + current.count;
        }
        document.querySelector('#inc').onclick = () => {
            if (tags[0] === 'Studio' && clone.project.name === 'Aurora') {
                current = {count: current.count + 1};
                out.textContent = "Wert " + current.count;
            }
        };
    </script>""",
    '/encoding': BASE + r"""<script>
        const data = JSON.parse(' { "text" : "\\u0057ert", "n" : 42 } ');
        const value = 'A"\n\\B';
        const nested = JSON.parse(JSON.stringify({ value, flags:[true,false,null] }));
        if (nested.value === value && nested.flags.length === 3 && nested.flags[2] === null
            && JSON.stringify({ignored:undefined,list:[undefined]}) === '{"list":[null]}'
            && JSON.stringify(data) === '{"text":"Wert","n":42}') {
            document.querySelector('#out').textContent = data.text + ' ' + data.n;
        }
    </script>""",
    '/arrays': BASE + """<script>
        const data = {a:['Studio','Review','Studio'], indexOf:7, at:5, includes:1};
        const items = data.a;
        const values = [null, true, '42', 42, false];
        const out = document.querySelector('#out');
        if (Array.isArray(items) && !Array.isArray(data) && !Array.isArray(null)
            && !Array.isArray("text") && items.at(-2) === 'Review'
            && items?.at(-4) === undefined && items.at(4) === undefined
            && data.indexOf + data.at + data.includes === 13
            && items.indexOf('Studio') === 0 && items.indexOf('absent') === -1
            && items.includes('Review') && !items.includes('review')
            && values.includes(null) && values.includes(false)
            && values.indexOf(42) === 3 && values.indexOf('42') === 2) {
            out.textContent = "Wert " + values.at(-2);
        }
    </script>""",
    '/lists': BASE + """<script>
        const out = document.querySelector('#out');
        const tasks = [{name:'A',done:true},{name:'B',done:false},{name:'C',done:true}];
        function complete(task) { return task.done; }
        const selected = tasks.filter(complete);
        const labels = selected.map((task, index) => task.name + index);
        const matrix = [[1,2], [3,4]].map((row, i) => row.map(n => n + i).join(''));
        const empty = [];
        let count = 0;
        if (selected.length === 2 && labels.join() === 'A0,C1'
            && tasks.find(t => !t.done).name === 'B'
            && tasks.findIndex((t,i) => i > 0 && t.done) === 2
            && tasks.findIndex(t => t.name === 'D') === -1
            && tasks.some(t => { count++; return t.done; }) && count === 1
            && selected.every(complete) && !tasks.every(complete)
            && empty.find(complete) === undefined && !empty.some(complete)
            && empty.every(complete) && empty.map(complete).join() === ''
            && matrix.join('/') === '12/45'
            && [null, true, 'é', -1, null].join('|') === '|true|é|-1|') {
            out.textContent = 'Wert 42';
        }
        document.querySelector('#inc').onclick = () => {
            const offset = 42;
            const next = labels.map(function(name, i) { return {name, n:offset + i}; });
            if (next[0].name === 'A0') { out.textContent = 'Wert ' + next[1].n; }
        };
    </script>""",
    '/projection': BASE + r"""<script>
        const out = document.querySelector('#out');
        const src = JSON.parse('{"a":"X","10":10,"2":20,"b":"Y","a":"Z","01":"é","empty":null}');
        const names = Object.keys(src);
        const vals = Object.values(src);
        const pairs = Object.entries(src);
        const copy = Object.fromEntries(pairs);
        const details = Object.fromEntries([['x',41], ['x',42], [5,true], ['__proto__','data']]);
        const labels = Object.entries(['A','B']).map(p => p[0] + p[1]);
        if (names.join() === '2,10,a,b,01,empty' && vals.join() === '20,10,Z,Y,é,'
            && Object.hasOwn(copy,'empty') && Object.hasOwn(copy,2)
            && !Object.hasOwn(copy,'other') && !Object.hasOwn(copy,'toString')
            && Object.hasOwn(names,0) && Object.hasOwn(names,'length')
            && !Object.hasOwn(names,'01') && !Object.hasOwn(names,10)
            && copy['01'] === 'é' && copy.a === 'Z' && copy.b === 'Y'
            && Object.keys({}).length === 0 && labels.join() === '0A,1B'
            && details['5'] && details.__proto__ === 'data') {
            out.textContent = 'Wert ' + details.x;
        }
        document.querySelector('#inc').onclick = () => {
            const updated = {...copy, ...details, x:details.x + 1};
            const entries = Object.entries(updated);
            if (updated.a === 'Z' && details.x === 42 && pairs[0][1] === 20
                && Object.keys(updated).join() === '2,5,10,a,b,01,empty,x,__proto__'
                && entries.at(-1)[1] === 'data') {
                out.textContent = 'Wert ' + updated.x;
            }
        };
    </script>""",
    '/reduce': BASE + """<script>
        const out = document.querySelector('#out');
        const board = [{ids:[10,20]}, {ids:[]}, {ids:[12]}];
        const ids = board.flatMap(task => task.ids);
        const items = [1,...ids, ...[2,3],4];
        const sum = (a,b) => a + b;
        const obj = {a:1, ...null, ...{a:3}, ...undefined, b:2};
        const aggregates = ids.reduce((state,n) => ({...state, total:state.total+n}), {total:0});
        if (ids.join() === '10,20,12' && ids.reduce(sum) === 42
            && items.join() === '1,10,20,12,2,3,4' && obj.a === 3 && obj.b === 2
            && [].reduce(sum,0) === 0 && [].reduce(sum,undefined) === undefined
            && [42].reduce(sum) === 42 && [3,4].flatMap(n => n).join() === '3,4'
            && [[['a']]].flatMap(n => n)[0][0] === 'a'
            && [3,4].flatMap((n,i) => [i,n]).join() === '0,3,1,4'
            && [40].reduce((x,y) => x + y,[1].map(n => n + 1)[0]) === 42
            && (false ? Object.entries(missing) : true)) {
            out.textContent = 'Wert ' + aggregates.total;
        }
        document.querySelector('#inc').onclick = () => {
            const extra = 1;
            const values = board.flatMap(row => row.ids.map(n => n));
            out.textContent = 'Wert ' + values.reduce((total,n) => total + n,extra);
        };
    </script>""",
    '/dataset': """<p id="out" data-label="Wert">Statisch</p>
        <button id="inc" class="step primary" DATA-TASK-ID="42" data-action=next
            data-ready data-empty="" data-type="local" data-length=short
            data-title="K&uuml;ste &amp; &#x1F642;" data-next-id="43" data-last-id="44"
            title="data-unused='wrong'" data-extra="a > b">Plus</button>
        <span data-note="a b">K&uuml;ste &amp; &#128578;</span>
        <p hidden data-blocked="hidden">Hidden</p>
        <a href="/never"><span data-blocked="link">Link</span></a>
        <form><input type="password" data-blocked="input" value="dummy">
        <button data-blocked="form">Submit</button></form>
        <script>
        const out = document.querySelector('p[data-label]');
        const controls = document.querySelectorAll('BUTTON.step.primary[data-action=next][data-task-id="42"]');
        const button = controls.item(0);
        const detail = button.dataset;
        const key = 'taskId';
        const note = document.querySelector("[data-note = 'a b']");
        if (controls.length === 1 && button === document.querySelector('#inc.step[data-ready]')
            && button.dataset === detail && detail[key] === '42' && detail.taskId === '42'
            && detail.type === 'local' && detail.length === 'short' && detail.extra === 'a > b'
            && detail.title === 'Küste & 🙂' && note.textContent === detail.title
            && button.getAttribute('DATA-TASK-ID') === detail.taskId
            && button.matches('[data-title="Küste & 🙂"].step')
            && button.hasAttribute('data-ready') && button.dataset.ready === ''
            && button.getAttribute('data-empty') === '' && button.matches('[data-empty=""]')
            && !button.hasAttribute('data-unused') && button.getAttribute('data-unused') === null
            && detail.unused === undefined && !button.matches('[data-action="Next"]')
            && document.querySelector('[data-blocked]') === null) {
            out.textContent = out.dataset.label + ' ' + detail.taskId;
        }
        button.addEventListener('click', event => {
            const target = event.currentTarget;
            const active = target.classList.toggle('active');
            const current = document.querySelectorAll('.step.active[data-action=next]');
            if (controls[0] === target && (current.length === 1) === active
                && target.dataset.action === 'next' && target.dataset === detail) {
                out.textContent = out.dataset.label + ' ' + (active ? detail.nextId : detail.lastId);
            }
        });
    </script>""",
    '/data-limit': BASE + '<p data-key="' + 'a' * 1025 +
                   '">Extra</p><script>const text=document.querySelector("[data-key]").dataset.key;</script>',
    '/tag-limit': BASE + '<p title="' + 'a' * 2050 +
                  '" data-key="1">Extra</p><script>const text=document.querySelector("[data-key]");</script>',
    '/classes': """<style>
        p.base {background:#dcffec}
        p.ready {background:#aaffcc}
        p[class~="active"] {background:#88ffef}
        p[class=""] {background:#ffff99}
        </style>
        <p id="out" class="base  base">Statisch</p><button id="inc">Plus</button>
        <script>
        const out = document.querySelector('#out');
        const flags = out.classList;
        const before = document.querySelectorAll('p.base');
        flags.add('base', 'extra');
        const snapshot = out.className;
        flags.remove('base', 'extra');
        before[0].classList.add('theme','ready');
        document.querySelector('#absent')?.classList.add(missing());
        let score = 42;
        if (snapshot === 'base extra' && flags === out.classList
            && before.length === 1 && document.querySelectorAll('.base').length === 0
            && document.querySelector('.ready') === out && !flags.contains('Ready')
            && flags.toggle('theme', true) && !flags.toggle('active', false)
            && out.classList.add('ready') === undefined && out.className === 'theme ready') {
            out.textContent = 'Wert 42';
        }
        document.querySelector('#inc').onclick = event => {
            score++;
            event.currentTarget.classList.toggle('used', true);
            if (score === 43 && flags.toggle('active') && flags.contains('active')
                && out.matches('P.active') && document.querySelectorAll('.active')[0] === out
                && document.querySelector('button.used') === event.target) {
                out.textContent = 'Wert 43';
            } else if (score === 44 && !flags.toggle('active')) {
                out.className = '';
                if (!flags.contains('ready') && !out.matches('.theme')) {
                    out.textContent = 'Wert 44';
                }
            } else {
                out.className = 'theme';
                out.className += ' ready';
                if (out.matches('p.ready') && snapshot === 'base extra') {
                    out.textContent = 'Wert 42';
                }
            }
        };
    </script>""",
    '/class-error': '<style>.ready {background:#aaffcc}</style>' + BASE + """<script>
        const out = document.querySelector('#out');
        out.classList.add('ready');
        out.textContent='Wert 42';
        document.querySelector('#inc').onclick = () => out.classList.add('x', 'bad name');
    </script>""",
    '/nodes': """<style>p.result {background:#bcffde} .hidden {display:none}</style>
        <p id="out" class="result lead">Statisch</p>
        <button class="nav next">Plus</button><button id="back" class="prev nav">Minus</button>
        <span class="row">A</span><strong class="row">B</strong>
        <p hidden class="row">Hidden</p><p class="row hidden">Hidden</p>
        <a href="/never"><span class="row">Link</span></a>
        <form><input type="password" id="secret" class="row" value="dummy">
        <button class="nav">Submit</button></form>
        <script>
        const out = document.querySelector('P.result');
        const buttons = document.querySelectorAll('button.nav');
        const rows = document.querySelectorAll('.row');
        let score = 40;
        function step(event) {
            const button = event.currentTarget;
            score += button.matches('#back') ? -1 : 1;
            rows[0].textContent = 'Wert ';
            rows.item(1).innerText = score;
            out.textContent = rows[0].innerText + rows[1].textContent;
        }
        buttons.forEach(button => button.addEventListener('click', step));
        rows.forEach((item, i) => { item.innerText += i; });
        const values = [1,1];
        values.forEach(n => score += n);
        document.querySelectorAll('.absent').forEach(x => score++);
        if (out === document.querySelector('p#out') && out.className === 'result lead'
            && buttons.length === 2 && buttons !== document.querySelectorAll('button.nav')
            && buttons[0] === document.querySelector('button') && buttons[0].id === ''
            && buttons.item(1).id === 'back' && buttons['0'].matches('.next')
            && buttons.item(5) === null && buttons[5] === undefined
            && !buttons[0].matches('.Nav') && !buttons[1].matches('p.nav')
            && rows.length === 2 && rows[0].tagName === 'SPAN'
            && rows[0].textContent === 'A0' && rows[1].textContent === 'B1'
            && document.getElementById('') === null && document.querySelector('.na') === null
            && document.querySelector('#secret') === null && document.querySelectorAll('input').length === 0) {
            out.textContent = 'Wert ' + score;
        }
    </script>""",
    '/id-only': BASE + '<p>Extra</p>' * 20 + '<script>' + WRITE + "'Wert 42';</script>",
    '/nodes-limit': BASE + '<p>Extra</p>' * 15 + '<script>const rows=document.querySelectorAll("p");</script>',
    '/for-of': BASE + """<script>
        const out = document.querySelector('p');
        let score = 0, calls = 0, chars = '', count = 0;
        const items = JSON.parse('[ {"numbers":[10,20]}, {"numbers":[]}, {"numbers":[12]} ]');
        function rows() { calls++; return items; }
        function first(values) {
            for (const v of values) { if (v !== null) { return v; } }
            return 0;
        }
        for (const row of rows()) {
            for (let n of row.numbers) { n++; score += n - 1; }
        }
        for (const ch of 'é🙂中') { chars += ch; count++; }
        for (const absent of document.querySelectorAll('.absent')) { missing(); }
        if (false) { for (const v of unknown()) { missing(); } }
        let names = ['A','B'];
        let order = '';
        for (const name of names) { names = ['X']; order += name; }
        function step() {
            score++;
            for (const target of document.querySelectorAll('#out')) {
                target.textContent = 'Wert ' + score;
            }
        }
        for (const button of document.querySelectorAll('button')) {
            button.addEventListener('click', step);
        }
        if (calls === 1 && count === 3 && chars === 'é🙂中' && order === 'AB'
            && first([null,42,99]) === 42 && first([]) === 0) {
            out.textContent = 'Wert ' + score;
        }
    </script>""",
    '/optional': '<style>p#out {background:#bcffde}</style>' + BASE + """<script>
        const out = document.querySelector('#out');
        let calls = 0, missing = null, saved;
        const effect = () => calls++;
        const plus = (n, delta) => n + delta;
        const data = JSON.parse('{"rows":[{"n":0},null],"callback":null}');
        const zero = 0;
        zero ??= effect();
        zero ??= fetch('/never').then(effect);
        missing?.(effect());
        saved ??= data?.rows?.[0]?.n ?? effect();
        saved ??= effect();
        document.querySelector('#absent')?.addEventListener('click', unknown);
        if (saved === 0 && zero === 0 && ('' ?? effect()) === ''
            && (false ?? effect()) === false && (null ?? undefined ?? 42) === 42
            && data.rows[1]?.name[effect()].trim().length === undefined
            && data.callback?.(effect()).name === undefined
            && data.unknown?.(effect()) === undefined
            && missing?.unknown(effect()) === undefined
            && missing?.map?.(x => effect()).join('') === undefined
            && [].absent?.(effect()).name === undefined
            && (true || false) === (null ?? (true && true))
            && ((null ?? false) || 42) === 42 && calls === 0
            && (missing ?? plus)?.(40,2) === 42
            && [40]?.map?.(n => plus?.(n,2))?.at?.(0) === 42
            && (null ?? effect()) === 0 && calls === 1) {
            out.textContent = 'Wert 42';
        }
        document.querySelector('#inc')?.addEventListener('click', () => {
            missing ??= plus;
            missing?.(1,2);
            out.textContent = 'Wert ' + missing?.(42, calls);
        });
    </script>""",
    '/slices': BASE + """<script>
        const out = document.querySelector('#out');
        const path = 'é🙂中/a/b/';
        const parts = path.split('/');
        const rows = [{n:1}, {n:40}, {n:2}, {n:3}];
        const middle = rows.slice(1,-1);
        const glyph = path.slice(1,3);
        if (path.indexOf('中') === 3 && path.indexOf('x') === -1
            && path.indexOf('') === 0 && path.at(-2) === 'b'
            && path.at(-100) === undefined && path.at(9) === undefined
            && path.at(-9) === 'é' && glyph === '🙂'
            && path?.[3] === '中' && path['length'] === 9 && path[-1] === undefined
            && path['0'] === 'é' && path['01'] === undefined && parts?.['1'] === 'a'
            && parts['01'] === undefined && ({"3":42})?.[3] === 42
            && path.slice(-100,100) === path && path.slice(7,3) === ''
            && path.slice(2,2) === '' && path.slice(-5,-1) === '/a/b'
            && parts.length === 4 && parts.at(-1) === ''
            && parts.slice(1,3).join('-') === 'a-b'
            && 'é中'.split('').join('/') === 'é/中' && ''.split('').length === 0
            && ''.split(',').length === 1 && 'ab'.split().length === 1
            && 'a::b::::c'.split('::',3).join('-') === 'a-b-'
            && 'a,b'.split(',',0).length === 0 && 'ab🙂c'.split('🙂').join() === 'ab,c'
            && rows.slice(3,2).length === 0 && rows.slice().length === rows.length
            && rows.slice(-500,2)[1].n === 40 && rows.length === 4) {
            out.textContent = 'Wert ' + middle.reduce((s,item) => s + item.n,0);
        }
        document.querySelector('#inc').onclick = () => {
            if (glyph === '🙂' && parts[0] === 'é🙂中') {
                out.textContent = 'Wert ' + (middle[0].n + rows.at(-1).n);
            }
        };
    </script>""",
    '/returns': BASE + """<script>
        const el = document.getElementById('out');
        const add = function(x, y) { return x + y; };
        const format = n => `Wert ${n}`;
        function total(n) {
            if (n !== 8) { return 0; }
            for (let i=0; i<n; i++) {
                if (i===2) { return add(40, i); }
            }
            return missing;
        }
        let n = 8;
        const next = () => n++;
        el.textContent = false ? missing : format(total(next()));
        if (n !== 9) { el.textContent = 'Falsch'; }
        document.getElementById('inc').onclick = () => el.textContent = 'Wert 43';
        document.getElementById('inc').onclick = () => el.textContent = 'Wert 44';
    </script>""",
    '/escape': BASE + r"""<script>
        const el = document.querySelector('#out');
        const message = `\`\${x}\``;
        if (message === "`${x}`" && `é中🙂`.length === 4) {
            el.innerText = `<a>${true ? 'Text' : missing}</a>`;
        }
    </script>""",
}
# Four files use a single binding, a fifth must abort before any GET.
for i, script in enumerate(['let sum=39;', 'sum++;', 'sum++;', WRITE + '"Wert " + (sum + 1);']):
    CASES[f'/part{i}.js'] = script
for n in (4, 5):
    CASES[f'/parts{n}'] = BASE + ''.join(f'<script src="part{i}.js"></script>' for i in range(n))

for path, code in {
    '/net': WRITE + "42; fetch('/never');",
    '/insecure': "fetch('/never').then(r => r.text()).then(s => " + WRITE + "s);",
    '/file': "document.location='file:///NOTE.MD';",
    '/eval': "eval('7');",
    '/html': "document.getElementById('out').innerHTML='net';",
    '/leak': WRITE + "name + n;",
    '/const': "const v=8; v++;",
    '/bad-json': """const obj = JSON.parse('{"a":1,}');""",
    '/bad-write': "let obj={name:'A'}; obj.name='B';",
    '/deep': "let x=" + '(' * 700 + '7' + ')' * 700 + ';',
    '/memory': "let s='x'; while(true){s+=s;}",
    '/bad': "let x='nicht geschlossen",
    '/range': "let x=1000000000+1;",
    '/cookie': WRITE + "document.cookie;",
    '/form': WRITE + "document.getElementById('inc').value;",
    '/closure': "function outer() { let hidden=4; return read(); }"
                "function read(){return hidden;} " + WRITE + "outer();",
    '/recursion': "function loop(n) { return loop(n + 1); } " + WRITE + "loop(0);",
    '/no-seed': "const n=[].reduce((a,b) => a+b);",
    '/bad-spread': "const x=[...{x:1}];",
    '/spread-limit': "const chunk=[" + '1,' * 128 + "];const x=[0,...chunk,...chunk];",
    '/bad-entries': "const x=Object.fromEntries([['a',1],['key']]);",
    '/bad-keys': "const x=Object.keys(null);",
    '/noop-flatmap': "const x=[1].flatMap(n => {});",
    '/bad-selector': "const nodes=document.querySelectorAll('p,button');",
    '/bad-token': "document.querySelector('p').classList.remove('');",
    '/data-write': "document.querySelector('p').dataset.name = 'bad';",
    '/data-alias': "let meta=document.querySelector('p').dataset;meta['x']='bad';",
    '/data-href': "const a=document.querySelector('button').getAttribute('href');",
    '/data-event': "const a=document.querySelector('p').hasAttribute('onclick');",
    '/data-filter': "const a=document.querySelector('.absent[value]');",
    '/data-op': "const a=document.querySelector('button[data-action^=go]');",
    '/data-depth': "const a=document.querySelector('p" + '.a' * 8 + "');",
    '/bad-class': "document.querySelector('p').className='ok .not-a-name';",
    '/class-limit': "document.querySelector('p').className='" + 'a ' * 256 + "x';",
    '/class-target': "document.querySelector('input').classList.add('ready');",
    '/bad-list-write': "let nodes=document.querySelectorAll('p'); nodes[0]='text';",
    '/bad-node-value': "const value=document.querySelectorAll('p')[0].value;",
    '/node-budget': "document.querySelectorAll('p').forEach(x=>{while(true){}});",
    '/bad-iterable': "for (const x of {a:1}) {}",
    '/loop-const': "for (const x of [1]) { x++; }",
    '/loop-scope': "for (let x of [1]) {} " + WRITE + "x;",
    '/loop-empty': "for (let x of []) { x = ; }",
    '/loop-budget': "for (const x of [1]) { while(true){} }",
    '/mix-left': "const x = false && null ?? true;",
    '/mix-right': "const x = 1 ?? false && true;",
    '/mix-or': "const x = false || undefined ?? 1;",
    '/call-value': "const x = 0; x?.();",
    '/call-property': "const x = {cb:0}; const value = x.cb?.();",
    '/chain-end': "const n = (null?.foo).bar;",
    '/null-receiver': "const n = null.missing?.();",
    '/chain-called': "const n = [].at?.(0).foo;",
    '/chain-syntax': "const n = null?.fn(1 + );",
    '/chain-write': "let x = null; x?.textContent = 1;",
    '/const-null': "const x = null; x ??= 1;",
    '/lone-surrogate': "const x = '🙂'.slice(0,1);",
    '/bad-split': "const x = '🙂'.split('');",
    '/split-limit': "const x = '" + "x" * 257 + "'.split('');",
    '/skipped-depth': "const x = 42 ?? " + '(' * 30 + '1' + ')' * 30 + ';',
    '/bad-map': "const rows=[1, 2]; const bad=rows.map(7);",
    '/async-map': "async function send(){const r=await fetch('/never');} const bad=[1].map(send);",
    '/bad-join': "const bad=[{}, 1].join();",
    '/deep-map': "const bad=" + "[1].map(x => " * 64 + "x" + ")" * 64 + ";",
    '/large-join': "const s='a" + "b" * 599 + "'; const bad=[s,s].join();",
    '/map-budget': "const bad=[1].filter(x => { while(true){} return x; });",
    '/template': WRITE + "`Wert ${42`;",
    '/deep-template': WRITE + "`${" * 100 + "7" + "}`" * 100 + ";",
    '/listeners': "const btn=document.getElementById('inc');" +
                  "btn.addEventListener('click', () => {});" * 3,
}.items():
    CASES[path] = BASE + '<script>' + code + '</script>'
# Deliberately place the id as well as the script above the old 16-bit boundary.
edge = BASE + '<script>' + WRITE + "'Wert 42';</script>"
CASES['/edge'] = '<!--' + 'x' * (262144 - 7 - len(edge)) + '-->' + edge


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = CASES.get(self.path, 'Fehler').encode('utf-8')
        self.send_response(200)
        kind = 'text/javascript; charset=UTF-8' if self.path.endswith('.js') else 'text/html'
        if self.path == '/retry.js':
            kind = 'text/plain' if self.server.urls.count(self.path) == 1 else 'application/javascript'
        if self.path == '/later.js':
            body = gzip.compress(body, mtime=0)
            self.send_header('Content-Encoding', 'gzip')
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def glyphs(frame, row):
    x, y = (836, 639) if row < 0 else (394, 253 + 24 * row)
    data = desktop.crop(frame, x, y, 170, 14)
    # Text und Status verwenden dieselbe Schrift und dieselbe dunkle Farbe.
    # Der Schwellwert lässt geringe Unterschiede am geglätteten Rand zu.
    return bytes(c < 145 for c in data[1::3])


def check(vm, expected, body, state):
    end = time.monotonic() + 3
    while time.monotonic() < end:
        frame = desktop.capture(vm)
        if glyphs(frame, 0) == expected[body] and glyphs(frame, -1) == expected[state]:
            return
        time.sleep(.025)
    actual = [[name for name, pixels in expected.items() if glyphs(frame, i) == pixels]
              for i in [0, -1]]
    raise RuntimeError(f'Gastbild {actual}, erwartet {body} und {state}.\n{vm.log()[-500:]}')


def run(vm, http):
    origin = f'http://10.0.2.2:{http.server_port}'
    sent = []

    def load(path):
        sent.append(path)
        vm.type(origin + path)
        desktop.expect_event(vm, lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
        require(http.urls == sent, 'Unerwartete Netzaktivität')

    vm.wait('READY desktop devices=0x2 apps=6 isolated=6')
    desktop.expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
    load('/ref')
    end = time.monotonic() + 3
    while True:
        frame = desktop.capture(vm)
        expected = {s: glyphs(frame, i) for i, s in enumerate(MARKS)}
        if len(set(expected.values())) == len(MARKS) and all(map(any, expected.values())):
            break
        require(time.monotonic() < end, 'Unvollständige statische Vergleichszeilen')
        time.sleep(.025)

    def test(body='Statisch', state='F7 JS aus'):
        check(vm, expected, body, state)
        require(http.urls == sent, 'Zusätzliche Netzwerkverbindung durch HTML oder JavaScript')
        require('APP STOP' not in vm.log() and 'FATAL' not in vm.log(), 'EL0-Abbruch')

    def toggle(body='Statisch', state='F7 JS an'):
        vm.key('f7')
        test(body, state)

    def click(body, state='F7 JS an'):
        vm.click(420, 286)
        test(body, state)

    vm.key('f4')
    vm.key('f')
    vm.type('Test.HTML')
    vm.key('ret')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'WM WEB LumaFS')
    test()
    toggle('Wert 42')
    click('Wert 43')
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    test('Wert 43', 'F7 JS an')
    click('Wert 44')
    toggle(state='F7 JS aus')
    click('Statisch', 'F7 JS aus')
    toggle('Wert 42')
    print('JS LOCAL PASS | encrypted HTML, per-document F7, loops, arithmetic, events, reset')

    load('/leak')
    test()
    toggle(state='JS blockiert')
    load('/ok')
    test()
    toggle('Wert 42')
    click('Wert 43')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
    sent.append('/ok')
    test()
    load('/click')
    toggle()
    click('<a>Text</a>')
    load('/unicode')
    toggle('Wert 42')
    load('/edge')
    toggle('Wert 42')
    print('JS HTTP PASS | explicit opt-in, no state transfer, plain text, document boundary')

    load('/modern')
    toggle('Wert 42')
    click('Wert 43')
    click('Wert 44')
    load('/returns')
    toggle('Wert 42')
    click('Wert 44')
    load('/escape')
    toggle('<a>Text</a>')
    print('JS MODERN PASS | declarations, arrow functions, returns, events, templates, text methods')
    load('/objects')
    toggle('Wert 42')
    click('Wert 43')
    click('Wert 44')
    load('/encoding')
    toggle('Wert 42')
    load('/arrays')
    toggle('Wert 42')
    print('JS ARRAY PASS | JSON type check, negative indexes, lookup, property names')
    load('/lists')
    toggle('Wert 42')
    click('Wert 43')
    click('Wert 43')
    print('JS LIST PASS | map, filter, join, find, findIndex, some, every, nesting and local scope')
    for path in ('/projection', '/reduce'):
        load(path)
        toggle('Wert 42')
        click('Wert 43')
        click('Wert 43')
    print('JS COLLECTIONS PASS | own keys, entries, overwrite order, spread, flatMap, reduce and nested seed')
    print('JS VALUES PASS | literals, JSON roundtrip, optional chaining, nullish fallback, retained objects')
    for path in ('/optional', '/slices'):
        load(path)
        toggle('Wert 42')
        click('Wert 43')
        click('Wert 43')
        if path == '/optional':
            require(desktop.crop(desktop.capture(vm), 790, 254, 1, 1).hex() == 'bcffde',
                    'CSS background missing after optional listener updated the DOM')
            print('JS CSS PASS | styled paragraph retains its background after two clicks')
    print('JS CHAINS PASS | optional calls and listeners, lazy ??=, UTF-16 offsets, split, slice and retained values')

    load('/id-only')
    toggle('Wert 42')
    load('/nodes')
    test()
    toggle('Wert 42')
    click('Wert 43')
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    vm.click(420, 310)
    test('Wert 42', 'F7 JS an')
    click('Wert 43')
    toggle(state='F7 JS aus')
    print('JS DOM PASS | static lists, shared listeners, two buttons, tab restore, hidden text and form isolation')
    load('/for-of')
    toggle('Wert 42')
    click('Wert 43')
    click('Wert 44')
    print('JS FOR OF PASS | nested arrays, Unicode scalars, node lists, empty loops and early return')

    def background(color):
        seen = desktop.crop(desktop.capture(vm), 790, 254, 1, 1).hex()
        require(seen == color, f'Expected background {color}, got {seen}')

    load('/classes')
    test()
    background('dcffec')
    toggle('Wert 42')
    background('aaffcc')
    click('Wert 43')
    background('88ffef')
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    test('Wert 43', 'F7 JS an')
    background('88ffef')
    click('Wert 44')
    background('ffff99')
    click('Wert 42')
    background('aaffcc')
    toggle(state='F7 JS aus')
    background('dcffec')
    load('/class-error')
    toggle('Wert 42')
    background('aaffcc')
    click('Statisch', 'JS blockiert')
    background('ffffff')
    print('JS CLASS PASS | classList, className, dynamic CSS, attribute matching, tab restore, reset and rollback')

    load('/dataset')
    test()
    toggle('Wert 42')
    click('Wert 43')
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    click('Wert 44')
    toggle(state='F7 JS aus')
    print('JS DATA PASS | read-only dataset, entities, compound selectors, click, tab restore and isolated fields')

    for path, state in [('/source', 'Kein Skript'), ('/net', 'JS blockiert'),
                        ('/insecure', 'JS blockiert'),
                        ('/file', 'JS blockiert'), ('/eval', 'JS blockiert'),
                        ('/html', 'JS blockiert'), ('/const', 'JS blockiert'),
                        ('/bad-json', 'JS blockiert'), ('/bad-write', 'JS blockiert'),
                        ('/bad', 'JS blockiert'), ('/deep', 'JS Grenze'),
                        ('/memory', 'JS Grenze'), ('/range', 'JS Grenze'),
                        ('/cookie', 'JS blockiert'), ('/form', 'JS blockiert'),
                        ('/closure', 'JS blockiert'), ('/recursion', 'JS Grenze'),
                        ('/no-seed', 'JS blockiert'), ('/bad-spread', 'JS blockiert'),
                        ('/spread-limit', 'JS Grenze'), ('/bad-entries', 'JS blockiert'),
                        ('/bad-keys', 'JS blockiert'), ('/noop-flatmap', 'JS blockiert'),
                        ('/nodes-limit', 'JS Grenze'), ('/node-budget', 'JS Zeitlimit'),
                        ('/bad-selector', 'JS blockiert'), ('/bad-list-write', 'JS blockiert'),
                        ('/bad-token', 'JS blockiert'), ('/bad-class', 'JS blockiert'),
                        ('/data-write', 'JS blockiert'), ('/data-alias', 'JS blockiert'),
                        ('/data-href', 'JS blockiert'), ('/data-event', 'JS blockiert'),
                        ('/data-filter', 'JS blockiert'), ('/data-op', 'JS blockiert'),
                        ('/data-depth', 'JS Grenze'), ('/data-limit', 'JS Grenze'),
                        ('/tag-limit', 'JS Grenze'),
                        ('/class-limit', 'JS Grenze'), ('/class-target', 'JS blockiert'),
                        ('/bad-node-value', 'JS blockiert'),
                        ('/bad-iterable', 'JS blockiert'), ('/loop-const', 'JS blockiert'),
                        ('/loop-scope', 'JS blockiert'), ('/loop-empty', 'JS blockiert'),
                        ('/loop-budget', 'JS Zeitlimit'),
                        ('/mix-left', 'JS blockiert'), ('/mix-right', 'JS blockiert'),
                        ('/mix-or', 'JS blockiert'), ('/call-value', 'JS blockiert'),
                        ('/call-property', 'JS blockiert'), ('/chain-end', 'JS blockiert'),
                        ('/null-receiver', 'JS blockiert'), ('/chain-called', 'JS blockiert'),
                        ('/chain-syntax', 'JS blockiert'), ('/chain-write', 'JS blockiert'),
                        ('/const-null', 'JS blockiert'), ('/lone-surrogate', 'JS blockiert'),
                        ('/bad-split', 'JS blockiert'), ('/split-limit', 'JS Grenze'),
                        ('/skipped-depth', 'JS Grenze'),
                        ('/bad-map', 'JS blockiert'), ('/bad-join', 'JS blockiert'),
                        ('/async-map', 'JS blockiert'), ('/deep-map', 'JS Grenze'),
                        ('/large-join', 'JS Grenze'), ('/map-budget', 'JS Zeitlimit'),
                        ('/template', 'JS blockiert'), ('/deep-template', 'JS Grenze'),
                        ('/listeners', 'JS Grenze'),
                        ('/budget', 'JS Zeitlimit')]:
        load(path)
        test()
        toggle(state=state)
    load('/late')
    toggle()
    click('Statisch', 'JS Zeitlimit')
    load('/ok')
    toggle('Wert 42')
    print('JS LIMITS PASS | no insecure Fetch, files, eval, innerHTML or cross-origin scripts, time and space bounds')

    def scripts(paths, body='Wert 42', state='F7 JS an'):
        sent.extend(paths)
        marker = 'ZUNDER SCRIPT PASS' if state == 'F7 JS an' else 'ZUNDER ASSET BLOCKED'
        desktop.expect_event(vm, lambda: vm.key('f7'), marker)
        test(body, state)

    load('/parts4')
    test()
    scripts([f'/part{i}.js' for i in range(4)])
    load('/parts5')
    toggle(state='JS nicht geladen')
    load('/huge')
    scripts(['/big.js'], 'Statisch', 'JS nicht geladen')
    load('/rollback')
    scripts(['/blocked.js'], 'Statisch', 'JS blockiert')
    load('/retry')
    test()
    scripts(['/retry.js'], 'Statisch', 'JS nicht geladen')
    scripts(['/retry.js'])
    print('JS POLICY PASS | four files, fifth denied, size limit, atomic rollback, MIME rejection and retry')

    vm.key('t', 'ctrl')
    load('/bundle')
    test()
    scripts(['/later.js', '/early.js'])
    click('Wert 43')
    # Closing tab 1 shifts the active script's backing store into a new slot.
    # Its event handler and identifiers must continue to refer to its own bytes.
    vm.click(420, 230)
    vm.key('w', 'ctrl')
    test('Wert 43', 'F7 JS an')
    click('Wert 44')
    toggle(state='F7 JS aus')
    click('Statisch', 'F7 JS aus')
    print('JS EXTERNAL PASS | explicit F7, source order, defer, UTF-8, gzip, callbacks survive tab compaction')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-js-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        source = tmp / 'Test.HTML'
        source.write_text(JS, encoding='ascii')
        disk = tmp / 'test.img'
        launch.start(launch.options().parse_args(['--import-file', str(source)]),
                     disk, lambda _: secret)
        with launch.volume(disk, lambda _: secret) as (actual, key, _, _):
            (tmp / 'control').write_bytes(key + secrets.token_bytes(16))
            args = (boot.machine(network=True, language='de') + launch.drive(actual)
                    + boot.blob(0xc300c008, tmp / 'control') + launch.graphics(tmp))
            with ThreadingHTTPServer(('127.0.0.1', 0), Page) as http:
                http.urls = []
                thread = threading.Thread(target=http.serve_forever, daemon=True)
                thread.start()
                try:
                    with Guest(args, tmp) as vm:
                        run(vm, http)
                finally:
                    http.shutdown()
                    thread.join(3)


if __name__ == '__main__':
    main()
