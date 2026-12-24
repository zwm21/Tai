"""Builds tai-library.txt from the files that people edit. Needs Python 3.10 or newer and nothing else.

    python tools/build.py                        writes ../tai-library.txt and prints what it found
    python tools/build.py --check                writes nothing, fails when the file in the repository is not the one it would write
    python tools/build.py --filter <folder>      renews the part of blocked.txt that comes from v2fly (its folder "data")
    python tools/build.py --block <domain> ...   adds domains to our own part of blocked.txt

It stops with a message and writes nothing when a source is wrong."""
import collections, hashlib, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from classify import has, is_installer, norm
sys.stdout.reconfigure(encoding='utf-8')
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
at = lambda *p: os.path.join(HERE, *p)
errors = []; notes = []


def lines(name):
    for n, l in enumerate(open(at(name), encoding='utf-8'), 1):
        l = l.strip()
        if l and not l.startswith('#'): yield f'{name}:{n}', l


def words(name): return [w for _, l in lines(name) for w in l.split()]


# ---------------------------------------------------------------- filter: only hashes are kept, so the list cannot be read
short = lambda d: hashlib.sha256(d.encode()).hexdigest()[:10]
if '--block' in sys.argv or '--filter' in sys.argv:
    head, own, listed = open(at('blocked.txt'), encoding='utf-8').read().split('#\n')
    if '--block' in sys.argv: own = own.split() + [short(d.lower()) for d in sys.argv[sys.argv.index('--block') + 1:]]
    else:
        folder = sys.argv[sys.argv.index('--filter') + 1]
        def read(f, seen=()):
            p = os.path.join(folder, f); out = set()
            if f in seen or not os.path.exists(p): return out
            for l in open(p, encoding='utf-8'):
                l = l.split('#')[0].split()
                if not l: continue
                if l[0].startswith('include:'): out |= read(l[0][8:], seen + (f,))
                elif not l[0].startswith(('keyword:', 'regexp:')): out.add(re.sub(r'^(domain|full):', '', l[0]).lower())
            return out
        listed = set()
        for f in 'category-pt category-public-tracker piratebay rutracker libgen sci-hub copymanga manhuagui'.split():
            d = read(f); print(f, len(d)); listed |= {short(x) for x in d}
    rows = lambda hs: ''.join(' '.join(hs[i:i + 14]) + '\n' for i in range(0, len(hs), 14))
    own, listed = (rows(sorted(set(x.split() if isinstance(x, str) else x))) for x in (own, listed))
    open(at('blocked.txt'), 'w', encoding='utf-8', newline='\n').write('#\n'.join((head, own, listed)))
    print('blocked.txt:', len(own.split()), 'of our own,', len(listed.split()), 'from the list'); sys.exit()

# ---------------------------------------------------------------- classes, sets, words
HEX = re.compile(r'#[0-9a-f]{6}'); EMOJI = range(1, 45)
classes = {}; looks = {}      # looks: id -> (colour, icon)
def look(w, id_, colour, icon):
    if not HEX.fullmatch(colour): errors.append(f'{w}: colour {colour}')
    if not icon.isdigit() or int(icon) not in EMOJI: errors.append(f'{w}: icon {icon}')
    looks[id_] = (colour, icon)
for w, l in lines('taxonomy.txt'):
    p = [x.strip() for x in l.split('|')]
    if p[0] in classes: errors.append(f'{w}: {p[0]} twice')
    if '.' in p[0]:
        if len(p) != 3 or p[0].split('.')[0] not in classes: errors.append(f'{w}: a class has an id, two names and a category above')
    elif len(p) != 5: errors.append(f'{w}: a category has an id, two names, a colour and an icon')
    else: look(w, *([p[0]] + p[3:]))
    classes[p[0]] = p[1:]
