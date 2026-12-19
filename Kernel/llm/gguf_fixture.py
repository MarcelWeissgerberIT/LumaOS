"""Kleine synthetische GGUF-Datei mit unabhängiger Python-Referenz, ohne Fremdgewichte."""
import math
import random
from struct import pack, unpack


VOCAB = ['<unk>', '<s>', '</s>', '▁', 'H', 'i', '▁H', '▁Hi',
         '▁rot', '▁blau', '▁gruen', '▁gelb', '▁hell', '▁dunkel', '▁weiss', '▁grau']
D, HEADS, GROUPS, LAYERS, CONTEXT = 256, 8, 2, 2, 32
W = D // HEADS
KV = W * GROUPS


def string(text):
    raw = text.encode('utf8')
    return pack('<Q', len(raw)) + raw


def parameters():
    params = [('general.architecture', 8, string('llama')),
              ('tokenizer.ggml.model', 8, string('llama')),
              ('llama.attention.layer_norm_rms_epsilon', 6, pack('<f', 1e-5)),
              ('llama.rope.freq_base', 6, pack('<f', 10000))]
    for key, value in [('general.alignment', 32), ('llama.context_length', CONTEXT),
                       ('llama.embedding_length', D), ('llama.feed_forward_length', D),
                       ('llama.attention.head_count', HEADS),
                       ('llama.attention.head_count_kv', GROUPS),
                       ('llama.rope.dimension_count', W), ('llama.block_count', LAYERS),
                       ('tokenizer.ggml.bos_token_id', 1), ('tokenizer.ggml.eos_token_id', 2)]:
        params.append((key, 4, pack('<I', value)))
    for key, typ, values in [
        ('tokens', 8, [string(t) for t in VOCAB]),
        ('scores', 6, [pack('<f', -i) for i in range(len(VOCAB))]),
        ('token_type', 5, [pack('<i', t) for t in [2,3,3] + [1]*(len(VOCAB)-3)])]:
        params.append(('tokenizer.ggml.' + key, 9, pack('<IQ', typ, len(VOCAB)) + b''.join(values)))
    return params


