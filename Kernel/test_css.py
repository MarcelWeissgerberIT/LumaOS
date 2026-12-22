"""Zunder CSS in the actual ARM64 guest. Only loopback fixtures, no accounts."""
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_system import require
from test_zunder import guest, load, pixel, toggle


PAGE = b"""<html><head><style>
    :root { --ink: rgb(20 49 66); --paper: #acddff; }
    @import url("/ignored");
    p { color: var(--ink); background: #dce5ec; }
    * { background: white; }
    .accent { background: #145ac1; }
    #intro { background: #112233; }
    .feature > p.accent[data-kind='ok'] { background: #0088cc !important; }
    .feature p:not(:unsupported) { display:none }
    [hidden] { display:none; }
    .note { background: var(--paper); }
    .before, .after { background: #9cc; }
    .tone { background: #97abdd; }
    .check { background: #667799; }
    @supports (display:grid) { p { display:none!important } }
    @media print { .check { display:none } }
    @media screen and (min-width: 400px) and (max-width: 2400px) {
        main > section p.check { background: rgb(100% 80% 60%); }
        @media (max-width:120px) { p { display:none } }
    }
    .outer > .card .title { background: rebeccapurple }
    .dup { background: #18a !IMPORTANT; background: orange; }
    .typo { font-weight: normal; background: white; }
    .typo.heavy { font-weight: 700; }
</style>
<link rel=stylesheet href="/first.css">
<style>.after {background: rgb(52, 86, 120)}</style>
<link rel=stylesheet media=screen href="/second.css">
<link rel=stylesheet href="/not-css">
<link rel=stylesheet media=print href="/print.css">
</head><body><main>
<div hidden><p style="display:block!important">Hidden</p></div>
<section class="feature">
<p CLASS="beta accent" id=intro data-kind="ok" style="background:#888">One</p>
<p class="accent" data-kind="ok" style="background:#87a903 !important">Two</p>
<p class="note">Three</p>
<p class="check">Four</p>
<p class="before">Five</p>
<p class="after">Six</p>
<p class="tone">Seven</p>
<div class="outer"><div class="card"><div class="card"><p class="title">Eight</p></div></div></div>
<p class="dup">Nine</p>
<p class="typo">Weight</p>
<p class="typo heavy">Weight</p>
</section></main></body></html>"""
BEFORE = ['0088cc', '87a903', 'acddff', 'ffcc99', '99cccc', '345678',
          '97abdd', '663399', '1188aa', 'ffffff', 'ffffff']
AFTER = BEFORE[:4] + ['cde1ef', '345678', '13579b'] + BEFORE[7:]
SHEET = b""".before,.after { background: #cde1ef }
    .tone {background: #567} .Tone {background: red!important}
    p {font-family: "};"; unknown: url("/ignored");}
"""
# The last 64 entries occupy a separate page. The 97th must be ignored.
FULL = (b'<style>' + b'.other {background:#123}' * 95 +
        b'p {background:#632eab} p {background:red!important}</style><div class=other></div><p>Limit</p>')
