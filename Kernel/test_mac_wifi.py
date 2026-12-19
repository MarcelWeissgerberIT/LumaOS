"""Simulierte Routen. Auf jedem Entwicklungsrechner ohne Netzwerk ausführbar."""
import contextlib
import io
import unittest
from unittest.mock import patch

import launch


def simulated(**replies):
    def answer(call, **kwargs):
        if kwargs['stderr'] != launch.subprocess.DEVNULL:
            raise AssertionError('Rohdaten können im Protokoll landen')
        if call[0] == '/usr/sbin/networksetup':
            return b'Hardware Port: Wi-Fi\nDevice: en42\nEthernet Address: private\n'
        if call[0] == '/sbin/route':
            return b'interface: ' + replies.get(call[-1], b'en42') + b'\n'
        if call == ('/sbin/ifconfig', 'en42'):
            return (b'en42: flags=8023<' + replies.get('flags', b'UP,RUNNING') + b'>\n'
                    + replies.get('ip', b'    inet 192.0.2.1 netmask 0xffffff00\n')
                    + b'    status: ' + replies.get('state', b'active') + b'\n')
        raise AssertionError('Unerwartetes Kommando')

    with patch('subprocess.check_output', side_effect=answer), patch('sys.platform', 'darwin'):
        return launch.mac_wifi()


class MacWifi(unittest.TestCase):
    def test_routes(self):
        with contextlib.redirect_stdout(io.StringIO()) as log:
            self.assertEqual(simulated(), launch.boot.flag(0xc300d030, 1))
        self.assertNotIn('private', log.getvalue())
        for case in [{'default': b'en8'}, {'default': b'utun1'}, {'1.1.1.1': b'utun1'},
                     {'208.67.222.222': b'utun1'}, {'default': b'en42\ninterface: en42'},
                     {'state': b'inactive'}, {'flags': b'UP'}, {'ip': b''}]:
            with self.subTest(case=case), self.assertRaises(ValueError):
                simulated(**case)

    def test_host_errors(self):
        with patch('sys.platform', 'linux'), self.assertRaises(ValueError):
            launch.mac_wifi()
        with patch('sys.platform', 'darwin'), patch('subprocess.check_output', side_effect=OSError('private')):
            with self.assertRaises(ValueError) as error:
                launch.mac_wifi()
            self.assertNotIn('private', str(error.exception))

    def test_opt_in(self):
        parser = launch.options()
        self.assertFalse(parser.parse_args([]).mac_wifi)
        self.assertTrue(parser.parse_args(['--mac-wifi']).mac_wifi)
        for other in (['--network'], ['--wifi-serial', '/dev/null']):
            with self.assertRaises(SystemExit) as exc, contextlib.redirect_stderr(io.StringIO()):
                parser.parse_args(['--mac-wifi'] + other)
            self.assertEqual(exc.exception.code, 2)
        for other in (['--import-file', 'empty'], ['--tls-host', 'example.com']):
            with self.assertRaises(ValueError), patch('launch.volume', side_effect=AssertionError):
                launch.start(parser.parse_args(['--mac-wifi'] + other))


if __name__ == '__main__':
    unittest.main()
