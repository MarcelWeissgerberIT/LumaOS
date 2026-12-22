"""Ein einzelnes lsh-Werkzeug für die Original-CLI über einen virtuellen Stream.

Kein Listener auf dem Entwicklungsrechner. Der Gast sendet nur serielle
Blöcke. Der Parser akzeptiert eine Anfrage pro Verbindung, ohne Pipelining.
https://modelcontextprotocol.io/specification/2025-06-18/basic/transports
"""
import json
import re
import struct
import unicodedata

from codex_results import unique_pairs


TOOL = {
    'name': 'lsh',
    'description': (
        'Run one command in the isolated LumaOS project shell. Use only these commands: '
        'pwd, ls [DIR], find [DIR], cat PATH [PAGE], grep WORD [PATH], '
        'git status --short, git branch, git diff [PATH], git ls-files, git log --oneline, '
        'git rev-parse HEAD, echo TEXT, write PATH TEXT, append PATH TEXT. '
        'Responses truncate at 8192 UTF-8 bytes. For longer files use cat PATH 2 through cat PATH 9. '
        'Paths are relative. write replaces the whole file with one line. append adds text and a newline. '
        'No chaining, substitution, redirection or external programs. '
        'Only the user can apply changes after the session.'),
    'inputSchema': {'type': 'object', 'properties': {'command': {'type': 'string', 'maxLength': 1024}},
                    'required': ['command'], 'additionalProperties': False},
}
VERSIONS = ('2025-11-25', '2025-06-18', '2025-03-26')
MAX_CALLS = 12


def command_bytes(command):
    if (not isinstance(command, str) or not command.strip()
            or any(unicodedata.category(c) in ('Cc', 'Cf', 'Zp', 'Zl', 'Cs') for c in command)
            or len(command.encode('utf-8')) > 1024):
        raise ValueError('Nur eine Befehlszeile mit höchstens 1024 UTF-8-Bytes ist erlaubt.')
    return command.encode('utf-8')


def response(code, value=None):
    text = {200: 'OK', 202: 'Accepted', 400: 'Bad Request', 405: 'Method Not Allowed'}[code]
    body = b'' if value is None else json.dumps(value, ensure_ascii=False).encode('utf-8')
    return (f'HTTP/1.1 {code} {text}\r\nConnection: close\r\nContent-Type: application/json\r\n'
            f'Content-Length: {len(body)}\r\n\r\n').encode('ascii') + body


def unpack(data):
    header, sep, body = data.partition(b'\r\n\r\n')
    if not sep and len(header) > 8192 and b'\r\n\r\n'.startswith(header[8192:]):
        return None
    if len(header) > 8192:
        raise ValueError()
    if not sep:
        return None
    lines = header.decode('ascii').split('\r\n')
    fields = {}
    for line in lines[1:]:
        key, colon, val = line.partition(':')
        key = key.lower()
        if not colon or not re.fullmatch('[a-z0-9-]+', key) or key in fields:
            raise ValueError()
        fields[key] = val.strip()
    if (fields.get('host') != '127.0.0.1:8765' or 'origin' in fields
            or 'transfer-encoding' in fields):
        raise ValueError()
    if lines[0] in ('GET /mcp HTTP/1.1', 'DELETE /mcp HTTP/1.1'):
        return False
    size = fields.get('content-length', '')
    if (lines[0] != 'POST /mcp HTTP/1.1' or not re.fullmatch('[0-9]{1,5}', size)
            or int(size) > 32768 or len(body) > int(size)
            or fields.get('content-type', '').partition(';')[0].strip().lower() != 'application/json'):
        raise ValueError()
    if len(body) < int(size):
        return None
    obj = json.loads(body.decode('utf-8'), object_pairs_hook=unique_pairs)
    if not isinstance(obj, dict) or obj.get('jsonrpc') != '2.0' or not isinstance(obj.get('method'), str):
        raise ValueError()
    return obj


class Tools:
    def __init__(self, executor):
        self.executor = executor
        self.pending = None
        self.initialized = False
        self.ready = False
        self.used_ids = set()
        self.calls = 0
        self.connections = 0
        self.executed = 0

    def exchange(self, line, uart):
        if line == b'LUMA MCP OPEN' and self.connections < 64:
            self.connections += 1
            self.pending = bytearray()
            return
        if self.pending is None or not re.fullmatch(rb'LUMA MCP DATA (?:[0-9a-f]{2}){1,4096}', line):
            raise ValueError('Ungültiger lokaler Werkzeugkanal.')
        answer = self.feed(bytes.fromhex(line[14:].decode('ascii')))
        if len(answer) > 65536:
            raise ValueError('Werkzeugantwort zu groß.')
        uart.send(struct.pack('<I', len(answer)) + answer)

    def feed(self, chunk):
        self.pending.extend(chunk)
        try:
            if len(self.pending) > 8192 + 4 + 32768:
                raise ValueError()
            obj = unpack(bytes(self.pending))
        except (ValueError, RecursionError):
            self.pending = None
            return response(400)
        if obj is None:
            return b''
        self.pending = None
        if obj is False:
            return response(405)
        return self.rpc(obj)

    def rpc(self, obj):
        method = obj['method']
        params = obj.get('params', {})
        if not isinstance(params, dict):
            return response(400)
        if 'id' not in obj:
            if method == 'notifications/initialized' and self.initialized:
                self.ready = True
            return response(202)
        ident = obj['id']
        if type(ident) is not int and not (isinstance(ident, str) and re.fullmatch('[A-Za-z0-9_-]{1,128}', ident)):
            return response(400)
        envelope = {'id': ident, 'jsonrpc': '2.0'}
        if method == 'initialize':
            version = params.get('protocolVersion')
            result = {'protocolVersion': version if version in VERSIONS else VERSIONS[0],
                      'capabilities': {'tools': {'listChanged': False}},
                      'serverInfo': {'name': 'luma', 'version': '0.10.12'}}
            self.initialized = True
            self.ready = False
        elif method == 'ping':
            result = {}
        elif method == 'tools/list' and self.ready:
            result = {'tools': [TOOL]}
        elif method == 'tools/call' and self.ready:
            if ident in self.used_ids:
                return response(200, dict(envelope, error={'code': -32600, 'message': 'Duplicate tool request'}))
            self.used_ids.add(ident)
            result = self.call(params)
        else:
            return response(200, dict(envelope, error={'code': -32601, 'message': 'Unsupported method'}))
        return response(200, dict(envelope, result=result))

    def call(self, params):
        self.calls += 1
        args = params.get('arguments')
        valid = (self.calls <= MAX_CALLS and params.get('name') == 'lsh'
                 and isinstance(args, dict) and set(args) == {'command'})
        if valid:
            try:
                command_bytes(args['command'])
            except ValueError:
                valid = False
        if not valid:
            status, text = 2, 'Invalid command, unknown tool or command budget exhausted.'
        else:
            status, text = self.executor(args['command'])
            if status != 130:
                self.executed += 1
        if len(text.encode('utf-8')) > 8192:
            text = text.encode('utf-8')[:8192].decode('utf-8', 'ignore') + '\n[output truncated]'
        return {'isError': status != 0, 'content': [{'type': 'text', 'text': f'exit {status}\n{text}'}]}