# No author rule such as [hidden] supplies the browser default here.
HIDDEN = b"""<div hidden="hidden">Inactive alert <span hidden>Reload</span></div>
<div HiDdEn><p style="display:block!important">Inactive fallback</p></div>
<section hidden=""><form><input name=q></form></section>
<img hidden src="/unused"><hr hidden><p hidden="false">Boolean attribute</p>
<p data-hidden aria-hidden="true" title="hidden" style="background:#5adcea">Visible</p>"""
# Unused classes must not crowd a matching display rule out of the index.
# A non-focusable, aria-hidden element is still visible without that rule.
CHOICE = (b'<style>' + b'.absent {color:#333}' * 100 +
          b""".later {display:none} .visible {display:none} .visible {display:block}</style>
<form><input type=password tabindex=-1 aria-hidden=true class=later></form>
<select style="background:#5adcea"><option>Wrong</option><option selected>A &amp; B</option>
<option>Wrong again</option></select>
<select><option disabled>Skip<option label="Second">Wrong</select>
<p class=visible tabindex=-1 aria-hidden=true>Visible sibling</p>
<p style="background:#547da1">Marker</p>""")
LABELS = b"""<p style="background:#5adcea">A &amp; B</p><p>Second</p><p>Visible sibling</p>
<p style="background:#4a56bc">Marker</p>"""
# Declarations precede definitions. The second branch enters at the
# exact default width, leaves on resize and returns without a new GET.
RESPONSIVE = b"""<style>
p {background:#121314}
.alias {background:var(--alias)}
.nested {background:var(--absent, var(--unknown, rgb(5 42 100)))}
.loop {background:var(--cycle, var(--safe))}
.priority {background:var(--locked)}
.external {background:var(--source, #637281)}
@media print, only screen and (53.5em < width <= 64rem) {
    @media (orientation:landscape) { .range {background:#281947} }
}
@media (width:862px) and (height = 36em) { .exact {background:#6191c4} }
@media (width < 862px) { .exact {background:#561922} }
@media (width > 862px) and (height >= 700px) { .exact {background:#291456} }
@media (width = abc), (min-width: 700qu), print { p {display:none!important} }
</style>
<style>
:root { --alias:var(--tone); --tone:#24584d; --Tone:#456789;
        --cycle:var(--other, red); --other:var(--cycle); --safe:#6a18ca;
        --locked:#884477 !important; }
:root { --locked:red }
@media (min-width:53.875rem) { :root { --tone:#8a7603 } }
@media (1200px <= width) { :root { --tone:#147b9a } }
</style>
<link rel=stylesheet href="/theme.css">
<p class=alias>Variable</p><p class=nested>Nested</p><p class=loop>Cycle</p>
<p class=priority>Priority</p><p style="background:var(--Tone)">Case</p>
<p class=external>From sheet</p><p class=range>Range</p><p class=exact>Exact</p>"""
BASE = ['8a7603', '052a64', '6a18ca', '884477', '456789', '637281', '281947', '6191c4']
THEME = BASE[:5] + ['053f70'] + BASE[6:]
NARROW = ['24584d'] + THEME[1:6] + ['121314', '561922']
WIDE = ['147b9a'] + THEME[1:6] + ['121314', '291456']
ATTRIBUTES = b"""<style>
p {background:#412378}
[lang|=en i][class~=tag] {background:#145fc7}
[data-path^="main/" i][data-path*="mid" i][data-path$=".md" i] {background:#321fa5}
[data-path$=".md" s] {background:#274886}
[data-path^=""] {display:none!important}
</style>
<p lang="EN-us" class="demo tag">Language</p><p lang=eng class=tag>Wrong language</p>
<p data-path="Main/MID/path.MD">Mixed</p><p data-path="main/other/file.md">Lower</p>
<p class=tagged lang=en>Whole word</p>"""
SIZING = b"""<style>
main {grid-template-columns:var(--cols); gap:var(--gap)}
:root {--cols:7.5rem 1fr; --flow:grid; --gap:1em}
main > p:first-child {background:#5adcea}
main > p:nth-child(2) {background:#391296}
</style><main style="display:var(--flow)"><p>Left</p><p>Right</p></main>"""
# Fill the transient source list and make the last live block define a
# full chain of forward references. The 17th name and 513th block lose.
BOUNDS = (b'<style>/*empty*/</style>' * 511 + b'<style>:root{' +
          b''.join(b'--c%d:var(--c%d);' % (i, i + 1) for i in range(1, 16)) +
          b"""--c16:red; --overflow:blue; --c16:#123456}
          .chain {background:var(--c1)}
          .extra {background:var(--overflow, #316dab)}
          </style><style>p {display:none!important}</style>
          <p class=chain>Last definition</p><p class=extra>Fallback</p>""")
