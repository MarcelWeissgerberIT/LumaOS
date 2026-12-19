"""Simulierte Firmware-Übergabe. Nur flüchtiger Gast-RAM, keine Laufwerke."""
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import time

IMAGE=Path(__file__).resolve().parents[1]/'build/apple/LumaOS.macho'
BASE=0x40000000
RAM=128<<20
VA=0xfffffe0000000000
HIGH=1<<40
WLAN={'name':b'centauri-alpha\0','device_type':b'pcie-device\0','built-in':b'',
      'network-interface-unit-en':bytes(4),'iommu-parent':struct.pack('<I',8)}
MAPPER={'name':b'mapper-apcie0-alpha\0','device_type':b'dart-mapper\0',
        'compatible':b'iommu-mapper\0','AAPL,phandle':struct.pack('<I',8),'reg':struct.pack('<I',2)}


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def node(props, *children):
    payload = bytearray(struct.pack('<II',len(props),len(children)))
    for key,value in props.items():
        name=key.encode('ascii') if isinstance(key,str) else key
        require(0 < len(name) < 32, 'invalid test key')
        payload.extend(struct.pack('<32sI',name,len(value)) + value + bytes(-len(value)%4))
    return bytes(payload) + b''.join(children)


def fixture(wlan=WLAN, mapper=MAPPER, *, slide=0x400000, depth=30, case='valid', high=False):
    base=HIGH if high else BASE
    ram=(128<<30) if high else RAM
    tree_pa=base+0x100000
    args=base+slide+0x200000
    top=args+0x4000
    fb=base+ram-0x1800000
    width,height,pitch=800,480,3328
    root={'name':b'device-tree\0','model':b'Mac17,10\0','target-type':b'K116c\0',
          'platform-name':b't6050'+bytes(27)}
    if case=='profile-tail':
        root['model']+=b'wrong'
    if case=='duplicate':
        root[b'model']=b'Mac17,10\0'
    chosen={'name':b'chosen\0','dram-base':struct.pack('<Q',base),'dram-size':struct.pack('<Q',ram)}
    memory={'name':b'memory-map\0','DeviceTree':struct.pack('<QQ',tree_pa,0x4000),
            'BootArgs':struct.pack('<QQ',args,0x4000)}
    if case=='profile':
        root['model']=b'Mac17,11\0'
    if case=='map':
        memory['BootArgs']=struct.pack('<QQ',args+0x4000,0x4000)
    if case=='range':
        chosen['dram-size']=struct.pack('<Q',0xffffffffffffffff)
    devices=[node(p) for p in (wlan,mapper) if p]
    if case=='deep':
        sub=node({'name':b'leaf\0'})
        for k in range(41):
            sub=node({'name':b'branch\0'},sub)
        devices.append(sub)
    if case=='duplicate-handle':
        devices.append(node(mapper))
    if case=='duplicate-wlan':
        devices.append(node(wlan))
    adt=node(root,node(chosen,node(memory)),node({'name':b'arm-io\0'},*devices))
    if case=='count':
        adt=struct.pack('<I',0xffffffff)+adt[4:]
    if case=='truncated':
        adt=adt[:-1]
    if case=='length':
        adt=adt[:40]+struct.pack('<I',0xffffff)+adt[44:]
    if case=='length-bit24':
        adt=adt[:40]+struct.pack('<I',0x100000c)+adt[44:]
    if case=='flag':
        adt=adt[:40]+struct.pack('<I',0x8000000c)+adt[44:]
    if case=='tail':
        adt+=b'bad!'
    if case=='name':
        adt=adt[:8]+b'Q'*32+adt[40:]
    boot=bytearray(0x4000)
    struct.pack_into('<HH4x4Q6QI4xQI',boot,0,3,2,VA,base,ram-0x2000000,top,
                     fb,1,pitch,width,height,depth|(2<<16),0,VA+tree_pa-base,len(adt))
    struct.pack_into('<QQ',boot,1136,0,ram)
    changes={'revision':(0,0xffff),'base':(16,base+0x2000000),'size':(24,0xffffffffffffffff),
             'virt':(96,VA-4),'outside':(96,VA+ram),'overlap':(40,base+slide),
             'stride':(56,width*4-4),'geometry':(72,0xffffffffffffffff),'depth':(80,16),
             'no_video':(40,0),'video_ram':(40,base+0x2000000),'video_end':(40,base+ram-0x4000)}
    if case in changes:
        at,value=changes[case]
        struct.pack_into('<Q',boot,at,value)
    return dict(base=base+slide,tree_pa=tree_pa,high=high,args=args,boot=bytes(boot),tree=adt,fb=fb,pitch=pitch,
                width=width,height=height,x0=0 if case=='null' else args)


