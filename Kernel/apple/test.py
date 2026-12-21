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


def port_fixture():
    # Künstliche Busbereiche. Sie dienen nur dem Test der Übersetzung.
    def le(number):
        return struct.pack('<I',number)
    cells=bytearray(20*16)
    for i,where in ((16,0x10000),(18,0x20000),(19,0x30000)):
        struct.pack_into('<2Q',cells,i*16,where,0x4000)
    port={'name':b'pci-bridge0\0','compatible':b'apcie-bridge\0'}
    for key in ('apcie-config-tunables','pcie-rc-tunables','pcie-rc-gen3-shadow-tunables',
                'pcie-rc-gen4-shadow-tunables','pcie-rc-gen5-shadow-tunables'):
        port[key]=struct.pack('<IIQQ',4,4,0,0)
    data={
        'chosen':{'chip-id':le(0x6050),'board-id':le(6)},
        'io':{'name':b'arm-io\0','device_type':b't6050-io\0','compatible':b'arm-io,t6050\0',
              '#address-cells':le(2),'#size-cells':le(2),
              'ranges':struct.pack('<3Q',0,0x300000000,0x100000)},
        'host':{'name':b'apcie0\0','compatible':b'apcie,t6050\0','device_type':b'pci\0',
                'reg':bytes(cells),'interrupts':le(1523)},
        'port':port,
        'dart':{'name':b'dart-apcie0\0','device_type':b'dart\0','compatible':b'dart,t8110\0',
                'reg':struct.pack('<2Q',0x40000,0x4000)},
    }
    for key,stream,identifier in (('control',1,7),('beta',3,9)):
        data[key]={'name':b'centauri-'+key.encode()+b'\0','device_type':b'pcie-device\0',
                   'iommu-parent':le(identifier)}
        data['map-'+key]={'name':b'mapper-apcie0-'+key.encode()+b'\0',
                         'device_type':b'dart-mapper\0','compatible':b'iommu-mapper\0',
                         'AAPL,phandle':le(identifier),'reg':le(stream)}
    return data


def fixture(wlan=WLAN, mapper=MAPPER, *, profile=None, slide=0x400000, depth=30, case='valid', high=False):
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
    if case=='other-target':
        root['target-type']=b'K116a\0'
    if case=='other-platform':
        root['platform-name']=b't6040'+bytes(27)
    if case=='map':
        memory['BootArgs']=struct.pack('<QQ',args+0x4000,0x4000)
    if case=='range':
        chosen['dram-size']=struct.pack('<Q',0xffffffffffffffff)
    active = port_fixture() if profile is None else profile
    chosen.update(active['chosen'])
    endpoints = [node(active['control']), node(active['beta'])]
    mappers = [node(active['map-control']), node(active['map-beta'])]
    if wlan:
        endpoints.append(node(wlan))
    if mapper:
        mappers.append(node(mapper))
    devices = []
    if case=='deep':
        sub=node({'name':b'leaf\0'})
        for k in range(41):
            sub=node({'name':b'branch\0'},sub)
        devices.append(sub)
    if case=='duplicate-handle':
        mappers.append(node(mapper))
    if case=='duplicate-wlan':
        endpoints.append(node(wlan))
    devices.append(node(active['host'], node(active['port'], *endpoints)))
    devices.append(node(active['dart'], *mappers))
    children = [] if case=='no-wlan' else [node(active['io'],*devices)]
    adt=node(root,node(chosen,node(memory)),*children)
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