# The strongest valid branch contributes to :is() and :not() even if
# another branch matched. :where() contributes nothing to specificity.
FUNCTIONS = b"""<style>
p {background:#123456}
:where(#zero) {background:red}
:is(.priority, #absent) {background:#581694}
p.priority {background:red}
.except:not(.muted, #other) {background:#3a4765}
p.except {background:#553322}
section:is(.card, .absent) > p:where(.item):not(:is(.hidden, [data-v="a,b"])) {background:#874921}
p:is(.not-real:unsupported, [data-v="a,b"]) {background:#234698}
p:where(.nested:is(.nested, :unsupported):not(.muted)) {background:#565611}
p:not(.missing, :unsupported) {display:none!important}
p, p:unsupported {display:none!important}
p:is(:where(:is(:not(.missing)))) {display:none!important}
p:where(:unsupported, .ignore) {display:none!important}
</style><section class=card>
<p id=zero>Zero</p><p class=priority>Priority</p><p class=except>Unless muted</p>
<p class="except muted">Muted</p><p class=item>Nested</p><p class=item data-v="a,b">Excluded</p>
<p class=nested>Nested forgiving</p><p class=ignore>Hidden</p></section>"""
STATES = b"""<html lang=EN-us><style>
p,button,select {background:#123456}
:root :lang(en) > p:lang("fr", en) {background:#178346}
p:lang(de) {background:#156789}
:is(button,select):disabled {background:#745613}
button:enabled {background:#389144}
select:required:not(:disabled) {background:#831944}
select:optional {background:#196246}
p:enabled, p:disabled, p:required, p:optional, p:any-link {display:none!important}
a.plain:link {display:none}
a.other:any-link {display:none}
a:not(:any-link) {display:block; background:#357924}
</style><body><main>
<p>Inherited</p><section lang=de-CH><p>German</p><p lang="">Unknown</p></section>
<p lang=english>Prefix only</p><p>Restored</p>
<button disabled="false">Disabled</button><button>Enabled</button>
<select required><option>Required</option></select>
<select><option>Optional</option></select>
<a class=plain href="/unused">Hidden link</a><a class=other href="">Empty link</a><a>Placeholder</a>
</main></body></html>"""
RESETS = b"""<style>
main {color:#143142; background:#bcddef; font-weight:bold}
p {color:red; background:#623691; font-weight:normal; text-align:right}
.inherit {color:inherit!important; background:inherit; font-weight:inherit; text-align:inherit}
.unset {color:unset; background:unset; font-weight:unset; text-align:unset}
.last {color:inherit; color:#478321; background:inherit; background:#dac461; text-align:initial}
</style><main>
<p class=inherit style="color:blue">Weight</p>
<p style="color:currentColor; background:transparent; font-weight:initial; text-align:initial">Weight</p>
<p class=unset>Weight</p>
<p class=last>Weight</p>
</main>"""
# Count element siblings once per parent and walk, including elements
# hidden or consumed by the tokenizer before they reach the line renderer.
CHILDREN = (b"""<!doctype html><html lang=en><head><style>
p {background:#121314}
html:first-child > body:nth-child(2) > main:first-child > section:first-child > p:first-child {
    background:#125684
}
section:nth-child(2) > p:first-child {background:#345671}
section:nth-child(2) > p:nth-child(+3) {background:#872217}
section:nth-child(2) > p:nth-child(11) {background:#351246}
.series > p:nth-child(odd) {background:#475133}
.series > p:nth-child(EVEN) {background:#5a4871}
.series > p:nth-child(4n - 1) {background:#298771}
.series > p:nth-child( -2n + 6 ) {background:#754215}
.series > p:nth-child(-n+2) {background:#187352}
.series > p:nth-child(0n+5) {background:#556794}
.series > p:is(:nth-child(+N + 7)):not(:nth-child(odd)) {background:#723541}
main:lang(en) > section:nth-child(4) p:nth-child(301) {background:#431651}
form > input:nth-child(2) {display:none}
form > p:nth-child(3) {background:#387d51}
p:nth-child(0), p:nth-child(-n), p:nth-child(-3) {display:none!important}
p:not(:nth-child(2 n+1)) {display:none!important}
p:not(:nth-child(n+-1)) {display:none!important}
p:not(:nth-child(2147483648n)) {display:none!important}
p:not(:nth-child(1 of .item)) {display:none!important}
</style></head><body><main>
<section><!--not an element--><p>First</p></section>
<section><p>Again</p><div hidden><p>Invisible</p></div><p>Third</p>
<script>/* <p> */</script><style>/* <p> */</style><img hidden><input type=hidden>
<br hidden><hr hidden><wbr><p>Eleventh</p></section>
<section class=series>""" + b'<p>Row</p>' * 9 + b'</section><section>' +
            b'<span hidden></span>' * 300 + b'<p>301</p></section>' +
            b'<form><input type=hidden><input name=q><p>After controls</p></form></main></body></html>')
CHILD_COLORS = ['125684', '345671', '872217', '351246',
                '187352', '187352', '298771', '754215', '556794', '754215', '298771',
                '723541', '475133', '431651', '387d51']