leaf = [c for c in classes if '.' in c]; top = [c for c in classes if '.' not in c]
sets = []; singles = []
for w, l in lines('presets.txt'):
    p = [x.strip() for x in l.split('|')]
    if p[0] == 'set' and len(p) == 4: sets.append(p[1:] + [[]])
    elif p[0] == 'join' and len(p) == 7:
        parts = p[6].split(); look(w, f'{sets[-1][0]}/{p[1]}', p[4], p[5]); sets[-1][3].append(p[1:6] + [parts])
        if any(x not in top for x in parts): errors.append(f'{w}: {p[6]}')
    elif p[0] == 'single' and len(p) == 7:
        parts = p[6].split(); look(w, p[1], p[4], p[5]); singles.append(p[1:6] + [parts])
        if any(x not in leaf for x in parts): errors.append(f'{w}: {p[6]}')
    else: errors.append(f'{w}: not understood')
for s in sets:
    if s[3] and sorted(x for j in s[3] for x in j[5]) != sorted(top): errors.append(f'presets.txt: set {s[0]} does not hold every category once')
    shown = [looks[f'{s[0]}/{j[0]}'] for j in s[3]] if s[3] else [looks[c] for c in top]
    shown += [looks[x[0]] for x in singles]
    for i, what in enumerate(('colour', 'icon')):
        for v, n in collections.Counter(x[i] for x in shown).items():
            if n > 1: errors.append(f'presets.txt: {what} {v} {n} times in the set {s[0]}')
hostwords = {}
for w, l in lines('hostwords.txt'):
    c, *ws = l.split()
    if c not in leaf and c not in ('-', 'own', 'same'): errors.append(f'{w}: class {c}')
    for x in ws:
        if x in hostwords: errors.append(f'{w}: {x} twice')
        hostwords[x] = c
weak = {x.lower() for x in words('weak.txt')}
hosting = words('hosting.txt'); whole = words('whole.txt')
shared = {}
for w, l in lines('shared.txt'):
    c, ns = l.split(':', 1)
    if c.strip() not in leaf: errors.append(f'{w}: class {c}')
    for n in ns.split(';'): shared[n.strip().lower()] = c.strip()

# ---------------------------------------------------------------- src
Entry = collections.namedtuple('Entry', 'cls flag need where')
files = collections.defaultdict(list); products = collections.defaultdict(list); sites = {}; folders = []; notgames = set()
counts = collections.Counter()
def name_entry(table, key, n, cls, own, ask, w):
    need = tuple(sorted(set(own)))
    if own and all(has(n.lower(), x) for x in own): errors.append(f'{w}: "{n}" has no required word but its own name'); return
    if not own and not ask and n.lower() in weak: errors.append(f'{w}: "{n}" is in weak.txt and has no required word')
    for e in table[key]:
        if e.cls == cls and e.need == need: errors.append(f'{w}: "{n}" twice, see {e.where}'); return
    table[key].append(Entry(cls, '?' if ask else '!', need, w))
for f in sorted(os.listdir(at('src'))):
    cls = kind = None
    for w, l in lines('src/' + f):
        m = re.fullmatch(r'\[([a-z0-9.]+) (\w+)\]', l)
        if m:
            cls, kind = m.groups()
            if cls not in leaf or kind not in ('apps', 'sites', 'folders', 'notgames'): errors.append(f'{w}: {l}')
        elif kind == 'sites':
            for d in l.split():
                flag = d[-1] if d[-1] in '!?' else ''; k = d.rstrip('!?')
                if k != k.lower() or not re.fullmatch(r'[^\s/:.]+(\.[^\s/:.]+)+', k) or k.startswith('www.') or k.split('.')[-1].isdigit(): errors.append(f'{w}: {d} is no host name (lower case, no www., no path, no number)')
                elif k in sites: errors.append(f'{w}: {k} twice, see {sites[k][2]}')
                else: sites[k] = (cls, flag, w)
        elif kind == 'notgames': notgames |= {x.strip().lower() for x in l.split(';')}
        elif kind == 'folders':
            p = [x.strip() for x in l.split('|')]
            folders.append((p[0].lower(), cls, p[1], [x.strip().lower() for x in p[2].removeprefix('not ').split(';')] if len(p) > 2 else []))
        elif kind == 'apps':
            p = [x.strip() for x in l.split('|')]; line = []; ask = False
            for o in p[2:]:
                if o == 'ask': ask = True
                elif o.startswith('need '): line = [x.strip().lower() for x in o[5:].split('/') if x.strip()]
                else: errors.append(f'{w}: option {o}')
            for i, part in enumerate(p[:2]):
                for n in filter(None, (x.strip() for x in part.split(';'))):
                    m = re.fullmatch(r'(.+?) \(([^()]+)\)', n); own = line
                    if m: n = m[1]; own = line + [x.strip().lower() for x in m[2].split('/')]
                    if n.lower().endswith('.exe'): errors.append(f'{w}: "{n}" without .exe'); continue
                    if i and n.endswith('*'): errors.append(f'{w}: "{n}": * only for file names'); continue
                    if i == 0: name_entry(files, n.lower(), n, cls, own, ask, w); counts['file names'] += 1
                    elif norm(n): name_entry(products, norm(n), n, cls, own, ask, w); counts['product names'] += 1
        else: errors.append(f'{w}: a line before the first section')

