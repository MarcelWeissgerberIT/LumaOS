"""LumaOS-Netztests. HTTP über Loopback, DNS und Routing im isolierten Socketpaar."""
import contextlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import socket
import struct
import subprocess
import threading

import boot


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


@contextlib.contextmanager
def guest(backend=None, sock=None):
    args = boot.machine(network=backend == 'user') + ['-serial', 'stdio', '-display', 'none']
    if sock:
        args += ['-global', 'virtio-mmio.force-legacy=false', '-netdev', backend,
                 '-device', 'virtio-net-device,netdev=web']
    vm = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          pass_fds=(sock.fileno(),) if sock else ())
    try:
        uart = boot.Uart(vm)
        ready = uart.until(b'READY h help')
        require((b'NET READY' in ready) == bool(backend), 'Unerwarteter Gerätezustand')
        yield uart
        uart.send(b'q')
        uart.until(b'PARKED', 8)
    finally:
        boot.stop(vm)


def fetch(uart, url, status, length=0, content=None):
    uart.send(b'f' + url.encode('ascii') + b'\r')
    result = uart.until(b'BROWSER END\r\n', 18)
    expected = f'BROWSER HTTP status={status:#x} bytes={length:#x}\r\n'.encode()
    require(expected in result, f'{url} erwartet {expected!r}, erhalten {result[-650:]!r}')
    if content:
        require(content in result.split(expected, 1)[1], f'Text fehlt zu {url}: {result[-600:]!r}')


HTML = b'<html><title>LumaTest</title><body>LokaleAntwort</body></html>'
LIMIT = b'<p>Grenzwert</p>'.ljust(262144, b' ')
CHUNKS = b'<p>ChunkAntwort</p>'


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.requests.append((self.path, self.headers['Host']))
        head = b'HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n'
        if self.path == '/redirect':
            response = b'HTTP/1.1 302 Found\r\nLocation: /unexpected\r\nContent-Length: 0\r\n\r\n'
        elif self.path == '/chunked':
            response = head + b'Transfer-Encoding: chunked\r\n\r\n'
            for data in (CHUNKS[:7], CHUNKS[7:]):
                response += f'{len(data):x};foo=bar\r\n'.encode() + data + b'\r\n'
            response += b'0\r\nX-End: yes\r\n\r\n'
        elif self.path == '/close':
            response = head + b'\r\n' + HTML
        elif self.path == '/badchunk':
            response = head + b'Transfer-Encoding: chunked\r\n\r\nXYZ\r\n'
        elif self.path == '/bigchunk':
            response = head + b'Transfer-Encoding: chunked\r\n\r\n40001\r\n'
        elif self.path == '/empty':
            response = head + b'Content-Length: 0\r\n\r\n'
        elif self.path == '/gzip':
            response = head + b'Content-Encoding: gzip\r\n\r\n'
        elif self.path == '/large':
            response = head + b'Content-Length: 262145\r\n\r\n'
        elif self.path == '/broken':
            response = head + b'Content-Length: 64\r\n\r\nx'
        elif self.path == '/conflict':
            response = head + b'Content-Length: 3\r\nTransfer-Encoding: chunked\r\n\r\n'
        else:
            body = LIMIT if self.path == '/limit' else HTML
            response = head + f'Content-Length: {len(body)}\r\n\r\n'.encode() + body
        for i in range(0, len(response), 373):
            self.wfile.write(response[i:i+373])


