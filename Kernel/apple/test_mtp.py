"""Model the J713 DockChannel FIFO in QEMU using two device read watchpoints.

The firmware claim and all packets are synthetic. The machine runs the
unmodified release Mach-O. No physical input, network listener or guest test
interface is needed. The only device writes are to two words of guest RAM.
"""
import socket
import struct
import test as board
from test import require
from test_mtp_tree import HANDOVER, fixture, make_tree

COUNT = 0x394b3402c
WORD = 0x394b34028


def packet(interface, seq, payload):
    body = struct.pack('<BBHI', 0, 0, len(payload), 0) + payload
    body += bytes(-len(body) % 4)
    data = struct.pack('<BBHBBH', 8, 0x12, len(body), seq, interface, 0) + body
    checksum = ~sum(n for n, in struct.iter_unpack('<I', data)) & 0xffffffff
    return data + struct.pack('<I', checksum)


def messages():
    # Synthetic HID keyboard, report ID 1, modifiers, six keys and a trailing
    # consumer/vendor byte. Nothing is taken from a host input device.
    desc = bytes.fromhex('05010906a1018501050719e029e715002501750195088102750895018101'
                         '05071900296515002565750895068100050c09b875019501810205ff0903'
                         '750795018102c0')
    info = struct.pack('<BBBB16sBB', 0xf0, 1, 0, 3, b'keyboard', 0, 0)
    info += struct.pack('<HH', 0, len(desc)) + desc + struct.pack('<HH6x', 2, 6)
    return (packet(0, 0, info), packet(0, 1, bytes([0xf1, 3, 0, 0])),
            packet(3, 0, bytes([1, 0, 0, 4])+bytes(6)), packet(3, 1, bytes([1])+bytes(9)))


class Fifo:
    """Supply one LE word just before the guest reads a modelled register."""
    def __init__(self, sock):
        self.sock = sock
        require(self.request('?').startswith('T05'), 'expected stopped QEMU')
        for addr in (COUNT, WORD):
            self.ok(f'Z3,{addr:x},4')

    def request(self, command):
        raw = command.encode('ascii')
        self.sock.sendall(b'$'+raw+b'#%02x' % (sum(raw) & 255))
        require(self.sock.recv(1) == b'+' and self.sock.recv(1) == b'$', 'RSP framing')
        data = bytearray()
        while len(data) < 1024:
            char = self.sock.recv(1)
            require(char, 'QEMU closed its test socket')
            if char == b'#':
                break
            data.extend(char)
        check = self.sock.recv(1)+self.sock.recv(1)
        require(len(data) < 1024 and int(check, 16) == sum(data) & 255, 'RSP checksum')
        self.sock.sendall(b'+')
        return data.decode('ascii')

    def ok(self, command):
        require(self.request(command) == 'OK', 'QEMU FIFO setup')

    def expect(self, addr):
        stop = self.request('c')
        require(f'rwatch:{addr:x};' in stop, f'expected FIFO read at {addr:#x}, got {stop}')

    def supply(self, addr, data):
        require(addr in (WORD, COUNT) and len(data) == 4, 'unexpected device access')
        self.ok(f'M{addr:x},4:{data.hex()}')
        self.ok(f'z3,{addr:x},4')
        require(self.request('s').startswith('T05'), 'device read')
        self.ok(f'Z3,{addr:x},4')

    def burst(self, data):
        # The guest is stopped on the count register. After a burst the next
        # count read proves that the previous words reached the receiver.
        self.supply(COUNT, struct.pack('<I', len(data)))
        for pos in range(0, len(data), 4):
            self.expect(WORD)
            self.supply(WORD, data[pos:pos+4])
        self.expect(COUNT)

    def finish(self, count=0):
        self.supply(COUNT, struct.pack('<I', count))
        self.ok(f'z3,{COUNT:x},4')
        self.ok(f'z3,{WORD:x},4')