def parse(blob):
    m,cpu,sub,kind,count,size,flags,_=struct.unpack_from('<8I',blob)
    require((m,cpu,sub,kind,count,size,flags)==(0xfeedfacf,0x100000c,2,12,5,576,4),'Mach-O header')
    at=32
    segments=[]
    entry=None
    for _ in range(count):
        cmd,span=struct.unpack_from('<II',blob,at)
        if cmd==5 and span==288:
            require(struct.unpack_from('<II',blob,at+8)==(6,68),'ARM64 thread state')
            entry=struct.unpack_from('<Q',blob,at+272)[0]
        elif cmd==0x19 and span==72:
            s=struct.unpack_from('<16s4Q4I',blob,at+8)
            segments.append(s)
        else:
            raise RuntimeError('load command')
        at+=span
    cursor=0
    start=segments[0][1]
    require(len(segments)==4 and entry==start+0x4040,'entry')
    for s,perms in zip(segments,(1,5,1,3)):
        name,vm,total,pos,n,maximum,initial,sects,flags=s
        require(total==n and vm==start+cursor and pos==cursor and n%16384==0
                and maximum==initial==perms and not (sects or flags),'segment mapping')
        cursor+=n
    require(len(blob)==cursor,'image length')
    return entry-start,segments[-1][3]


def startup(args,entry):
    # Nur der Test setzt x0 und springt an den durch LC_UNIXTHREAD benannten PC.
    return struct.pack('<IIIIQQ',0x58000080,0x580000a1,0xd61f0020,0xd503201f,args,entry)