def local():
    with ThreadingHTTPServer(('127.0.0.1', 0), Page) as http:
        http.requests = []
        server = threading.Thread(target=http.serve_forever, daemon=True)
        server.start()
        authority = f'10.0.2.2:{http.server_port}'
        url = 'http://' + authority
        try:
            with guest() as uart:
                fetch(uart, url + '/', 1)
            require(not http.requests, 'Zugriff ohne Netzgerät')
            with guest('user') as uart:
                require(not http.requests, 'Zugriff beim Booten')
                fetch(uart, url + '/?q=1#fragment', 200, len(HTML), b'LokaleAntwort')
                fetch(uart, url + '/chunked', 200, len(CHUNKS), b'ChunkAntwort')
                fetch(uart, url + '/close', 200, len(HTML), b'LokaleAntwort')
                fetch(uart, url + '/limit', 200, 262144, b'Grenzwert')
                fetch(uart, url + '/large', 6)
                fetch(uart, url + '/broken', 5)
                fetch(uart, url + '/conflict', 5)
                fetch(uart, url + '/badchunk', 5)
                fetch(uart, url + '/bigchunk', 6)
                fetch(uart, url + '/empty', 200)
                fetch(uart, url + '/gzip', 7)
                fetch(uart, url + '/redirect', 302)
                fetch(uart, 'http://10.0.2.2:65536/', 2)
                fetch(uart, 'http://10.0.2.999/', 2)
                fetch(uart, 'http://10.0.2.2:0/', 2)
                fetch(uart, url + '/', 200, len(HTML))
            paths = ['/?q=1', '/chunked', '/close', '/limit', '/large', '/broken',
                     '/conflict', '/badchunk', '/bigchunk', '/empty', '/gzip', '/redirect', '/']
            require(http.requests == [(p, authority) for p in paths], str(http.requests))
        finally:
            http.shutdown()
            server.join(timeout=3)
    print('NET LOCAL PASS | offline, ARP, TCP, HTTP, 262144 Bytes, Chunking, Größenlimit, Fehler, kein Redirect')


# Diese Adressen bleiben im Socketpaar. Der Test hat keine Verbindung zum
# DNS-Resolver des Hosts oder zum Internet.
GUEST = socket.inet_aton('10.0.2.15')
ROUTER = socket.inet_aton('10.0.2.2')
DNS = socket.inet_aton('10.0.2.3')
SERVER = socket.inet_aton('203.0.113.8')
MAC = bytes.fromhex('020000000001')


def check(data):
    padded = data + bytes(len(data) & 1)
    total = sum(v[0] for v in struct.iter_unpack('!H', padded))
    while total > 65535:
        total = (total & 65535) + (total >> 16)
    return 65535 - total


def packet(src, proto, payload):
    pseudo = src + GUEST + struct.pack('!HH', proto, len(payload))
    idx = 6 if proto == 17 else 16
    code = check(pseudo + payload)
    payload = payload[:idx] + struct.pack('!H', code or 65535) + payload[idx+2:]
    header = struct.pack('!HHHHBBH4s4s', 0x4500, 20 + len(payload), 1, 0x4000, 64, proto, 0, src, GUEST)
    return b'\x08\x00' + header[:10] + struct.pack('!H', check(header)) + header[12:] + payload


def read_exact(sock, n):
    buffer = bytearray()
    while len(buffer) < n:
        piece = sock.recv(n - len(buffer))
        if not piece:
            raise EOFError()
        buffer.extend(piece)
    return bytes(buffer)


