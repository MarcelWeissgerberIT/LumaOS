"""Offline Google and GitHub OAuth wire profiles in the stock ARM64 guest.

A private UNIX socket replaces QEMU user networking. Only the two synthetic
HTTPS peers in test_zunder_oauth.py exist on this NIC. No host DNS, Internet,
host trust changes or public accounts. The forms and profiles are simulated.
Test both a new authorization and a previously approved issuer session,
then require reauthentication after clearing the browser's cookie store.
"""
from pathlib import Path
import select
import socket
import struct
import tempfile
import threading

from test_network import SERVER, Peer, packet
from test_system import require
from test_zunder import guest
from test_zunder_oauth import exercise, services


def question(host):
    return b''.join(bytes([len(part)]) + part.encode('ascii') for part in host.split('.')) + b'\0\0\1\0\1'


class Fixture(Peer):
    """Provide one serial TCP exchange at a time, matching Zunder's loader.

    Peer handles ARP, framing, checksums and DNS inside the private guest
    network. Multiplex its reads with responses from the two fixed local
    sockets. TLS bytes pass through unchanged in both directions.
    """

    def __init__(self, link, host, app, provider):
        super().__init__(self)
        self.link = link
        self.names = {question('studio.test'), question(host)}
        self.queries = set()
        self.ports = {8443: app, 443: provider}
        self.tls = None

    def sendall(self, data):
        self.link.sendall(data)

    def recv(self, size):
        while self.tls:
            ready = select.select([self.link, self.tls], [], [], 20)[0]
            require(ready, 'Fixture socket timeout')
            if self.link in ready:
                break
            body = self.tls.recv(1200)
            if body:
                self.reply(0x18, body)
            else:
                self.close()
                self.reply(0x11)
        return self.link.recv(size)

    def close(self):
        if self.tls:
            self.tls.close()
            self.tls = None

    def dns(self, data):
        name = data[20:]
        require(name in self.names, 'Unexpected test DNS question')
        self.queries.add(name)
        super().dns(data)

    def reply(self, flags, body=b''):
        header = struct.pack('!HHIIBBHHH', self.port, self.client, self.seq, self.ack,
                             80, flags, 16384, 0, 0)
        self.frame(packet(SERVER, 6, header + body))
        self.seq += len(body) + int(bool(flags & 3))

    def tcp(self, segment):
        client, port, seq = struct.unpack_from('!HHI', segment)
        flags = segment[13]
        body = segment[(segment[12] >> 4) * 4:]
        require(port in self.ports, 'Unexpected TCP port')
        if flags & 2:
            self.close()
            self.client, self.port, self.seq, self.ack = client, port, 1, (seq + 1) & 0xffffffff
            self.tls = socket.socket()
            self.tls.settimeout(4)
            self.tls.connect(('127.0.0.1', self.ports[port]))
            self.reply(0x12)
            return
        require((client, port) == (self.client, self.port), 'Unexpected parallel TCP request')
        if flags & 4:
            self.close()
            return
        if body:
            require(seq == self.ack, 'Unexpected TCP sequence')
            if self.tls:
                self.tls.sendall(body)
            self.ack = (seq + len(body)) & 0xffffffff
            self.reply(0x10)
        if flags & 1:
            self.ack = (self.ack + 1) & 0xffffffff
            self.reply(0x11 if self.tls else 0x10)
            self.close()


def run(profile, host):
    with tempfile.TemporaryDirectory() as folder, socket.socket(socket.AF_UNIX) as listener:
        tmp = Path(folder)
        listener.bind(str(tmp / 'network.sock'))
        listener.listen(1)
        listener.settimeout(5)
        with services(tmp, host) as (peers, account):
            ports = [int(authority.partition(':')[2]) for authority, _ in peers]
            pins = [('studio.test:8443', peers[0][1]), (host, peers[1][1])]
            with guest(tmp, pins, isolated=True) as vm, listener.accept()[0] as link:
                listener.close()
                network = Fixture(link, host, *ports)
                worker = threading.Thread(target=network.serve, daemon=True)
                worker.start()
                try:
                    exercise(tmp, vm, 'https://studio.test:8443', account, None, profile)
                finally:
                    link.shutdown(socket.SHUT_RDWR)
                    worker.join(timeout=3)
                    network.close()
                    if network.error:
                        raise network.error
                require(not worker.is_alive() and network.queries == network.names, 'Incomplete private NIC test')
    print(f'OAUTH {profile.upper()} LOCAL PASS | isolated DNS, TLS, login, choice, consent, S256, profile, tenant, logout, cookie clear')


if __name__ == '__main__':
    run('google', 'accounts.google.com')
    run('github', 'github.com')