def row(rng, ty, zero):
    # Die Referenz verwendet die erzeugten Werte direkt vor dem Packen.
    if ty in (0, 1):
        fmt = f'<{D}' + ('f' if ty == 0 else 'e')
        raw = pack(fmt, *(0 if zero else rng.uniform(-0.09, 0.09) for _ in range(D)))
        return raw, unpack(fmt, raw)
    if ty in (2, 8):
        raw, values = bytearray(), []
        for _ in range(D//32):
            q = [rng.randrange(-7, 8) if ty == 2 else rng.randrange(-127, 128)
                 for _ in range(32)]
            factor = 1/64 if ty == 2 else 1/1024
            raw.extend(pack('<e', factor))
            if ty == 2:
                raw.extend((a+8) | ((b+8) << 4) for a,b in zip(q, q[16:]))
            else:
                raw.extend(pack('<32b', *q))
            values.extend(factor * a for a in q)
        return raw, values
    if ty in (12, 13):
        d = 1/4096 if ty == 12 else 1/8192
        factors = [rng.randrange(16, 49) for _ in range(8)]
        bias = [rng.randrange(16, 49) for _ in range(8)]
        scales = bytearray(12)
        for i in range(4):
            scales[i] = factors[i] | ((factors[i+4] >> 4) << 6)
            scales[4+i] = bias[i] | ((bias[i+4] >> 4) << 6)
            scales[8+i] = (factors[i+4] & 15) | ((bias[i+4] & 15) << 4)
        q = [rng.randrange(16 if ty == 12 else 32) for _ in range(256)]
        high = bytearray(32 if ty == 13 else 0)
        low = bytearray(128)
        values = []
        for i, quant in enumerate(q):
            group, slot = divmod(i, 32)
            if high:
                high[slot] |= (quant >> 4) << group
            low[32*(group//2)+slot] |= (quant & 15) << (4*(group%2))
            values.append(d * factors[group] * quant - bias[group]/512)
        return pack('<ee', d, 1/512) + scales + high + low, values
    assert ty == 14
    q = [rng.randrange(-32, 32) for _ in range(256)]
    scales = [rng.randrange(-12, 13) for _ in range(16)]
    low, high = bytearray(128), bytearray(64)
    for i, quant in enumerate(q):
        block, j = divmod(i, 128)
        low[64*block + j%64] |= ((quant+32) & 15) << (4*(j//64))
        high[32*block + j%32] |= ((quant+32) >> 4) << (2*(j//32))
    factor = 0 if zero else 1/2048
    return (low + high + pack('<16be', *scales, factor),
            [factor * scales[i//16] * a for i,a in enumerate(q)])


def fixture():
    rng = random.Random(4242)
    tensors = [('token_embd', 1, len(VOCAB)), ('output_norm', 0, 0), ('output', 14, len(VOCAB))]
    for i in range(LAYERS):
        for label, ty, rows in [('attn_norm', 0, 0), ('attn_q', 2, D), ('attn_k', 1, KV),
                                ('attn_v', 8, KV), ('attn_output', 12, D), ('ffn_norm', 0, 0),
                                ('ffn_gate', 13, D), ('ffn_up', 0, D), ('ffn_down', 14, D)]:
            tensors.append((f'blk.{i}.{label}', ty, rows))
    params = parameters()
    header = bytearray(pack('<4sIQQ', b'GGUF', 3, len(tensors), len(params)))
    for key, kind, value in params:
        header.extend(string(key)+pack('<I', kind)+value)
    data = bytearray()
    matrices = {}
    for key, ty, rows in tensors:
        data.extend(bytes(-len(data) % 32))
        header.extend(string(key+'.weight'))
        header.extend(pack('<IQQ',2,D,rows) if rows else pack('<IQ',1,D))
        header.extend(pack('<IQ',ty,len(data)))
        if not rows:
            weights = [rng.randint(48,80)/64 for _ in range(D)]
            matrices[key] = weights
            data.extend(pack(f'<{D}f', *weights))
        else:
            matrices[key] = []
            for j in range(rows):
                raw, weights = row(rng, ty, key=='output' and j<8)
                matrices[key].append(weights)
                data.extend(raw)
    header.extend(bytes(-len(header) % 32))
    return bytes(header+data), matrices


def reference(mats, ids, count):
    def dot(a,b):
        return sum(x*y for x,y in zip(a,b))

    def mv(key,x):
        return [dot(row,x) for row in mats[key]]

    def norm(key,x):
        scale = math.sqrt(dot(x,x)/D+1e-5)
        return [z*w/scale for z,w in zip(x,mats[key])]

    def rotated(x,t):
        out = []
        for j in range(0,len(x),2):
            angle = t / (10000 ** ((j%W)/W))
            pair = complex(x[j],x[j+1]) * complex(math.cos(angle),math.sin(angle))
            out.extend((pair.real,pair.imag))
        return out

    def add(a,b):
        return [p+q for p,q in zip(a,b)]

    kv = [([],[]) for _ in range(LAYERS)]
    seq = list(ids)
    for t in range(len(ids)+count-1):
        x = mats['token_embd'][seq[t]]
        for layer,(keys,values) in enumerate(kv):
            prefix = f'blk.{layer}.'
            y = norm(prefix+'attn_norm',x)
            q = rotated(mv(prefix+'attn_q',y),t)
            keys.append(rotated(mv(prefix+'attn_k',y),t))
            values.append(mv(prefix+'attn_v',y))
            mix = []
            for h in range(HEADS):
                off = W*(h*GROUPS//HEADS)
                raw = [dot(q[h*W:h*W+W],k[off:off+W])/math.sqrt(W) for k in keys]
                p = [math.exp(z-max(raw)) for z in raw]
                mix.extend(sum(weight*v[off+j] for weight,v in zip(p,values))/sum(p)
                           for j in range(W))
            x = add(x,mv(prefix+'attn_output',mix))
            y = norm(prefix+'ffn_norm',x)
            gate,up = mv(prefix+'ffn_gate',y),mv(prefix+'ffn_up',y)
            hidden = [a*b/(1+math.exp(-a)) for a,b in zip(gate,up)]
            x = add(x,mv(prefix+'ffn_down',hidden))
        if t>=len(ids)-1:
            logits = mv('output',norm('output_norm',x))
            seq.append(logits.index(max(logits)))
    return ''.join(VOCAB[i].replace('▁',' ') for i in seq[len(ids):]).strip()