def air_fixture(*, width=2560, height=1664, pitch=10368, depth=30,
                case='valid', ram=16<<30, slide=0x800000, mtp=None, handover=None,
                system_data=None):
    """Synthetic J713 handoff with independent installed, usable and video ranges."""
    phys = HIGH + (32 << 20)
    image = phys + slide
    tree_pa = image - 0x80000
    firmware = image + (0x100000 if system_data is None else 0x2100000)
    args = firmware + 0x100000
    top = args + 0x4000
    usable_end = HIGH + ram - (32 << 20)
    fb = usable_end + (4 << 20)
    root = {'name': b'device-tree\0', 'model': b'Mac16,12\0',
            'target-type': b'J713\0', 'platform-name': b't8132'+bytes(27)}
    chosen = {'name': b'chosen\0', 'board-id': struct.pack('<I', 0x2c),
              'chip-id': struct.pack('<I', 0x8132), 'dram-base': struct.pack('<Q', HIGH),
              'dram-size': struct.pack('<Q', ram)}
    memory = {'name': b'memory-map\0', 'DeviceTree': struct.pack('<QQ', tree_pa, 0x4000),
              'TrustCache': struct.pack('<QQ', image-0x4000, 0x4000),
              'SEPFW': struct.pack('<QQ', firmware, 0x100000),
              'BootArgs': struct.pack('<QQ', args, 0x4000)}
    if system_data is not None:
        offset, end = system_data
        require(offset < end <= firmware-image, 'invalid test DATA range')
        memory['Kernel-DATA'] = struct.pack('<QQ', image+offset, end-offset)
    # Individually valid values must not authorize combinations from different boards.
    variants = {
        'model': (root, 'model', b'Mac16,13\0'),
        'target': (root, 'target-type', b'J715\0'),
        'platform': (root, 'platform-name', b't6050'+bytes(27)),
        'chip': (chosen, 'chip-id', struct.pack('<I', 0x6050)),
        'board': (chosen, 'board-id', struct.pack('<I', 6)),
        'range': (chosen, 'dram-size', struct.pack('<Q', ram-(64 << 20))),
        'tree-map': (memory, 'DeviceTree', struct.pack('<QQ', tree_pa+0x4000, 0x4000)),
    }
    if case in variants:
        props, name, value = variants[case]
        props[name] = value
    elif case == 'pro-root':
        root.update({'model': b'Mac17,10\0', 'target-type': b'K116c\0',
                     'platform-name': b't6050'+bytes(27)})
    elif case == 'pro-ids':
        chosen.update(port_fixture()['chosen'])
    elif case == 'video-4k':
        fb += 4096
    elif case == 'video-ram':
        fb = usable_end - 0x4000
    elif case == 'video-end':
        chosen['dram-size'] = struct.pack('<Q', ram-(16 << 20))
    io = node({'name': b'arm-io\0', 'device_type': b't8132-io\0'},
              node({'name': b'aic\0', 'compatible': b'aic,3\0'}),
              node({'name': b'dcp\0'}))
    if handover is not None:
        chosen['luma,mtp-rx-v1'] = handover
    adt = node(root, node(chosen, node(memory)), io if mtp is None else mtp)
    boot = bytearray(0x4000)
    struct.pack_into('<HH4x4Q6QI4xQI', boot, 0, 3, 2, VA, phys, usable_end-phys, top,
                     fb, 1, pitch, width, height, depth | (2 << 16), 0,
                     VA+tree_pa-phys, len(adt))
    struct.pack_into('<QQ', boot, 1136, 0, ram)
    changes = {'phys-4k': (16, phys+4096), 'top-4k': (32, top+4096),
               'pitch': (56, width*4-4), 'depth': (80, 16)}
    require(case in changes or case in variants or case in
            ('valid', 'pro-root', 'pro-ids', 'video-4k', 'video-ram', 'video-end'),
            f'Unknown Air fixture {case}')
    if case in changes:
        struct.pack_into('<Q', boot, *changes[case])
    return dict(base=image, tree_pa=tree_pa, high=True, air=True, phys=phys, ram=ram,
                args=args, boot=bytes(boot), tree=adt, fb=fb, pitch=pitch,
                width=width, height=height, depth=depth, x0=args)


def test_air_rejections():
    groups = {3: ['phys-4k', 'top-4k'],
              5: ['model', 'target', 'platform', 'chip', 'board', 'pro-root', 'pro-ids'],
              6: ['range', 'tree-map'],
              7: ['video-4k', 'video-ram', 'video-end', 'pitch', 'depth']}
    for code, cases in groups.items():
        for case in cases:
            result = run(air_fixture(case=case))
            require(result['code'] == code and not any(result['pixels'])
                    and not any(result['handoff']), f'{case} {result["status"]}')
    count = sum(map(len, groups.values()))
    print(f'APPLE AIR NEGATIVE PASS | {count} invalid handoffs | no framebuffer writes')
    return count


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