CLASS_ROWS = b"""<style>
p {background:#143142}
section:first-child > p.active:first-child {background:#4088aa}
section > p[class~="ready"]:nth-child(even) {background:#cc82ac}
section > p.active:nth-child(n + 3) {background:#25aa51}
</style><main><section><p id=a>A</p><p id=b>B</p><p id=c>C</p></section></main>
<script>
document.querySelector('#a').classList.add('active');
document.querySelector('#b').className='ready';
document.querySelector('#c').classList.toggle('active');
</script>"""
HUES = b"""<style>p {background:#123456}</style>
<p style="background:hsl(0 100% 50%)">Red</p>
<p style="background:hsl(.5turn 100 50)">Cyan</p>
<p style="background:hsla(-120deg, 100%, 50%, 1)">Blue</p>
<p style="background:hsl(100grad 100% 50%)">Gradians</p>
<p style="background:hsl(3.141593rad 100% 50%)">Radians</p>
<p style="background:hsl(none 0% 50%)">Gray</p>
<p style="background:HSL(810deg 100% 50%)">Wrapped</p>
<p style="background:hsl(210deg 50% 40%)">Muted</p>
<p style="background:rgb(255 50% 0 / 100%)">Mixed units</p>
<p style="background:rgba(12.5, 400, -10, 1)">Clamp</p>
<p style="background:rgb(25%,0,0)">Bad units</p>
<p style="background:hsl(deg 0 0)">No hue</p>
<p style="background:rgb(0 0 0, .5)">Bad separator</p>
<p style="background:hsla(90 70% 80% /)">No alpha</p>
<p style="background:hsl(nonedeg 100% 50%)">Bad hue</p>"""
CHANNELS = b"""<style>
:root {--accent:var(--source);--source:210 50% 40%;--old:20,40,60;
       --mix:hsl(var(--accent) / .5);--loop:hsl(var(--cycle));--cycle:var(--loop);
       --rgb:20 40 60;--with-fade:20 40 60 / 20%}
p {background:#123456}
</style><main style="background:#000">
<p style="background:hsl(var(--accent))">Alias</p>
<p style="background:rgb(var(--rgb) / 50%)">RGB channels</p>
<p style="background:var(--mix)">HSL with alpha</p>
<p style="background:rgba(var(--old), .5)">Legacy</p>
<p style="background:hsl(var(--missing, 90 100% 50%))">Fallback</p>
<p style="background:var(--loop, #dfc490)">Cycle</p>
<p style="background:rgb(var(--with-fade))">Alpha in variable</p>
<p style="background:rgb(var(--with-fade) / .5)">Repeated alpha</p>
<p style="background:rgb(var(--old) / .5)">Mixed syntax</p>
<p style="background:rgb(var(--missing))">No fallback</p>
</main>"""
ALPHA = b"""<style>
:root {--film:hsla(120,100%,50%,.4)}
main {color:rgb(255 0 0 / .5);background:#204060;font-weight:bold}
.highlight {background:hsl(60 100% 50% / 50%)!important}
</style><main>
<p style="background:rgb(255 0 0 / 50%)">Weight</p>
<p style="background:rgba(0,0,255,.25)">Weight</p>
<p style="background:var(--film)">Weight</p>
<p style="background:#f008">Weight</p>
<p style="background:#33557780">Weight</p>
<p style="background:transparent">Weight</p>
<p style="background:rgb(50% 50% 50% / -.1)">Weight</p>
<p style="background:rgb(255 255 255 / 2)">Weight</p>
<p style="color:currentColor;background:black">Weight</p>
<p class=highlight style="background:blue">Weight</p>
<section style="background:#fff;background:rgb(255 255 255 / .5)">
<p>Weight</p><p style="background:inherit;color:inherit">Weight</p></section>
<p style="color:transparent">Weight</p>
</main><p style="background:hsl(0 0 0 / .5)">White canvas</p>"""
REPLIES = {
    '/hues': ('text/html', HUES),
    '/alpha': ('text/html', ALPHA),
    '/channels': ('text/html', CHANNELS),
    '/class-rows': ('text/html', CLASS_ROWS),
    '/children': ('text/html', CHILDREN),
    '/resets': ('text/html', RESETS),
    '/functions': ('text/html', FUNCTIONS),
    '/states': ('text/html', STATES),
    '/bounds': ('text/html', BOUNDS),
    '/responsive': ('text/html', RESPONSIVE),
    '/theme.css': ('text/css', b':root {--source:var(--remote); --remote:#053f70}'),
    '/attrs': ('text/html', ATTRIBUTES),
    '/sizes': ('text/html', SIZING),
    '/choice': ('text/html', CHOICE),
    '/labels': ('text/html', LABELS),
    '/hidden': ('text/html', HIDDEN),
    '/style': ('text/html', PAGE),
    '/first.css': ('text/css; charset=UTF-8', SHEET),
    '/second.css': ('text/css', gzip.compress(b'.tone {background: #13579bff}')),
    '/not-css': ('text/html', b'p {display:none!important}'),
    '/full': ('text/html', FULL),
}


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.paths.append(self.path)
        mime, data = REPLIES.get(self.path, ('text/html', b'Unexpected'))
        self.send_response(200)
        self.send_header('Content-Type', mime)
        if self.path == '/second.css':
            self.send_header('Content-Encoding', 'gzip')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def colors(vm, expected, y=254):
    until = time.monotonic() + 4
    while time.monotonic() < until:
        frame = desktop.capture(vm)
        got = [desktop.crop(frame, 790, y + 24 * i, 1, 1).hex()
               for i in range(len(expected))]
        if got == expected:
            return frame
        time.sleep(.025)
    raise RuntimeError(f'CSS rows {got} expected {expected}\n{vm.log()[-900:]}')