def exercise(f, mode, *, image_path=board.IMAGE, capture='Keyboard.png'):
    frames = {}

    def simulate(work, address, dump, framebuffer):
        def state(phase, held):
            values = struct.unpack('<8Q', dump(address+448, 64))
            require(values == (phase, held)+(0,)*6, str(values))

        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(8)
            sock.connect(str(work/'fixture.sock'))
            fifo = Fifo(sock)
            fifo.expect(COUNT)
            state(2, 0)
            init, ready, down, up = messages()
            if mode == 'overflow':
                fifo.finish(2049)
                return
            if mode == 'silent':
                fifo.finish()
                return
            if mode == 'no-ready':
                fifo.burst(init)
                fifo.finish(3)
                return
            if mode == 'timeout':
                fifo.burst(init[:4])
                fifo.finish()
                return
            if mode == 'length':
                fifo.finish(4)
                return  # zeroed data register, invalid first word
            fifo.burst(down)  # early input is ignored
            fifo.burst(init[:4])
            fifo.burst(init[4:])
            state(2, 0)
            fifo.burst(ready)
            state(3, 0)
            frames['ready'] = framebuffer(False)
            fifo.burst(down[:-1]+bytes([down[-1] ^ 1]))
            state(3, 0)
            fifo.burst(down)
            state(3, 1)
            frames['pressed'] = framebuffer(False)
            fifo.burst(down)
            state(3, 1)
            fifo.burst(up)
            state(3, 0)
            frames['released'] = framebuffer(False)
            for key, name in [(40, 'details'), (41, 'home')]:
                fifo.burst(packet(3, key, bytes([1, 0, 0, key])+bytes(6)))
                state(3, 1)
                fifo.burst(up)
                state(3, 0)
                frames[name] = framebuffer(False)
            fifo.finish()

    duration = {'timeout': 2, 'silent': 3, 'no-ready': 3}.get(mode, 1)
    r = board.run(f, dock=simulate, seconds=duration, image_path=image_path)
    require(r['code'] == 0 and r['air'][-1] == 0x01828384, 'boot or services stalled')
    expected = 3 if mode == 'live' else 4
    require(r['mtp'] == (expected,)+(0,)*7, str(r['mtp']))
    if mode == 'live':
        board.capture_air(image_path.with_name(capture), f, frames['ready'])
        # A second may elapse between snapshots on slower hosts. Exclude
        # only the independent clock, which has its own coverage in test_air.
        s = min(f['width']//640, f['height']//360, 4)
        pitch = f['pitch']
        for name, pixels in frames.items():
            buf = bytearray(pixels)
            for line in range(80*s, 102*s):
                at = (f['height']//2+line)*pitch+(f['width']//2-60*s)*4
                buf[at:at+480*s] = bytes(480*s)
            frames[name] = buf
        require(frames['ready'] == frames['released'] != frames['pressed'], 'press/release')
        require(frames['home'] == frames['ready'] != frames['details'], 'Enter / Escape')
        # No press may redraw the logo, progress or surrounding display.
        top = f['height']//2+107*s
        caption = slice((f['height']//2+27*s)*pitch, (f['height']//2+49*s)*pitch)
        require(frames['details'][caption] != frames['ready'][caption], 'details caption')
        start, end = top*pitch, (top+32*s)*pitch
        for region in [slice(None, start), slice(end, None)]:
            require(frames['ready'][region] == frames['pressed'][region], 'unrelated redraw')
    print(f'APPLE MTP FIFO PASS | {mode} | unmodified Mach-O | services continue')


def main():
    panel = board.air_fixture(depth=32, mtp=make_tree(), handover=HANDOVER)
    exercise(panel, 'live')
    for fault in ('overflow', 'length', 'timeout', 'silent', 'no-ready'):
        exercise(fixture('valid', HANDOVER), fault)
    for invalid in [HANDOVER[:-1], HANDOVER+b'\0', *(HANDOVER[:i]+bytes([HANDOVER[i]^1])
                    +HANDOVER[i+1:] for i in [0, 8, 16, 24])]:
        r = board.run(fixture('valid', invalid))
        require(r['code'] == 0 and r['mtp'] == (1,)+(0,)*7, 'bad handover enabled FIFO')
    print('APPLE MTP HANDOFF PASS | 6 invalid claims | device remains inactive')


if __name__ == '__main__':
    main()