def run(f,cpu='max',el=2,seconds=0,*,dock=None,image_path=IMAGE,inspect=None):
    image=image_path.read_bytes()
    require(f['base'] + len(image) <= f['args'], 'image overlaps boot_args')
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
            for slot,where in enumerate((HIGH,HIGH+f.get('ram',128<<30)-(128<<20))):
                command.extend(['-object',f'memory-backend-ram,id=mem{slot},size=128M',
                                '-device',f'pc-dimm,memdev=mem{slot},addr={where:#x}'])
        def load(label,addr,data,first=False):
            (work/label).write_bytes(data)
            option=f'loader,file={label},addr={addr:#x},force-raw=on'
            command.extend(['-device',option+(',cpu-num=0' if first else '')])
        load('image',f['base'],image)
        load('arguments',f['args'],f['boot'])
        load('tree',f['tree_pa'],f['tree'])
        air = f.get('air', False)
        if dock is not None:
            require(air and f['high'], 'J713 test only')
            # Cover the two FIFO registers with sparse guest RAM. The test
            # fixture supplies words locally through QEMU's Unix socket.
            command[command.index('128M,maxmem=1152G,slots=2')]='14G,maxmem=1152G,slots=2'
            command.extend(['-gdb','unix:fixture.sock,server=on,wait=off'])
        frame_size = f['pitch']*f['height']
        if air:
            # Seed all bytes, including visible pixels. This also catches an
            # invalid handoff that incorrectly clears the screen to black.
            guard = b'\xa5' * 16384
            load('screen', f['fb']-len(guard), b'\xa5' * (frame_size+2*len(guard)))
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
            def framebuffer(rejected):
                if not air:
                    return dump(f['fb'], frame_size)
                data = dump(f['fb']-len(guard), frame_size+2*len(guard))
                require(len(data) == frame_size+2*len(guard) and data.startswith(guard)
                        and data.endswith(guard), 'framebuffer guard changed')
                if rejected:
                    require(data.count(b'\xa5') == len(data), 'rejected handoff modified framebuffer')
                    # Preserve the zero-on-rejection convention only after comparing every byte.
                    return bytes(frame_size)
                pixels = data[len(guard):-len(guard)]
                pitch, visible = f['pitch'], f['width']*4
                padding = b'\xa5' * (pitch-visible)
                for pos in range(0, frame_size, pitch):
                    require(pixels[pos+visible:pos+pitch] == padding, 'stride padding changed')
                return pixels
            require('QMP' in read(),'QMP greeting')
            qmp('qmp_capabilities')
            if dock is not None:
                dock(work, address, dump, framebuffer)
            qmp('cont')
            deadline=time.monotonic()+(15 if air else 4)
            while True:
                status=struct.unpack('<14Q',dump(address,112))
                if status[0]==0x414d554c:
                    break
                require(time.monotonic()<deadline,f'Timeout {status}')
                time.sleep(.005)
            qmp('stop')
            snapshots=[]
            if status[1]==0:
                stamp=0
                while True:
                    state=struct.unpack('<7Q',dump(address+160,56))
                    active,denied,count,elapsed,encoded,rate,wfxt=state
                    require(active==1 and denied==8 and count>stamp and rate>0, str(state))
                    hhmmss=f'{(elapsed//3600)%100:02}:{(elapsed//60)%60:02}:{elapsed%60:02}'
                    require(encoded.to_bytes(8,'little')==hhmmss.encode('ascii'),str(state))
                    trace=struct.unpack('<8Q',dump(address+512,64))
                    require(tuple(n>>26 for n in trace)==(36,36,36,32,21,7,36,36),str(trace))
                    for role in (1,2):
                        ctx=dump(address+512+role*512,304)
                        turn=(role<<48)+count
                        require(struct.unpack_from('<Q',ctx,19*8)[0]==turn and
                                struct.unpack_from('<Q',ctx,272)[0]==turn, 'EL0 register or TLS')
                    require(struct.unpack('<2Q',dump(address+2048+32,16))==(count,count), 'EL0 IPC')
                    pixels=framebuffer(False)
                    snapshots.append((elapsed,pixels))
                    if elapsed>=seconds and len(snapshots)>=seconds+1:
                        break
                    stamp=count
                    qmp('cont')
                    until=time.monotonic()+3
                    while struct.unpack('<Q',dump(address+176,8))[0]==stamp:
                        require(time.monotonic()<until,'No EL0 progress')
                        time.sleep(.025)
                    qmp('stop')
                pixels=snapshots[0][1]
            else:
                pixels=framebuffer(True)
            require(dump(f['args'],len(f['boot']))==f['boot'],'boot_args modified')
            require(dump(f['tree_pa'],len(f['tree']))==f['tree'],'ADT modified')
            require(dump(f['base'],offset)==image[:offset],'code or constants modified')
            if status[1]==0:
                log=dump(address+256,128).split(b'\0')[0]
                require(log==b'IPC PASS messages=1024 capacity=16 denied=1 revoked=1 fifo=1\r\n',
                        'IPC summary missing')
                require(dump(status[9],192)==bytes(192),'IPC channel not cleared')
            handoff=dump(address+3072,96)
            air_state=struct.unpack('<5Q',dump(address+216,40)) if air else None
            cpu_state=struct.unpack('<8Q',dump(address+384,64)) if air else None
            mtp_state=struct.unpack('<8Q',dump(address+448,64)) if air else None
            if inspect is not None:
                inspect(address, dump)
            qmp('quit')
            proc.wait(timeout=3)
            return dict(code=status[1],el=status[2],nodes=status[4],wlan=status[5],
                        status=status,pixels=pixels,snapshots=snapshots,handoff=handoff,air=air_state,
                        cpu=cpu_state,mtp=mtp_state)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            proc.stdout.close()
            proc.stdin.close()