def rows(vm, expected):
    frame = colors(vm, expected)
    samples = [desktop.crop(frame, 395, 254 + 24*i, 115, 17) for i in (9, 10)]
    ink = bytes.fromhex('143142')
    require(0 < samples[0].count(ink) < samples[1].count(ink),
            'Expected more foreground pixels for bold than regular text')


def palette(vm, server, origin):
    start = len(server.paths)
    ok = 'BROWSER HTTP status=0xc8 '
    load(vm, origin + '/hues', ok)
    colors(vm, ['ff0000', '00ffff', '0000ff', '80ff00', '00ffff', '808080',
                '80ff00', '336699', 'ff8000', '0dff00'] + ['123456'] * 5)
    print('ZUNDER CSS PASS | HSL angles, fractional channels, clamping, invalid colors')
    load(vm, origin + '/channels', ok)
    colors(vm, ['336699', '0a141e', '1a334d', '0a141e', '80ff00', 'dfc490',
                '04080c', '123456', '123456', '123456'])
    print('ZUNDER CSS PASS | channel variables, alpha suffix, fallback and cycle detection')
    load(vm, origin + '/alpha', ok)
    frame = colors(vm, ['902030', '183088', '138c3a', '971e2d', '2a4b6c', '204060',
                        '204060', 'ffffff', '000000', '90a030', '90a0b0', 'c8d0d8',
                        '204060', '808080'])
    # Red at 50% is inherited before blending. It must adapt to each new fill.
    for i, ink in enumerate(['c81018', '8c1844', '89461d', 'cb0f17', '952636', '902030',
                             '902030', 'ff8080', '800000', 'c85018', 'c85058', 'e4686c']):
        sample = desktop.crop(frame, 395, 254 + 24*i, 115, 17)
        require(bytes.fromhex(ink) in sample, f'Wrong inherited ink in row {i + 1}')
    sample = desktop.crop(frame, 395, 254 + 24*12, 115, 17)
    require(sample == bytes.fromhex('204060') * (115*17), 'Transparent text painted ink')
    require(server.paths[start:] == ['/hues', '/channels', '/alpha'],
            'Unexpected color fixture request')
    print('ZUNDER CSS PASS | alpha in RGB, HSL and hex, nested layers, inherited text')


