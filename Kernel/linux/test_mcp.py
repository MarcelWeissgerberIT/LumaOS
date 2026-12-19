"""python3 -B linux/test_mcp.py. MCP über eine UART-Attrappe, ohne VM oder Netzwerk."""
import json
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex
import codex_mcp as mcp


OPEN = b'LUMA MCP OPEN'
DATA = b'LUMA MCP DATA '
HOST = b'Host: 127.0.0.1:8765'
POST = b'POST /mcp HTTP/1.1\r\n' + HOST + b'\r\nContent-Type: application/json; charset=utf-8\r\n'


def http(body, extra=b''):
    return POST + extra + f'Content-Length: {len(body)}\r\n\r\n'.encode() + body


def request(method, params=None, ident=1):
    obj = {'jsonrpc': '2.0', 'method': method}
    if params is not None:
        obj['params'] = params
    if ident is not None:
        obj['id'] = ident
    return http(json.dumps(obj, ensure_ascii=False).encode('utf-8', 'backslashreplace'))


def tool(command):
    return {'name': 'lsh', 'arguments': {'command': command}}


class UART:
    def __init__(self, pending=b''):
        self.pending = pending
        self.sent = []

    def send(self, packet):
        self.sent.append(bytes(packet))

    def until(self, marker, seconds):
        line, sep, self.pending = self.pending.partition(marker)
        if not sep or seconds <= 0:
            raise AssertionError('Kein weiterer serieller Rahmen erwartet')
        return line + sep


