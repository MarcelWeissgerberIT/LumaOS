"""Offline-WLAN-Prüfung mit einem simulierten ESP-AT-Modul an QEMUs zweitem PL011."""
import os
import pty
import select
import subprocess
import time
from pathlib import Path

from volume import emulator

KERNEL = Path(__file__).resolve().parent / 'build' / 'kernel.elf'
# Ausschließlich synthetische Eingaben. Kein DNS, kein Netzwerk und keine echte serielle Schnittstelle.
SSID = b'LumaSim'
PASSWORD = b'Simulated-Only-07'
HOST = b'board.invalid'
BODY = b'<html><body><p>GuestBrowserPass</p></body></html>'
SETUP = [b'AT', b'ATE0', b'AT+SYSSTORE=0', b'AT+CWMODE=1,0', b'AT+CIPMODE=0',
         b'AT+CIPMUX=0', b'AT+CIPDINFO=0', b'AT+CIPRECVTYPE=0']


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


class Module:
    def __init__(self, fd, reject=False):
        self.fd = fd
        self.reject = reject
        self.pending = b''
        self.stage = 0
        self.expected = 0
        self.connections = 0
        self.stopped = False
        self.target = b''

    def send(self, data):
        require(os.write(self.fd, data) == len(data), 'UART-Testadapter konnte nicht senden')

    def service(self):
        chunk = os.read(self.fd, 4096)
        require(chunk, 'Virtuelle UART geschlossen')
        self.pending += chunk
        require(len(self.pending) <= 4096, 'Unerwartet langer Auftrag des Gasts')
        while True:
            if self.expected:
                if len(self.pending) < self.expected:
                    return
                request, self.pending = self.pending[:self.expected], self.pending[self.expected:]
                self.expected = 0
                self.respond(request)
            elif b'\r\n' in self.pending:
                command, self.pending = self.pending.split(b'\r\n', 1)
                self.command(command)
            else:
                return

    def command(self, cmd):
        if self.stage < len(SETUP):
            require(cmd == SETUP[self.stage], 'Unerwartete Erstkonfiguration')
            self.stage += 1
            if cmd in (b'AT', b'ATE0'):
                self.send(cmd + b'\r\n')
            self.send(b'\r\nOK\r\n')
        elif self.stage == len(SETUP):
            require(cmd == b'AT+CWJAP="' + SSID + b'","' + PASSWORD + b'",,3,0', 'CWJAP-Protokollfehler')
            self.stage += 1
            if self.reject:
                self.send(b'\r\n+CWJAP:2\r\nERROR\r\n')
            else:
                self.send(b'WIFI CONNECTED\r\nWIFI GOT IP\r\n\r\nOK\r\n')
        elif cmd == b'AT+CWQAP':
            self.stopped = True
            self.send(b'WIFI DISCONNECT\r\nOK\r\n')
        elif cmd == b'AT+CIPCLOSE':
            self.send(b'ERROR\r\n')  # Gegenstelle war bereits geschlossen.
        elif cmd.startswith(b'AT+CIPSTART='):
            require(not self.reject and not self.stopped, 'Verbindungsversuch im Offline-Modus')
            self.connections += 1
            if cmd == b'AT+CIPSTART="TCP","absent.invalid",80,,,5000':
                self.send(b'DNS Fail\r\nERROR\r\n')
                return
            require(cmd in (b'AT+CIPSTART="TCP","board.invalid",8080,,,5000',
                            b'AT+CIPSTART="TCP","board.invalid",80,,,5000'), 'TCP-Ziel falsch')
            self.target = HOST + (b':8080' if b',8080,' in cmd else b'')
            self.send(b'CONNECT\r\n\r\nOK\r\n')
        elif cmd.startswith(b'AT+CIPSEND='):
            self.expected = int(cmd.split(b'=')[1])
            require(1 <= self.expected <= 1024, 'Ungültige Sendegröße')
            self.send(b'OK\r\n>')
        else:
            raise RuntimeError('Unbekannter Befehl für den simulierten Adapter')

    def respond(self, request):
        lines = request.split(b'\r\n')
        path = lines[0].split(b' ')[1]
        require(lines == [b'GET ' + path + b' HTTP/1.0', b'Host: ' + self.target,
                          b'Connection: close', b'Accept-Encoding: identity', b'', b''],
                'HTTP-Anfrage stimmt nicht mit der freigegebenen Adresse überein')
        self.send(b'\r\nRecv %d bytes\r\nSEND OK\r\n' % len(request))
        status = b'200 OK'
        length = len(BODY)
        if path == b'/brokenframe':
            self.send(b'\r\n+IPD,70000:OK\r\nCLOSED\r\n')
            return
        extra = b''
        if path == b'/duplicate':
            extra = b'Content-Length: %d\r\n' % length
        elif path == b'/chunked':
            extra = b'Transfer-Encoding: chunked\r\n'
        elif path == b'/missing':
            status = b'404 Not Found'
        elif path == b'/incomplete':
            length += 1
        elif path == b'/large':
            length = 65537
        else:
            require(path == b'/read?p=1', 'Unerwarteter Pfad oder Fragment übertragen')
        response = (b'HTTP/1.1 ' + status + b'\r\nContent-Type: text/html\r\n' + extra
                    + b'Content-Length: %d\r\n\r\n' % length + BODY)
        # TCP trennt auch innerhalb von Status, Headern und Nutzdaten.
        cuts = (0, 3, 21, 37, len(response) - 5, len(response))
        for begin, end in zip(cuts, cuts[1:]):
            data = response[begin:end]
            self.send(b'\r\n+IPD,%d:' % len(data) + data)
        self.send(b'\r\nCLOSED\r\n')