def check(wlan_properties,mapper_properties,profile=None):
    r=run(fixture(wlan_properties,mapper_properties,profile=profile))
    require(r['code']==0,str(r['status']))
    if r['wlan'] == 3:
        platform, protocol, irq, records, *windows = struct.unpack_from('<8Q', r['handoff'])
        require((platform, protocol, irq)==(0x66050,27,1523) and records>0, 'N1 profile')
        require(r['handoff'][64:].split(b'\0')[0]==b'apple/centauri/k116c-ftab.bin','N1 identity')
        require(len(set(windows))==4 and min(windows)>0,'bus ranges')
    else:
        require(not any(r['handoff']), 'ambiguous N1 handoff')
    return r['wlan']


def reject_profile(f, label):
    r = run(f)
    require(r['code'] == 5 and not any(r['pixels']) and not any(r['handoff']),
            f'{label} {r["status"]}')


def invalid_ids():
    valid = port_fixture()['chosen']
    for key, cell in valid.items():
        yield 'missing '+key, {k:v for k,v in valid.items() if k != key}
        yield 'short '+key, {**valid, key:cell[:3]}
        yield 'long '+key, {**valid, key:cell+b'\0'}
        yield 'duplicate '+key, {**valid, key.encode():cell}
        other = 0x6040 if key == 'chip-id' else 7
        yield 'other '+key, {**valid, key:struct.pack('<I', other)}
    yield 'swapped', {'board-id':valid['chip-id'], 'chip-id':valid['board-id']}


def expected_frame(f, el, depth, seconds=0):
    """Unabhängige Rasterisierung der erwarteten Anzeige samt Zeilenfüllung."""
    import re
    import unicodedata
    root = Path(__file__).resolve().parents[1]
    def data(source):
        pairs = re.findall(r'(\d+) => (0x[0-9a-f]+|0)', (root/source).read_text('utf-8'))
        return {int(i): int(value, 0) for i, value in pairs}
    font = data('font.rs')
    han = {}
    for line in (root.parent/'Desktop/fonts/han.hex').read_text('ascii').splitlines():
        code, bitmap = line.split(':')
        han[int(code, 16)] = struct.unpack('>16H', bytes.fromhex(bitmap))
    mark = data('mark.rs')
    pitch = f['pitch']
    frame = bytearray(pitch * f['height'])
    def fill(x, y, width, height, rgb, scale=2):
        if depth == 30:
            r, g, b = rgb.to_bytes(3, 'big')
            rgb = r * 2**22 + g * 2**12 + b * 4
        line = rgb.to_bytes(4, 'little') * (scale * width)
        for scanline in range(82 + scale*y, 82 + scale*(y+height)):
            pos = scanline * pitch + (96 + scale*x)*4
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
    code = os.environ.get('LUMA_LANG', 'en')
    labels = json.loads((root / 'locales' / code / 'boot.json').read_text('utf-8'))
    def pad(value, width):
        for char in value:
            require(ord(char) in font or char in 'äéöü' or ord(char) in han,
                    f'{code}: missing boot glyph for {char!r}')
        used = sum(2 if ord(char) in han else 1 for char in value)
        require(used <= width, f'{code}: {value!r} takes {used} cells, expected at most {width}')
        return value + ' ' * (width-used)
    pad(labels['EARLY_START'], 43)
    lines = [(6, 2, labels['TITLE'], mint),
             (6, 16, labels['SIMULATED_CPU'], muted),
             (0, 44, labels['DEVICE_TREE'], light),
             (0, 61, pad(labels[f'START_EL{el}'], 12) + labels['MEMORY_PROTECTION'], light),
             (0, 78, pad(labels['MEMORY'], 6) + f'{mib:<8}' + pad(labels['MEMORY_UNIT'], 13)
              + '13     ' + labels['NODE_COUNT'], light),
             (0, 95, labels['IPC'], light),
             (0, 112, pad(labels['WIFI'], 6) + 'N1 CENTAURI-ALPHA / RADIO OFFLINE', muted),
             (0, 143, pad(labels['SERVICES'], 35)
              + f'{(seconds//3600)%100:02}:{seconds//60%60:02}:{seconds%60:02}', mint)]
    for start, row, line, color in lines:
        pad(line, 49-start)
        column = start
        for character in line:
            if ord(character) in han:
                for y, dots in enumerate(han[ord(character)]):
                    for x in range(16):
                        if dots & (0x8000 >> x):
                            fill(column*12+4+x, row*2+y, 1, 1, color, scale=1)
                column += 2
                continue
            base, *marks = unicodedata.normalize('NFD', character)
            shape = bytearray(font[ord(base)].to_bytes(7, 'big'))
            for accent in marks:
                shape[:2] = {'\u0308': (10, 0), '\u0301': (2, 4)}[accent]
            for y, dots in enumerate(shape):
                for x in range(5):
                    if dots & (16 >> x):
                        fill(column*6+x, row+y, 1, 1, color)
            column += 1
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