def run(f,cpu='max',el=2):
    image=IMAGE.read_bytes()
    pc,offset=parse(image)
    address=f['base']+offset
    with tempfile.TemporaryDirectory(prefix='luma-apple-') as name:
        work=Path(name)
        command=[os.environ.get('QEMU') or 'qemu-system-aarch64','-machine',
                 'virt,gic-version=3,virtualization='+('on' if el==2 else 'off'),
                 '-cpu',cpu,'-smp','1','-m','128','-accel','tcg','-nodefaults',
                 '-display','none','-nic','none','-monitor','none','-qmp','stdio','-S']
        if f['high']:
            # QEMU stellt ACPI-GED auf virt bei vorhandener Flash-Datei
            # bereit. Die vier Nullbytes werden nie als Programm betreten.
            (work/'empty').write_bytes(bytes(4))
            command[command.index('128')]='128M,maxmem=1152G,slots=2'
            command.extend(['-bios','empty'])
            for slot,where in enumerate((HIGH,HIGH+(128<<30)-(128<<20))):
                command.extend(['-object',f'memory-backend-ram,id=mem{slot},size=128M',
                                '-device',f'pc-dimm,memdev=mem{slot},addr={where:#x}'])
        def load(label,addr,data,first=False):
            (work/label).write_bytes(data)
            option=f'loader,file={label},addr={addr:#x},force-raw=on'
            command.extend(['-device',option+(',cpu-num=0' if first else '')])
        load('image',f['base'],image)
        load('arguments',f['args'],f['boot'])
        load('tree',f['tree_pa'],f['tree'])
        load('handoff',BASE+0x200000,startup(f['x0'],f['base']+pc),True)
        proc=subprocess.Popen(command,cwd=work,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
        try:
            def read():
                line=proc.stdout.readline()
                require(line,'QEMU ended')
                return json.loads(line)
            def qmp(op,**kwargs):
                proc.stdin.write(json.dumps({'execute':op,'arguments':kwargs}).encode()+b'\n')
                proc.stdin.flush()
                while True:
                    r=read()
                    if 'event' not in r:
                        require('return' in r,str(r))
                        return r['return']
            def dump(addr,n):
                qmp('pmemsave',val=addr,size=n,filename='dump')
                return (work/'dump').read_bytes()
            require('QMP' in read(),'QMP greeting')
            qmp('qmp_capabilities')
            qmp('cont')
            deadline=time.monotonic()+4
            while True:
                status=struct.unpack('<14Q',dump(address,112))
                if status[0]==0x414d554c:
                    break
                require(time.monotonic()<deadline,f'Timeout {status}')
                time.sleep(.005)
            qmp('stop')
            pixels=dump(f['fb'],f['pitch']*f['height'])
            require(dump(f['args'],len(f['boot']))==f['boot'],'boot_args modified')
            require(dump(f['tree_pa'],len(f['tree']))==f['tree'],'ADT modified')
            require(dump(f['base'],offset)==image[:offset],'code or constants modified')
            if status[1]==0:
                log=dump(address+256,128).split(b'\0')[0]
                require(log==b'IPC PASS messages=1024 capacity=16 denied=1 revoked=1 fifo=1\r\n',
                        'IPC summary missing')
                require(dump(status[9],192)==bytes(192),'IPC channel not cleared')
            qmp('quit')
            proc.wait(timeout=3)
            return dict(code=status[1],el=status[2],nodes=status[4],wlan=status[5],
                        status=status,pixels=pixels)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            proc.stdout.close()
            proc.stdin.close()


def check(wlan_properties,mapper_properties):
    r=run(fixture(wlan_properties,mapper_properties))
    require(r['code']==0,str(r['status']))
    return r['wlan']


def expected_frame(f, el, depth):
    """Unabhängige Rasterisierung der erwarteten Anzeige samt Zeilenfüllung."""
    import re
    root = Path(__file__).resolve().parents[1]
    def data(source):
        pairs = re.findall(r'(\d+) => (0x[0-9a-f]+|0)', (root/source).read_text('utf-8'))
        return {int(i): int(value, 0) for i, value in pairs}
    font = data('font.rs')
    mark = data('mark.rs')
    pitch = f['pitch']
    frame = bytearray(pitch * f['height'])
    def fill(x, y, width, height, rgb):
        if depth == 30:
            r, g, b = rgb.to_bytes(3, 'big')
            rgb = r * 2**22 + g * 2**12 + b * 4
        line = rgb.to_bytes(4, 'little') * (2 * width)
        for scanline in range(82 + 2*y, 82 + 2*(y+height)):
            pos = scanline * pitch + (96 + 2*x)*4
            frame[pos:pos+len(line)] = line
    light, mint, muted = 0xf3f7f6, 0x7de2bb, 0xb3c6c8
    fill(-6, -6, 316, 170, 0x10232b)
    fill(0, 32, 304, 1, 0x36545b)
    fill(0, 32, 55, 1, mint)
    for y in range(24):
        for x in range(24):
            row = mark.get(3*y + x//8, 0).to_bytes(8, 'little')
            a = row[x % 8]
            color = bytes(round(c + (255-c)*a/255) for c in (16, 35, 43))
            fill(x, y, 1, 1, int.from_bytes(color, 'big'))
    mib = 131072 if f['high'] else 128
    lines = [(6, 2, 'LumaOS 0.8   /   Apple Silicon ABI', mint),
             (6, 16, 'Test ohne Apple-CPU', muted),
             (0, 44, 'ADT   Mac17,10    K116c    t6050', light),
             (0, 61, f'EL{el}   MMU 16 KiB    Stackschutz aktiv', light),
             (0, 78, f'RAM   {mib:<8}MiB     ADT  6      Knoten', light),
             (0, 95, 'IPC   1024 Nachrichten    FIFO OK', light),
             (0, 112, 'WLAN  N1 CENTAURI-ALPHA / RADIO OFFLINE', muted),
             (0, 143, 'Selbsttest beendet   /   CPU im Wartemodus', mint)]
    for start, row, line, color in lines:
        for index, character in enumerate(line):
            shape = font[ord(character)].to_bytes(7, 'big')
            for y, dots in enumerate(shape):
                for x in range(5):
                    if dots & (16 >> x):
                        fill((index + start)*6+x, row+y, 1, 1, color)
    return bytes(frame)


def capture(path, f, frame):
    """Unskalierter Mitschnitt des XRGB8888-Framebufferinhalts als RGB-PNG."""
    import zlib
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag+data))
    width, height = f['width'], f['height']
    pixels = bytearray()
    for y in range(height):
        row = frame[y*f['pitch']:y*f['pitch']+width*4]
        rgb = bytearray(width*3)
        rgb[0::3], rgb[1::3], rgb[2::3] = row[2::4], row[1::4], row[0::4]
        pixels.append(0)
        pixels.extend(rgb)
    header = struct.pack('>2I5B', width, height, 8, 2, 0, 0, 0)
    png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header)
    png += chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b'')
    path.write_bytes(png)


