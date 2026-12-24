"""The look-up, as README.md describes it. The Rust part of Tai does the same; cases.txt is the test for both.

    python tools/classify.py app <file name> [path] [description] [product] [company]
    python tools/classify.py site <host>"""
import collections, os, re, sys
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
Result = collections.namedtuple('Result', 'action cls why')      # action: apply | suggest | none
Entry = collections.namedtuple('Entry', 'cls flag need')

norm = lambda s: ''.join(c for c in s.lower() if c.isalnum() or c in '+#')      # "Notepad++" is not "Notepad"
PORT = re.compile(r':\d+$')
PROFILE = re.compile(r'^[a-z]:\\users\\[^\\]+\\')
VERSION = re.compile(r'[\s\-_]*(\([^()]*\)|\bv?\d[\d.]*|x64|x86|(64|32)-?bit)$', re.I)

# is_installer of filter.rs, with the same words
JUNK = ['安装', 'setup', 'Setup', 'SETUP', 'install', 'Install', 'INSTALL', 'Update', 'update', 'updater', 'Updater', '卸载',
        '.tmp', 'Uninstall', 'uninst', 'Unins', 'Installer', 'redist', 'Redist']
def is_installer(process, description, path):
    base = re.split(r'[\\/]', path)[-1]
    packed = lambda n: re.search(r'-\d+\.\d+\.\d+', n) and re.search(r'x64|win|(^|[-_.])rc([-_.\d]|$)', n, re.I)
    return any(w in x for w in JUNK for x in (process, description, base)) or bool(packed(process) or packed(base))


def has(facts, w):
    """A Latin word of up to four letters has to stand alone, others may be part of a word."""
    if len(w) <= 4 and w.isascii(): return re.search(r'(?<![a-z0-9])' + re.escape(w) + r'(?![a-z0-9])', facts) is not None
    return w in facts