def responsive(vm, server, origin):
    start = len(server.paths)
    ok = 'BROWSER HTTP status=0xc8 '
    load(vm, origin + '/attrs', ok)
    colors(vm, ['145fc7', '412378', '321fa5', '274886', '412378'])
    print('ZUNDER CSS PASS | word, language, prefix, suffix, substring, case modifiers')
    load(vm, origin + '/children', ok)
    colors(vm, CHILD_COLORS)
    print('ZUNDER CSS PASS | first-child, signed An+B, hidden siblings, invalid expressions')
    load(vm, origin + '/class-rows', ok)
    before = ['143142'] * 3
    after = ['4088aa', 'cc82ac', '25aa51']
    colors(vm, before)
    vm.key('f7')
    colors(vm, after)
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    colors(vm, after)
    vm.key('f7')
    colors(vm, before)
    print('ZUNDER CSS PASS | live classes, child positions, tab restoration, script reset')
    load(vm, origin + '/functions', ok)
    colors(vm, ['123456', '581694', '3a4765', '553322', '874921', '234698', '565611'])
    print('ZUNDER CSS PASS | is, where, not, specificity, strict and forgiving lists, depth')
    load(vm, origin + '/states', ok)
    colors(vm, ['178346', '156789', '123456', '123456', '178346',
                '745613', '389144', '831944', '196246', '357924'])
    print('ZUNDER CSS PASS | inherited language, empty language, static controls and links')
    load(vm, origin + '/resets', ok)
    frame = colors(vm, ['bcddef', 'bcddef', 'bcddef', 'dac461'])
    samples = [desktop.crop(frame, 395, 254 + 24*i, 115, 17) for i in range(4)]
    dark = bytes.fromhex('143142')
    require(0 < samples[1].count(dark) < samples[0].count(dark) == samples[2].count(dark)
            and bytes.fromhex('478321') in samples[3], 'CSS reset or foreground priority')
    print('ZUNDER CSS PASS | inherit, initial, unset, currentColor, transparent, last wins')
    load(vm, origin + '/bounds', ok)
    colors(vm, ['123456', '316dab'])
    print('ZUNDER CSS PASS | 512 style blocks and 16 linked root properties')
    load(vm, origin + '/sizes', ok)
    pixel(vm, '391296')
    frame = desktop.capture(vm)
    tracks = [desktop.crop(frame, x, 250, 1, 1).hex() for x in (513, 514, 529, 530)]
    require(tracks == ['5adcea', 'ffffff', 'ffffff', '391296'],
            f'Incorrect rem track width or em gap {tracks}')
    load(vm, origin + '/responsive', ok)
    colors(vm, BASE)
    vm.key('s', 'ctrl')
    colors(vm, THEME)
    vm.key('t', 'ctrl')
    load(vm, origin + '/full', ok)
    pixel(vm, '632eab')
    vm.key('w', 'ctrl')
    colors(vm, THEME)
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    colors(vm, NARROW)
    desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB FULL')
    colors(vm, WIDE, y=155)
    desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB WINDOW')
    colors(vm, NARROW)
    desktop.expect_event(vm, lambda: vm.drag(962, 667, 1214, 667), 'WM RESIZE w=')
    colors(vm, THEME)
    expected = ['/attrs', '/children', '/class-rows', '/functions', '/states', '/resets',
                '/bounds', '/sizes', '/responsive', '/theme.css', '/full']
    require(server.paths[start:] == expected, f'Unexpected requests {server.paths[start:]}')
    print('ZUNDER CSS PASS | aliases, fallback, cycles, units, responsive rules, full screen and restore')


def check(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    toggle(vm, 'ONLINE')
    load(vm, origin + '/style', 'BROWSER HTTP status=0xc8 ')
    rows(vm, BEFORE)
    require(server.paths == ['/style'], 'CSS fetched before consent')
    vm.key('s', 'ctrl')
    rows(vm, AFTER)
    paths = ['/style', '/first.css', '/second.css', '/not-css']
    require(server.paths == paths, f'Unexpected requests {server.paths}')
    print('ZUNDER CSS PASS | cascade, media, compound selectors, variables, weight, external order, MIME, gzip')
    vm.key('t', 'ctrl')
    load(vm, origin + '/full', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '632eab')
    vm.key('w', 'ctrl')
    rows(vm, AFTER)
    require(server.paths == paths + ['/full'], 'Stylesheet repeated on tab restoration')
    print('ZUNDER CSS PASS | 96 rules, restored tab, no implicit stylesheet request')
    load(vm, origin + '/hidden', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '5adcea')
    require(server.paths == paths + ['/full', '/hidden'], 'Unexpected resource request')
    print('ZUNDER CSS PASS | HTML hidden attribute, inherited visibility, visible sibling')
    load(vm, origin + '/labels', 'BROWSER HTTP status=0xc8 ')
    # A different fourth row on each page ensures a fresh frame before
    # comparing the first three rows. The first row is deliberately alike.
    expected = desktop.crop(colors(vm, ['4a56bc'], y=326), 390, 248, 235, 72)
    load(vm, origin + '/choice', 'BROWSER HTTP status=0xc8 ')
    frame = colors(vm, ['547da1'], y=326)
    require(desktop.crop(frame, 390, 248, 235, 72) == expected,
            'Wrong select label or visibility')
    print('ZUNDER CSS PASS | late display rule, aria-hidden, read-only select labels')
    palette(vm, server, origin)
    responsive(vm, server, origin)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
            server.paths = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