class Peer:
    def __init__(self, sock):
        self.sock = sock
        self.error = None
        self.request = bytearray()
        self.hops = []
        self.probes = 0

    def frame(self, body):
        data = self.mac + MAC + body
        self.sock.sendall(struct.pack('!I', len(data)) + data)

    def serve(self):
        try:
            while True:
                n = struct.unpack('!I', read_exact(self.sock, 4))[0]
                require(14 <= n <= 1514, 'Ungültige Framelänge')
                f = read_exact(self.sock, n)
                self.mac = f[6:12]
                if f[12:14] == b'\x08\x06':
                    target = f[38:42]
                    require(target in (DNS, ROUTER), 'Unerwartete ARP-Anfrage')
                    self.hops.append(target)
                    self.frame(f[12:20] + b'\0\2' + MAC + target + self.mac + GUEST)
                    continue
                require(f[12:14] == b'\x08\0' and f[26:30] == GUEST, 'IPv4-Adresse')
                size = struct.unpack_from('!H', f, 16)[0]
                ip = f[14:14+size]
                require(check(ip[:20]) == 0, 'IP-Prüfsumme')
                proto = ip[9]
                data = ip[20:]
                require(check(ip[12:20] + struct.pack('!HH', proto, len(data)) + data) == 0,
                        'Transport-Prüfsumme')
                if proto == 17 and ip[16:20] == DNS:
                    self.dns(data)
                elif proto == 6 and ip[16:20] == SERVER:
                    self.tcp(data)
                else:
                    raise RuntimeError('Unerwartetes Ziel im isolierten Netz')
        except EOFError:
            pass
        except Exception as exc:
            self.error = exc

    def dns(self, data):
        require(data[2:4] == b'\0\x35', 'DNS-Port')
        q = data[8:]
        question = q[12:]
        alias = b'\x05alias\xc0\x0c'
        header = q[:2] + struct.pack('!HHHHH', 0x8180, 1, 2, 0, 0)
        if question.startswith(b'\x03bad'):
            alias = struct.pack('!H', 0xc000 + len(q) + 12)
        response = header + question + struct.pack('!HHHIH', 0xc00c, 5, 1, 1, len(alias)) + alias
        response += struct.pack('!HHHIH', 0xc000 + len(q) + 12, 1, 1, 1, 4) + SERVER
        udp = data[2:4] + data[:2] + struct.pack('!HH', len(response)+8, 0)
        self.frame(packet(DNS, 17, udp + response))

    def tcp(self, segment):
        seq = struct.unpack_from('!I', segment, 4)[0]
        flags = segment[13]
        request = segment[(segment[12] >> 4)*4:]
        server_seq = 0xfffffff0

        def send(s, a, flags, body=b'', options=b'', wrong=False):
            header = segment[2:4] + segment[0:2] + struct.pack(
                '!IIBBHHH', s & 0xffffffff, a & 0xffffffff, (20 + len(options)) << 2,
                flags, 8192, 0, 0)
            wire = packet(SERVER, 6, header + options + body)
            if wrong:
                wire = wire[:-1] + bytes([wire[-1] ^ 1])
            self.frame(wire)

        if flags & 2 and segment[2:4] == struct.pack('!H', 8080):
            send(0, seq+1, 0x14)
        elif flags & 2:
            self.probes += 1
            if self.probes > 1:  # erstes SYN verlieren, MSS erzwingt mehrere Segmente
                send(server_seq, seq+1, 0x12, options=b'\x02\x04\x00\x60')
        elif request:
            self.request.extend(request)
            ack = seq + len(request)
            if b'\r\n\r\n' not in self.request:
                send(server_seq+1, ack, 0x10)
                return
            body = b'HTTP/1.1 200 OK\r\nContent-Length: ' + str(len(HTML)).encode() + b'\r\n\r\n' + HTML
            send(server_seq+1, ack, 0x18, b'Ungeprueft', wrong=True)
            send(server_seq+21, ack, 0x18, body[20:])
            send(server_seq+1, ack, 0x18, body[:20])
            send(server_seq+1, ack, 0x18, body[:20])
            # Die nächste Übertragung überschneidet sich um zwei Bytes.
            send(server_seq+19, ack, 0x19, body[18:])


def isolated():
    server, nic = socket.socketpair()
    with server, nic:
        peer = Peer(server)
        worker = threading.Thread(target=peer.serve, daemon=True)
        worker.start()
        try:
            with guest(f'socket,id=web,fd={nic.fileno()}', nic) as uart:
                fetch(uart, 'http://bad.invalid/', 3)
                fetch(uart, 'http://203.0.113.8:8080/', 4)
                fetch(uart, 'http://test.invalid/page', 200, len(HTML), b'LokaleAntwort')
        finally:
            nic.close()
            worker.join(timeout=2)
            if peer.error:
                raise peer.error
        require(set(peer.hops) == {DNS, ROUTER} and peer.probes >= 2, 'Routing und SYN-Wiederholung')
        require(peer.request.startswith(b'GET /page HTTP/1.1\r\nHost: test.invalid\r\n'),
                'Host-Header')
    print('NET ISOLATED PASS | DNS, CNAME, Routing, SYN-Wiederholung, Sequenzüberlauf, Prüfsummen')


if __name__ == '__main__':
    local()
    isolated()