class Library:
    def __init__(self, path=os.path.join(HERE, 'tai-library.txt')):
        self.classes = {}; self.sets = {}; self.singles = {}
        self.files = {}; self.products = {}; self.starts = []; self.folders = []; self.notgames = set()
        self.sites = {}; self.words = {}
        part = None
        for l in open(path, encoding='utf-8'):
            l = l.rstrip('\r\n')
            if l.startswith('@'): part = l[1:]; continue
            if not l or l.startswith('#'): continue
            p = l.split('\t')
            if part == 'classes': self.classes[p[0]] = p[1:]
            elif part == 'sets':
                if p[0]: last = p[0]; self.sets[last] = (p[1], p[2], [])
                else: self.sets[last][2].append(p[1:])
            elif part == 'singles': self.singles[p[0]] = p[1:]
            elif part in ('files', 'products'):
                e = Entry(p[0][:-1], p[0][-1], p[1].split('/') if p[1] else [])
                for k in p[2].split(';'):
                    if k.endswith('*'): self.starts.append((k[:-1], e))
                    else: getattr(self, part).setdefault(k, []).append(e)
            elif part == 'folders': self.folders.append((p[1], p[0], p[2], p[3].split(';') if p[3] else []))
            elif part == 'notgames': self.notgames = set(l.split(';'))
            elif part == 'sites':
                for k in p[1].split(' '): self.sites[k] = (p[0][:-1], p[0][-1])
            elif part == 'hostwords':
                for k in p[1].split(' '): self.words[k] = p[0]
        self.starts.sort(key=lambda s: -len(s[0]))

    def known(self, name):
        """The entries of a name: a file name letter by letter, a product name without spaces and signs."""
        return self.files.get(name.lower(), []) + self.products.get(norm(name), [])

    def app(self, process, path='', description='', product='', company=''):
        key = process.strip(); key = key[:-4] if key.lower().endswith('.exe') else key
        clear = lambda e: e.flag == '!' and not e.need
        # 1. A clear name, before everything else.
        entries = self.known(key)
        for e in entries:
            if clear(e): return Result('apply', e.cls, 'name')
        # 2. Installers and updaters are left alone.
        if is_installer(key, description, path): return Result('none', None, 'installer')
        # A second fact: a required word in what the program says about itself or in its folder. A word that the name itself contains
        # proves nothing, nor does the name of the user in C:/Users/Huawei.
        folder = path.lower().replace('/', '\\'); folder = folder[:folder.rfind('\\') + 1]
        facts = '\n'.join((description, product, company, PROFILE.sub('', folder))).lower()
        fits = lambda e, name: e.flag == '!' and any(has(facts, w) and not has(name.lower(), w) for w in e.need)
        sure = next((e for e in entries if fits(e, key)), None)
        # 3. The folder of a game launcher, before every name that is short or shared. The few that launchers sell too come first.
        if not (sure and key.lower() in self.notgames):
            for f, cls, who, no in self.folders:
                if f in folder and not any(x in folder for x in no): return Result('apply', cls, 'folder ' + who)
        # 4. A short or shared name with a second fact, then the start of a name.
        if sure: return Result('apply', sure.cls, 'name and second fact')
        begin, start = next(((s, e) for s, e in self.starts if key.lower().startswith(s)), ('', None))
        if start and (clear(start) or fits(start, begin)): return Result('apply', start.cls, 'name')
        # 5. What the program says about itself is the name of a known product.
        said = [(e, t) for text in (description, product) for t in self.shorter(text) for e in self.known(t)]
        for e, t in said:
            if clear(e) or fits(e, t): return Result('suggest', e.cls, 'product')
        # 6. A short or shared name and nothing else.
        for e in entries + [start] * bool(start) + [e for e, _ in said]: return Result('suggest', e.cls, 'name only')
        # 7. The usual file name of a program made with the Unreal Engine.
        if key.lower().endswith(('-win64-shipping', '-wingdk-shipping', '-win32-shipping')): return Result('suggest', 'game.play', 'Unreal Engine')
        return Result('none', None, 'unknown')

    @staticmethod
    def shorter(text):
        """The text, then without a version, a number of bits or something in brackets at its end. Three Latin letters say nothing."""
        text = text.strip()
        while len(norm(text)) > (1 if any(c > '\u2e7f' for c in text) else 3):
            yield text
            cut = VERSION.sub('', text).strip()
            if cut == text: return
            text = cut

    def site(self, host):
        host = PORT.sub('', host.lower().strip().rstrip('.')); labels = host.split('.')
        if len(labels) < 2 or labels[-1].isdigit() or host.startswith('['): return Result('none', None, 'no name')
        for i in range(len(labels) - 1):
            domain = '.'.join(labels[i:])
            if domain not in self.sites: continue
            cls, flag = self.sites[domain]; below = labels[:i]
            own = not below or len(below) == 1 and self.words.get(below[0]) == 'own'
            if flag == '=': return Result('apply', cls, domain) if own else Result('none', None, 'below ' + domain)
            word = self.word(below)          # jobs.example.com is not what example.com is
            if word == '-': return Result('none', None, 'staff')
            if word and word.split('.')[0] != cls.split('.')[0]: return Result('suggest', word, 'word')
            if flag == '?': return Result('suggest', cls, domain)
            if flag == '!' or own or len(below) == 1 and self.words.get(below[0]) == 'same': return Result('apply', cls, domain)
            return Result('suggest', cls, 'below ' + domain)
        word = self.word(labels[:-2])
        return Result('suggest', word, 'word') if word and word != '-' else Result('none', None, 'unknown')

    def word(self, labels):
        """The class of the first label that says what the page is for, "-" for pages of the staff in any place."""
        found = [self.words[w] for l in labels for w in (l, l.split('-')[0]) if self.words.get(w, 'own') not in ('own', 'same')]
        return '-' if '-' in found else found[0] if found else None

    def category(self, cls, set_='general', singles=()):
        """(id, zh, en, colour, icon) of the category that shows a class. A single class wins over the category it belongs to."""
        for s in singles:
            if cls in self.singles[s][4].split(): return (s, *self.singles[s][:4])
        top = cls.split('.')[0]
        for j in self.sets[set_][2]:
            if top in j[5].split(): return tuple(j[:5])
        return (top, *self.classes[top])


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    lib = Library(); r = lib.app(*sys.argv[2:]) if sys.argv[1] == 'app' else lib.site(sys.argv[2])
    print(r.action, r.cls or '', *lib.classes.get(r.cls, ['', ''])[:2], '|', r.why)