class MCPTest(unittest.TestCase):
    def setUp(self):
        for name in ('socket.socket', 'subprocess.Popen'):
            guard = patch(name, side_effect=AssertionError(name))
            guard.start()
            self.addCleanup(guard.stop)
        self.execute = Mock(return_value=(0, 'Antwort'))
        self.tools = mcp.Tools(self.execute)
        self.uart = UART()

    def transmit(self, packet, status=200, step=4096):
        """Jedes Fragment quittieren. Erst beim letzten kommt ein HTTP-Paket."""
        self.tools.exchange(OPEN, self.uart)
        for pos in range(0, len(packet), step):
            chunk = packet[pos:pos + step]
            self.tools.exchange(DATA + chunk.hex().encode(), self.uart)
            self.assertEqual(len(self.uart.sent), 1)
            raw = self.uart.sent.pop()
            size, = struct.unpack('<I', raw[:4])
            self.assertEqual(size, len(raw) - 4)
            self.assertLessEqual(size, 65536)
            if pos + len(chunk) < len(packet):
                self.assertEqual(size, 0)
        head, sep, body = raw[4:].partition(b'\r\n\r\n')
        self.assertTrue(sep)
        self.assertTrue(head.startswith(f'HTTP/1.1 {status} '.encode()))
        self.assertIn(b'Connection: close', head.split(b'\r\n'))
        self.assertIn(f'Content-Length: {len(body)}'.encode(), head.split(b'\r\n'))
        return json.loads(body) if body else None

    def initialize(self):
        data = self.transmit(request('initialize', {'protocolVersion': '2025-06-18'}))
        self.assertEqual(data['result']['protocolVersion'], '2025-06-18')
        self.assertIsNone(self.transmit(request('notifications/initialized', ident=None), 202))

    def test_requires_both_initialization_steps(self):
        call = request('tools/call', tool('pwd'))
        self.transmit(request('notifications/initialized', ident=None), 202)
        self.assertEqual(self.transmit(call)['error']['code'], -32601)
        init = self.transmit(request('initialize', {'protocolVersion': 'unknown'}))
        self.assertEqual(init['result']['protocolVersion'], mcp.VERSIONS[0])
        self.assertEqual(set(init['result']['capabilities']), {'tools'})
        self.assertIn('error', self.transmit(request('tools/list')))
        self.assertIn('error', self.transmit(call))
        self.execute.assert_not_called()
        self.transmit(request('notifications/initialized', ident=None), 202)
        tools = self.transmit(request('tools/list'))['result']['tools']
        self.assertEqual([t['name'] for t in tools], ['lsh'])
        self.assertEqual(tools[0]['inputSchema']['required'], ['command'])
        self.assertFalse(tools[0]['inputSchema']['additionalProperties'])
        self.assertEqual(self.transmit(request('ping'))['result'], {})
        self.assertIn('error', self.transmit(request('resources/list')))
        self.transmit(request('initialize'))
        self.assertIn('error', self.transmit(call))
        self.execute.assert_not_called()

    def test_bytewise_request_utf8_and_framed_response(self):
        self.initialize()
        self.execute.return_value = (0, 'Grüße\nLUMA MCP OPEN\nAPP STATUS 0x0')
        call = request('tools/call', tool('grep Grüße src/main.rs'), 'a_1-B')
        answer = self.transmit(call, step=1)
        self.execute.assert_called_once_with('grep Grüße src/main.rs')
        self.assertEqual(answer, {'jsonrpc': '2.0', 'id': 'a_1-B',
                                  'result': {'isError': False, 'content': [
                                      {'type': 'text', 'text': 'exit 0\nGrüße\nLUMA MCP OPEN\nAPP STATUS 0x0'}]}})
        self.assertEqual(self.tools.executed, 1)
        with self.assertRaises(ValueError):
            self.tools.exchange(DATA + call.hex().encode(), self.uart)

    def test_reject_ambiguous_http(self):
        self.initialize()
        valid = request('tools/call', tool('pwd'))
        for packet in (
            valid.replace(HOST, b'Host: example.invalid'),
            valid.replace(HOST, HOST + b'\r\nhOsT: 127.0.0.1:8765'),
            valid.replace(HOST, HOST + b'\r\nOrigin: null'),
            valid.replace(HOST, HOST + b'\r\nTransfer-Encoding: chunked'),
            valid.replace(HOST, HOST + b'\r\ncontent-LENGTH: 0'),
            valid.replace(HOST, HOST + b'\r\n malformed'),
            valid.replace(b'application/json', b'text/plain'),
            valid.replace(b'Content-Length: ', b'Content-Length: -'),
            valid.replace(b'/mcp ', b'/other '),
            valid + request('ping'), valid + b' ',
        ):
            with self.subTest(packet=packet[:90]):
                self.assertIsNone(self.transmit(packet, 400))
        for method in (b'GET', b'DELETE'):
            self.transmit(method + b' /mcp HTTP/1.1\r\n' + HOST + b'\r\n\r\n', 405)
        self.execute.assert_not_called()

    def test_bad_json_rpc_and_duplicate_keys(self):
        self.initialize()
        body = request('tools/call', tool('pwd')).split(b'\r\n\r\n')[1]
        for bad in (
            b'\xff', b'[]', b'{"jsonrpc":"1.0","method":"ping"}',
            body.replace(b'"pwd"', b'"pwd","command":"ls"'),
            body.replace(b'"pwd"', b'"pwd","comm\\u0061nd":"ls"'),
            body.replace(b'"id": 1', b'"id": 1,"id":2'),
            body.replace(b'"method":', b'"method":"ping","method":'),
            b'[' * 1200 + b']' * 1200,
        ):
            self.transmit(http(bad), 400)
        for ident in (True, 1.5, 'a/b', '', 'A' * 129):
            self.transmit(request('tools/call', tool('pwd'), ident), 400)
        self.transmit(request('tools/call', ['pwd']), 400)
        self.transmit(request('tools/call', tool('pwd'), ident=None), 202)
        self.execute.assert_not_called()

    def test_bad_arguments_are_never_dispatched(self):
        bad = [{}, {'name': 'other', 'arguments': {'command': 'pwd'}},
               {'name': 'lsh', 'arguments': ['pwd']},
               {'name': 'lsh', 'arguments': {'command': 'pwd', 'cwd': '/tmp'}}]
        bad.extend(tool(value) for value in (None, 42, False, [], '', '  ', 'ls\ncat x',
                                             'pwd\r', 'ls\0', 'cat\tx', 'a\x1b', 'a\x9b',
                                             'x\u202e', 'x\u2028', 'x\u2029', 'x\ud800', 'ü' * 513))
        for idx, params in enumerate(bad):
            with self.subTest(case=idx):
                # Die Ablehnung darf nicht bloß auf ein verbrauchtes Budget zurückgehen.
                self.tools = mcp.Tools(self.execute)
                self.initialize()
                result = self.transmit(request('tools/call', params))['result']
                self.assertTrue(result['isError'])
                self.assertEqual(self.tools.executed, 0)
        self.execute.assert_not_called()

    def test_utf8_request_and_answer_limits(self):
        self.initialize()
        command = 'echo ' + 'ä' * 509 + 'x'
        self.assertEqual(len(command.encode()), 1024)
        self.execute.return_value = (0, 'x' * 8191 + 'ö' + 'y')
        data = self.transmit(request('tools/call', tool(command)))['result']
        self.assertEqual(data['content'][0]['text'], 'exit 0\n' + 'x' * 8191 + '\n[output truncated]')
        self.execute.assert_called_once_with(command)
        self.execute.return_value = (0, 'ä' * 4096)
        data = self.transmit(request('tools/call', tool('pwd'), 2))['result']
        self.assertEqual(data['content'][0]['text'], 'exit 0\n' + 'ä' * 4096)

    def test_header_body_and_total_limits(self):
        body = b'{"jsonrpc":"2.0","method":"ping","id":9}'
        self.assertEqual(self.transmit(http(body.ljust(32768)))['id'], 9)
        self.transmit(POST + b'Content-Length: 32769\r\n\r\n', 400)
        header = POST + f'Content-Length: {len(body)}\r\nX-Test: '.encode()
        self.assertEqual(self.transmit(header.ljust(8192, b'x') + b'\r\n\r\n' + body)['id'], 9)
        self.transmit(header.ljust(8193, b'x') + b'\r\n\r\n' + body, 400)
        header = POST + b'Content-Length: 32768\r\nX-Test: '
        self.assertEqual(self.transmit(header.ljust(8188, b'x') + b'\r\n\r\n' + body.ljust(32768))['id'], 9)
        packet = header.ljust(8192, b'x') + b'\r\n\r\n' + body.ljust(32768)
        for step in (2731, 2732, 4096):
            self.assertEqual(self.transmit(packet, step=step)['id'], 9)
        self.execute.assert_not_called()

    def test_failed_declined_and_exhausted(self):
        self.initialize()
        self.execute.side_effect = [(130, 'declined'), (2, 'error')] + [(0, 'ok')] * 9
        def attempt(command='pwd'):
            return self.transmit(request('tools/call', tool(command), self.tools.calls + 10))['result']

        for code in (130, 2):
            result = attempt()
            self.assertTrue(result['isError'])
            self.assertTrue(result['content'][0]['text'].startswith(f'exit {code}\n'))
        self.assertEqual(self.tools.executed, 1)
        self.assertTrue(attempt('')['isError'])
        for _ in range(9):
            self.assertFalse(attempt()['isError'])
        self.initialize()
        self.assertTrue(attempt()['isError'])
        self.assertEqual(self.execute.call_count, 11)
        self.assertEqual(self.tools.executed, 10)

    def test_duplicate_call(self):
        self.initialize()
        packet = request('tools/call', tool('append a.txt test'), 8)
        self.assertIn('result', self.transmit(packet))
        self.assertIn('error', self.transmit(packet))
        self.execute.assert_called_once_with('append a.txt test')

    def test_connection_budget(self):
        for _ in range(64):
            self.assertEqual(self.transmit(request('ping'))['result'], {})
        with self.assertRaises(ValueError):
            self.tools.exchange(OPEN, self.uart)
        self.execute.assert_not_called()

    def test_channel_and_hex_bounds(self):
        with self.assertRaises(ValueError):
            self.tools.exchange(DATA + b'00', self.uart)
        self.tools.exchange(OPEN, self.uart)
        for line in (b'LUMA MCP CLOSE', b'TTY 41', b'LUMA RESULT 0x0', DATA, DATA + b'f',
                     DATA + b'FF', DATA + b'gg', DATA + b'00 11', DATA + b'00' * 4097):
            with self.assertRaises(ValueError):
                self.tools.exchange(line, self.uart)
        self.assertEqual(self.uart.sent, [])
        self.execute.assert_not_called()

    def test_oversize_response_not_sent(self):
        self.tools.exchange(OPEN, self.uart)
        with patch.object(self.tools, 'feed', return_value=b'x' * 65537):
            with self.assertRaises(ValueError):
                self.tools.exchange(DATA + b'00', self.uart)
        self.assertEqual(self.uart.sent, [])

    def test_agent_exchange_routes_only_mcp_frames(self):
        self.initialize()
        packet = request('tools/call', tool('ls src'))
        wire = b'CODEX READY\r\n' + OPEN + b'\r\n'
        for piece in (packet[:-1], packet[-1:]):
            wire += DATA + piece.hex().encode() + b'\r\n'
        uart = UART(wire + b'APP STATUS 0x0\r\n')
        self.assertEqual(codex.exchange(uart, 'agent', None, None, tools=self.tools), 0)
        self.execute.assert_called_once_with('ls src')
        self.assertEqual(len(uart.sent), 2)
        self.assertEqual(uart.sent[0], struct.pack('<I', 0))
        self.assertTrue(uart.sent[1][4:].startswith(b'HTTP/1.1 200 OK\r\n'))

    def test_host_gate_only_after_agent_ready(self):
        ready = b'CODEX READY\r\n'
        for action, prefix, tools in (('agent', b'', self.tools), ('agent', ready, None),
                                      ('ask', ready, self.tools), ('edit', ready, self.tools),
                                      ('shell', ready, self.tools), ('start', ready, self.tools)):
            uart = UART(prefix + OPEN + b'\r\nAPP STATUS 0x0\r\n')
            with self.subTest(action=action), self.assertRaises(ValueError):
                codex.exchange(uart, action, None, None, tools=tools)
        self.assertEqual(self.tools.connections, 0)
        self.execute.assert_not_called()


if __name__ == '__main__':
    unittest.main()