# One name, several classes: shared.txt says which one is suggested when nothing tells them apart. A look-up sees the entries of a
# file name and of the same product name together.
used = set(); first = {}
clear = lambda e: e.flag == '!' and not e.need
for t, table in (('file', files), ('product', products)):
    for k, es in table.items():
        if t == 'file': es = es + products.get(norm(k), [])
        cs = {e.cls for e in es}; at_ = ', '.join(f'{e.cls} {e.where}' for e in es)
        if len({clear(e) for e in es}) > 1: errors.append(f'"{k}" is clear in one place and not in another: {at_}')
        if len(cs) == 1: continue
        key = next((s for s in shared if s == k or norm(s) == norm(k)), None)
        if not key or shared[key] not in cs: errors.append(f'"{k}" in several classes, shared.txt has to name one: {at_}'); continue
        used.add(key); first[t, k] = shared[key]
        if any(clear(e) for e in es): errors.append(f'"{k}" is in several classes and needs required words in every place: {at_}')
for k in set(shared) - used: errors.append(f'shared.txt: {k} is not in several classes')
for k in sorted(notgames):
    if k not in files and norm(k) not in products: errors.append(f'notgames: no entry {k}')
    elif not all(e.need for e in files.get(k) or products[norm(k)]): errors.append(f'notgames: {k} needs required words; a clear name wins over the folder anyway')
for d in whole:
    if d not in sites: errors.append(f'whole.txt: no entry {d}')
    elif sites[d][1]: errors.append(f'whole.txt: {d} is marked {sites[d][1]} in {sites[d][2]}')
for d in hosting:
    if d in whole: errors.append(f'{d} is in hosting.txt and in whole.txt')
    for k in sites:
        if k.endswith('.' + d) and sites[k][1] != '!': notes.append(f'{k} lies below the hosting domain {d}')
blocked = set(words('blocked.txt')); allowed = set(words('allowed.txt')); hit = set()
for k, (c, _, w) in sites.items():
    for i in range(k.count('.')):
        d = '.'.join(k.split('.')[i:])
        if short(d) in blocked:
            if d in allowed: hit.add(d); break
            errors.append(f'{w}: {k} is on the list of torrent sites and sites with unlicensed books, comics, films or music')
for d in allowed - hit: errors.append(f'allowed.txt: {d} is not needed')
for c in leaf:
    if not any(e.cls == c for t in (files, products) for es in t.values() for e in es) and not any(v[0] == c for v in sites.values()): errors.append(f'{c} has no entries')

# ---------------------------------------------------------------- programs and websites of one product in different categories
okay = {w.lower() for w in words('pairs.txt')}; pair = {}
cat = lambda c: c.split('.')[0]
for k, es in [*files.items(), *products.items()]: pair.setdefault(norm(k), set()).update(e.cls for e in es)
differ = {}
for d, (c, flag, w) in sites.items():
    l = d.split('.'); n = norm(l[0] if len(l) == 2 or l[-2] in ('com', 'net', 'org', 'co', 'gov', 'edu') and len(l) == 3 else '')
    if len(n) > 2 and n in pair and cat(c) not in {cat(x) for x in pair[n]}: differ[d] = f'{d} {c}: program {n} {"/".join(sorted(pair[n]))}'