class Session:
    def __init__(self, cpu, reject=False, enabled=True):
        self.master, self.slave = pty.openpty()
        self.sim = Module(self.master, reject)
        args = [emulator(), '-machine', 'virt,gic-version=2', '-accel', 'tcg,thread=multi',
                '-cpu', cpu, '-m', '8192', '-smp', '4', '-display', 'none', '-nodefaults',
                '-monitor', 'none', '-nic', 'none', '-serial', 'stdio', '-kernel', str(KERNEL)]
        if enabled:
            args += ['-chardev', 'serial,id=esp,path=' + os.ttyname(self.slave),
                     '-serial', 'chardev:esp',
                     '-device', 'loader,addr=0xca000000,data=0x57494649,data-len=8']
        self.vm = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.STDOUT)
        self.log = b''
        self.cursor = 0

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        if self.vm.poll() is None:
            self.vm.terminate()
        try:
            self.vm.wait(timeout=3)
        except subprocess.TimeoutExpired:
            self.vm.kill()
            self.vm.wait()
        os.close(self.master)
        os.close(self.slave)

    def send(self, data):
        self.vm.stdin.write(data)
        self.vm.stdin.flush()

    def wait(self, marker, timeout=15):
        end = time.monotonic() + timeout
        while marker not in self.log[self.cursor:]:
            require(self.vm.poll() is None, 'QEMU wurde vorzeitig beendet')
            left = end - time.monotonic()
            require(left > 0, 'Keine Gastmeldung ' + marker.decode('ascii'))
            fds = select.select([self.vm.stdout, self.master], [], [], left)[0]
            if self.master in fds:
                self.sim.service()
            if self.vm.stdout in fds:
                data = os.read(self.vm.stdout.fileno(), 8192)
                require(data, 'Gastkonsole geschlossen')
                self.log += data
                require(len(self.log) < 262144 and SSID not in self.log and PASSWORD not in self.log,
                        'Protokoll zu groß oder vertrauliche UART-Daten in der Gastkonsole')
                require(b'FAIL code=' not in self.log and b'FATAL ' not in self.log, 'Gastfehler')
        stop = self.log.index(marker, self.cursor) + len(marker)
        segment = self.log[self.cursor:stop]
        self.cursor = stop
        return segment

    def login(self, password=PASSWORD):
        self.wait(b'WIFI READY\r\n')
        self.send(bytes((len(SSID), len(password))) + SSID + password)
        self.wait(b'WIFI CONNECTED\r\n' if password == PASSWORD and not self.sim.reject
                  else b'WIFI OFFLINE\r\n')
        self.wait(b'READY h help')

    def get(self, url, code, size=0):
        self.send(b'f' + url + b'\r')
        reply = self.wait(b'BROWSER END\r\n')
        marker = f'BROWSER HTTP status={code:#x} bytes={size:#x}\r\n'.encode()
        require(marker in reply, 'Unerwarteter Browserstatus für ' + url.decode())
        if code == 200:
            require(b'GuestBrowserPass' in reply, 'HTTP-Inhalt fehlt im Browser')


def main():
    for cpu in ('cortex-a53', 'cortex-a72'):
        with Session(cpu) as s:
            s.login()
            s.get(b'http://board.invalid:8080/read?p=1', 200, len(BODY))
            s.get(b'http://board.invalid/missing', 404, len(BODY))
            s.get(b'http://absent.invalid/', 3)
            s.get(b'http://board.invalid/incomplete', 5)
            s.get(b'http://board.invalid/large', 6)
            s.get(b'http://board.invalid/duplicate', 5)
            s.get(b'http://board.invalid/chunked', 7)
            s.get(b'http://board.invalid:65536/', 2)
            s.get(b'https://board.invalid/', 12)
            s.get(b'http://user@board.invalid/', 2)
            require(s.sim.connections == 7, 'Unerwartete TCP-Anfragen')
            s.send(b'0')
            s.wait(b'WIFI DISCONNECTED\r\n')
            require(s.sim.stopped, 'Trennung fehlt')
            s.get(b'http://board.invalid/', 1)
            require(s.sim.connections == 7, 'Anfrage trotz Trennung')
        print(cpu, 'WLAN PASS | PL011 + ESP-AT simulator | join, HTTP, DNS, reject, disconnect')
    with Session('cortex-a72') as s:
        s.login()
        s.sim.send(b'WIFI DISCONNECT\r\n')
        time.sleep(0.05)
        s.get(b'http://board.invalid/', 1)
        require(not s.sim.connections, 'HTTP trotz Verlust der WLAN-Verbindung')
    with Session('cortex-a72') as s:
        s.login()
        s.get(b'http://board.invalid/brokenframe', 6)
        s.get(b'http://board.invalid/', 1)
        require(s.sim.stopped and s.sim.connections == 1, 'Verarbeitung nach +IPD-Fehler')
    with Session('cortex-a72', reject=True) as s:
        s.login()
        require(not s.sim.connections, 'HTTP trotz abgelehnter Anmeldung')
    with Session('cortex-a72') as s:
        s.login(b'bad,quote"')
        require(s.sim.stage == 0, 'Ungültige Anmeldedaten erreichten UART1')
    with Session('cortex-a72', enabled=False) as s:
        s.wait(b'READY h help')
        require(b'WIFI READY' not in s.log and s.sim.stage == 0, 'WLAN ohne Startoption')
    print('WLAN OFFLINE PASS | link loss, malformed +IPD, bad password, invalid parameters, default off, secret logs absent')


if __name__ == '__main__':
    main()
