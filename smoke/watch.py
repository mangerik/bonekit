"""watch.py <log>: stands in for bonekit.com on ports 443 and 80 of this machine, which the hosts file names. It answers nobody and writes down who was asked for. Needs the rights of the system."""
import socket, sys, threading, time
def name_of(b):
    """The name in the first words of TLS, or the first line of plain HTTP."""
    if b[:1] != b'\x16': return b.split(b'\r\n')[0].decode('latin1')
    try:
        i = 43; i += 1 + b[i]; i += 2 + int.from_bytes(b[i:i + 2], 'big'); i += 1 + b[i]; end = i + 2 + int.from_bytes(b[i:i + 2], 'big'); i += 2
        while i < end:
            kind, n = int.from_bytes(b[i:i + 2], 'big'), int.from_bytes(b[i + 2:i + 4], 'big')
            if kind == 0: return b[i + 9:i + 4 + n].decode('latin1')
            i += 4 + n
    except IndexError: pass
    return 'no name'
def one(c, port):
    c.settimeout(5)
    try: b = c.recv(4096)
    except OSError: b = b''
    open(sys.argv[1], 'a').write(f'{time.time():.1f} {port} {name_of(b) if b else "silent"}\n'); c.close()
def listen(kind, host, port):
    s = socket.socket(kind, socket.SOCK_STREAM); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    if kind == socket.AF_INET6: s.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
    s.bind((host, port)); s.listen(50)
    while True: c, _ = s.accept(); threading.Thread(target=one, args=(c, port), daemon=True).start()
open(sys.argv[1], 'a').close()
for port in (443, 80):
    for kind, host in ((socket.AF_INET, '127.0.0.1'), (socket.AF_INET6, '::1')): threading.Thread(target=listen, args=(kind, host, port), daemon=True).start()
time.sleep(3600)