for d in okay - set(differ): errors.append(f'pairs.txt: {d} no longer differs')
for d in sorted(set(differ) - okay): notes.append('different categories, look at it and add the domain to pairs.txt when it is right: ' + differ[d])

# ---------------------------------------------------------------- entries that are never found
for t in (files, products):
    for k, es in t.items():
        if is_installer(k, '', '') and not any(clear(e) for e in es): errors.append(f'{es[0].where}: "{k}" is left alone as an installer, only a clear name wins over that')

if errors: print('\n'.join(errors)); print(len(errors), 'errors, nothing written'); sys.exit(1)

# ---------------------------------------------------------------- write
def grouped(rows):
    g = collections.defaultdict(list)
    for k, v in rows: g[k].append(v)
    return sorted(g.items())
out = ['# Tai category library, format 2. Built by tools/build.py: edit the sources instead. The format is in README.md.', '@classes']
out += ['\t'.join([c, *classes[c]]) for c in classes]
out.append('@sets')
for s in sets:
    out.append('\t'.join(s[:3]))
    out += ['\t'.join(['', *j[:5], ' '.join(j[5])]) for j in s[3]]
out.append('@singles'); out += ['\t'.join([*s[:5], ' '.join(s[5])]) for s in singles]
for t, table in (('file', files), ('product', products)):
    out.append('@' + t + 's')
    # the class to suggest for a shared name comes first; "/" separates required words, ";" names
    rows = [((0, c + '?', ''), k) for (x, k), c in first.items() if x == t]
    rows += [((1, e.cls + e.flag, '/'.join(e.need)), k) for k, es in table.items() for e in es]
    out += ['\t'.join([a, b, ';'.join(sorted(ks))]) for (_, a, b), ks in grouped(rows)]
out.append('@folders'); out += ['\t'.join([c, f, n, ';'.join(no)]) for f, c, n, no in folders]
out.append('@notgames'); out.append(';'.join(sorted(notgames)))
out.append('@sites')
flag = lambda k, f: {'?': '?', '!': '='}.get(f) or ('=' if k in hosting else '!' if k in whole else '~')
out += [a + '\t' + ' '.join(sorted(ks)) for a, ks in grouped((c + flag(k, f), k) for k, (c, f, _) in sites.items())]
out.append('@hostwords'); out += [c + '\t' + ' '.join(ks) for c, ks in grouped((c, x) for x, c in hostwords.items())]
raw = ('\n'.join(out) + '\n').encode('utf-8')
notes and print('\n'.join(notes))
tell = lambda t, f: sum(any(f(e) for e in es) for es in t.values())
for t, n in ((files, 'file names'), (products, 'product names')):
    print(f'{n}: {len(t)}, clear {tell(t, lambda e: e.flag == "!" and not e.need)}, with a second fact {tell(t, lambda e: e.flag == "!" and e.need)}, only suggested {tell(t, lambda e: e.flag == "?")}')
print(f'domains: {len(sites)}, only suggested {sum(v[1] == "?" for v in sites.values())}, with all sub-domains {len(whole)}, only the domain itself {sum(flag(k, v[1]) == "=" for k, v in sites.items())}')
print('classes:', '; '.join(f'{c} {tell(files, lambda e: e.cls == c)}/{tell(products, lambda e: e.cls == c)}/{sum(v[0] == c for v in sites.values())}' for c in leaf))
print(len(raw), 'bytes, sha256', hashlib.sha256(raw).hexdigest())
if '--check' in sys.argv:
    same = open(at('tai-library.txt'), 'rb').read().replace(b'\r\n', b'\n') == raw
    print('tai-library.txt is up to date' if same else 'tai-library.txt is NOT what the sources give: run tools/build.py'); sys.exit(not same)
open(at('tai-library.txt'), 'wb').write(raw)