def capture_air(path, f, frame):
    """Preserve native resolution. XRGB2101010 uses the high eight bits per channel."""
    require(len(frame) == f['pitch']*f['height'] and f['depth'] in (30,32), 'Air framebuffer')
    if f['depth'] == 30:
        converted = bytearray(len(frame))
        for i, (word,) in enumerate(struct.iter_unpack('<I', frame)):
            converted[4*i] = (word >> 2) & 255
            converted[4*i+1] = (word >> 12) & 255
            converted[4*i+2] = (word >> 22) & 255
        frame = converted
    capture(Path(path), f, frame)


def main():
    for el, depth, high, slide, case in ((1, 30, False, 0x400000, 'valid'),
                                         (2, 30, False, 0x1ffc000, 'flag'),
                                         (2, 32, True, 0x800000, 'valid')):
        f = fixture(slide=slide, depth=depth, high=high, case=case)
        result = run(f, el=el, seconds=2 if high else 0)
        reference = (0, el, 0x20003, 13, 3, HIGH if high else BASE,
                     128 << (30 if high else 20), depth)
        state = result['status']
        require(state[1:9] == reference and state[10:12] == (16384, 1024), str(state))
        for seconds, frame in result['snapshots']:
            require(frame == expected_frame(f, el, depth, seconds), f'Framebuffer EL{el} / {depth}')
        if high:
            require(len(result['snapshots'])>=3,'missing multiple resumed EL0 cycles')
            print('APPLE EL0 PASS | EL2 to EL1 | 2 address spaces | 8 denials | IPC clock 0..2 s')
        print(f'APPLE ABI PASS | EL{el} | base={f["base"]:#x} | MMU=16K | guard=1 | '
              f'IPC=1024 | ADT={result["nodes"]} | WLAN=3 | RGB{depth} byte match')
        if depth == 32:
            capture(IMAGE.with_name('Start.png'), f, result['snapshots'][-1][1])
    for case in ('duplicate-wlan', 'duplicate-handle'):
        r = run(fixture(case=case))
        require(r['code'] == 0 and r['wlan'] == 4, case)
    print('APPLE WLAN PASS | ambiguous node and mapper rejected')
    r = run(fixture(case='no-wlan'))
    require(r['code'] == 0 and r['wlan'] == 0 and any(r['pixels']) and not any(r['handoff']),
            f'without WLAN {r["status"]}')
    rejected = 0
    for label, ids in invalid_ids():
        profile = port_fixture()
        profile['chosen'] = ids
        for case in ('valid', 'no-wlan'):
            reject_profile(fixture(profile=profile, case=case), f'{case} {label}')
            rejected += 1
    print(f'APPLE PROFILE PASS | {rejected} invalid board/chip pairs with and without WLAN')
    groups = {1: ['null'], 2: ['revision'], 3: ['base', 'size'], 4: ['virt', 'outside'],
              5: ['name', 'deep', 'length', 'length-bit24', 'count', 'tail', 'truncated',
                  'profile', 'profile-tail', 'duplicate', 'other-target', 'other-platform'],
              6: ['map', 'range'],
              7: ['stride', 'geometry', 'depth', 'overlap', 'no_video', 'video_ram', 'video_end']}
    for code, cases in groups.items():
        for case in cases:
            r = run(fixture(case=case))
            require(r['code'] == code and not any(r['pixels']), f'{case} {r["status"]}')
    for cpu in ('cortex-a53', 'cortex-a72'):
        r = run(fixture(), cpu=cpu)
        require(r['code'] == 9 and not any(r['pixels']), f'{cpu} missing 16K/42-bit support')
    print(f'APPLE NEGATIVE PASS | {rejected + sum(map(len, groups.values()))} invalid handoffs '
          '| 2 incompatible CPUs | no framebuffer writes')


if __name__ == '__main__':
    main()