def main():
    for el, depth, high, slide, case in ((1, 30, False, 0x400000, 'valid'),
                                         (2, 30, False, 0x1ffc000, 'flag'),
                                         (2, 32, True, 0x800000, 'valid')):
        f = fixture(slide=slide, depth=depth, high=high, case=case)
        result = run(f, el=el)
        reference = (0, el, 0x20003, 6, 3, HIGH if high else BASE,
                     128 << (30 if high else 20), depth)
        state = result['status']
        require(state[1:9] == reference and state[10:12] == (16384, 1024), str(state))
        require(result['pixels'] == expected_frame(f, el, depth), f'Framebuffer EL{el} / {depth}')
        print(f'APPLE ABI PASS | EL{el} | base={f["base"]:#x} | MMU=16K | guard=1 | '
              f'IPC=1024 | ADT={result["nodes"]} | WLAN=3 | RGB{depth} byte match')
        if depth == 32:
            capture(IMAGE.with_name('Start.png'), f, result['pixels'])
    for case in ('duplicate-wlan', 'duplicate-handle'):
        r = run(fixture(case=case))
        require(r['code'] == 0 and r['wlan'] == 4, case)
    print('APPLE WLAN PASS | ambiguous node and mapper rejected')
    groups = {1: ['null'], 2: ['revision'], 3: ['base', 'size'], 4: ['virt', 'outside'],
              5: ['name', 'deep', 'length', 'length-bit24', 'count', 'tail', 'truncated',
                  'profile', 'profile-tail', 'duplicate'],
              6: ['map', 'range'],
              7: ['stride', 'geometry', 'depth', 'overlap', 'no_video', 'video_ram', 'video_end']}
    for code, cases in groups.items():
        for case in cases:
            r = run(fixture(case=case))
            require(r['code'] == code and not any(r['pixels']), f'{case} {r["status"]}')
    for cpu in ('cortex-a53', 'cortex-a72'):
        r = run(fixture(), cpu=cpu)
        require(r['code'] == 9 and not any(r['pixels']), f'{cpu} missing 16K/42-bit support')
    print(f'APPLE NEGATIVE PASS | {sum(map(len, groups.values()))} invalid handoffs '
          '| 2 incompatible CPUs | no framebuffer writes')


if __name__ == '__main__':
    main()
