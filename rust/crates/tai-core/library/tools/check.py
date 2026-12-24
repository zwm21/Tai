"""Runs the cases of cases.txt through the look-up, then looks up every entry of the library and names those that are never found."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from classify import HERE, Library
sys.stdout.reconfigure(encoding='utf-8')
lib = Library(); bad = n = 0
for i, l in enumerate(open(os.path.join(HERE, 'cases.txt'), encoding='utf-8'), 1):
    l = l.rstrip('\r\n')
    if not l or l.startswith('#'): continue
    kind, *p = l.split('\t'); n += 1
    if kind == 'app': r = lib.app(*p[:5]); got = [r.action, r.cls or '']; want = p[5:]
    elif kind == 'site': r = lib.site(p[0]); got = [r.action, r.cls or '']; want = p[1:]
    else: got = [lib.category(p[0], p[1], p[2].split())[0]]; want = p[3:]
    if got != want: bad += 1; print(f'cases.txt:{i}: {" | ".join(p)}: got {" ".join(got)}')
print(n, 'cases,', bad, 'wrong')

lost = m = 0
def look(what, e, action, results):
    global lost, m
    m += 1
    if not any(r.action == action and r.cls == e for r in results): lost += 1; print('never found:', what, e)
for table in (lib.files, lib.products):
    for k, es in table.items():
        first = es[0]
        for e in es:
            if e.need: look(k, e.cls, 'apply', (lib.app(k, company=w) for w in e.need))
            elif e.flag == '!': look(k, e.cls, 'apply', [lib.app(k)])
            elif e is first: look(k, e.cls, 'suggest', [lib.app(k)])
for k, e in lib.starts: look(k + '*', e.cls, 'apply', (lib.app(k + '~', company=w) for w in e.need or ['']))
for k, (c, flag) in lib.sites.items(): look(k, c, 'suggest' if flag == '?' else 'apply', [lib.site(k)])
print(m, 'entries,', lost, 'never found')
sys.exit(bool(bad or lost))
