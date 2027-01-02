# The editor must not need any part of Media Foundation to start.
import re, sys
data = open(sys.argv[1], 'rb').read()
import struct
pe = struct.unpack_from('<I', data, 0x3C)[0]; n, opt = struct.unpack_from('<H', data, pe + 6)[0], struct.unpack_from('<H', data, pe + 20)[0]
rva = struct.unpack_from('<I', data, pe + 24 + 112 + 8)[0]
secs = [struct.unpack_from('<IIII', data, pe + 24 + opt + 40 * i + 8) for i in range(n)]
off = lambda r: next(r - v + p for s, v, z, p in secs if v <= r < v + max(s, z))
at, names = off(rva), []
while (name := struct.unpack_from('<I', data, at + 12)[0]): o = off(name); names.append(data[o:data.index(b'\0', o)].decode()); at += 20
print('IMPORTS', ' '.join(names)); assert not [x for x in names if re.match('mf', x, re.I)]
