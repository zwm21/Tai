// Tests of the hours on the pages when the day does not start at midnight (rust/app/src/lib/dayStart.ts).
//   node --test rust/scripts/hours.test.mjs
// The records come in usage time. The first test keeps every page from writing such an hour, or from reading the clock,
// by itself: a place that forgets the start of the day looks right to everybody who has not changed it.

import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { openUi } from './i18n-host.mjs';

const SRC = join(dirname(fileURLToPath(import.meta.url)), '..', 'app', 'src');

let ui;
let day;
let fmt;
before(async () => {
  ui = await openUi();
  day = await ui.load('lib/dayStart.ts');
  fmt = await ui.load('i18n/fmt.ts');
});
after(() => ui?.close());

/** Run `f` with a day that starts at `n`, at `now` on the clock. */
async function at(n, now, f) {
  day.dayStart.value = n;
  await ui.setNow(now);
  try {
    return await f();
  } finally {
    day.dayStart.value = 0;
    await ui.setNow(new Date(2026, 11, 16, 14, 30));
  }
}

test('only i18n/fmt.ts writes an hour, only lib/dayStart.ts reads the clock', () => {
  const RULES = [
    [/["'`](clock\.|date\.(todayAt|yesterdayAt))/, ['i18n/fmt.ts', 'lib/detail.ts'], 'a text with an hour'],
    [/(\}|\d\d?\)):00(?!:00)/, ['i18n/fmt.ts'], 'an hour written as {h}:00'],
    [/slice\(11, 1[36]\)\}/, [], 'the hour of a record written as it is'],
    // greeting: by the clock · backup.ts: when a file was written · timers and ids are no dates
    [/new Date\(\)/, ['lib/dayStart.ts', 'lib/backup.ts', 'components/overview/fmt.ts'], 'the clock: use usageNow() or today()'],
  ];
  const wrong = [];
  for (const e of readdirSync(SRC, { recursive: true, withFileTypes: true })) {
    if (!e.isFile() || !/\.(ts|vue)$/.test(e.name) || e.name === 'Gallery.vue') continue;
    const path = join(e.parentPath, e.name);
    const file = relative(SRC, path).replaceAll('\\', '/');
    readFileSync(path, 'utf8').split('\n').forEach((line, i) => {
      if (/^\s*(\/\/|\*|\/\*)/.test(line)) return;
      for (const [re, ok, what] of RULES) if (re.test(line) && !ok.includes(file)) wrong.push(`${file}:${i + 1}: ${what}: ${line.trim()}`);
    });
  }
  assert.deepEqual(wrong, []);
});

test('an hour is written as on the clock', async () => {
  const all = () => [fmt.hourText(0), fmt.hourText(20), fmt.hoursText(17, 19), fmt.hoursText(18, 20), fmt.hourRange(18), fmt.hourSpan(23), fmt.hourWord(18), fmt.hourWord(19), fmt.timeWord(21), fmt.dateHour('12/15', 21)];
  await at(5, new Date(2026, 11, 16, 14, 30), () =>
    assert.deepEqual(all(), ['5 点', '1 点', '22–24 点', '23–1 点', '23:00–24:00', '04:00 – 05:00', '23 点', '次日 0 点', '次日 02:00', '12/15 次日 2 点']),
  );
  assert.deepEqual(all(), ['0 点', '20 点', '17–19 点', '18–20 点', '18:00–19:00', '23:00 – 24:00', '18 点', '19 点', '21:00', '12/15 21 点']);
});

test('in words', async () => {
  const all = () => [fmt.clockWord(0), fmt.clockWord(4), fmt.clockWord(19), fmt.clockWord(21), fmt.clockWord(24), fmt.spanWord(9, 11), fmt.spanWord(17, 19), fmt.spanWord(19, 22), fmt.spanWord(17, 21), fmt.partIn(20), fmt.aroundWord(21)];
  await at(5, new Date(2026, 11, 16, 14, 30), () =>
    assert.deepEqual(all(), ['早上 5 点', '早上 9 点', '半夜 12 点', '凌晨 2 点', '凌晨 5 点', '下午 2–4 点', '晚上 10–12 点', '凌晨 0–3 点', '晚上 10 点到凌晨 2 点', '凌晨', '2 点前后']),
  );
});

test('axes', async () => {
  const day24 = () => [0, 6, 12, 18, 24].map((h) => fmt.dayAxis(h));
  const night = () => [0, 6, 12, 18, 19, 24].map((h) => fmt.nightAxis(h));
  assert.deepEqual(day24(), ['0', '6', '12', '18', '24 点']);
  await at(5, new Date(2026, 11, 16, 14, 30), () => {
    assert.deepEqual(day24(), ['5', '11', '17', '23', '5 点']);
    assert.deepEqual(night(), ['5 点', '11 点', '17 点', '23 点', '次日 0 点', '5 点']);
  });
});

test('the day begins at its hour', async () => {
  const { today, ymd } = await ui.load('lib/time.ts');
  const { catalogRange } = await ui.load('lib/catalog.ts');
  const { rangeFor } = await ui.load('components/overview/data.ts');
  const now = (h) => at(5, new Date(2026, 11, 16, h, 30), () => [ymd(today()), catalogRange({ period: 'day', anchor: today(), end: null }).prevCutHour, rangeFor('day', today(), null).today]);
  assert.deepEqual(await now(2), ['2026-12-15', 21, '2026-12-15']);
  assert.deepEqual(await now(4), ['2026-12-15', 23, '2026-12-15']);
  assert.deepEqual(await now(5), ['2026-12-16', 0, '2026-12-16']);
});

test('"last used" is the real moment', async () => {
  const { relHour } = await ui.load('lib/detail.ts');
  const { lastUsedText } = await ui.load('lib/catalog.ts');
  // 2 in the night of Dec 16 counts for Dec 15, hour 21
  await at(5, new Date(2026, 11, 16, 10, 0), () => {
    assert.equal(relHour('2026-12-15 21'), '今天 2 点');
    assert.equal(relHour('2026-12-15 18'), '昨天 23 点');
    assert.equal(relHour('2026-12-14 21'), '昨天 2 点');
    assert.equal(relHour('2026-12-13 21'), '2 天前');
    assert.deepEqual(lastUsedText('2026-12-15 21:00'), { text: '8 小时前', recent: true });
    assert.deepEqual(lastUsedText('2026-12-15 18:00'), { text: '昨天', recent: true });
  });
  // 23:00 seen from 2 in the night is the same day for the user
  await at(5, new Date(2026, 11, 16, 2, 0), () => assert.deepEqual(lastUsedText('2026-12-15 18:00'), { text: '3 小时前', recent: true }));
});

/** The hours of days as the records have them for a day that starts at `n`, from the hours used on the clock. */
function usage(n, used) {
  const by = new Map();
  for (const [d, hours] of Object.entries(used)) {
    for (const h of hours) {
      const t = new Date(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8), h - n);
      const k = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}-${String(t.getDate()).padStart(2, '0')}`;
      if (!by.has(k)) by.set(k, new Array(24).fill(0));
      by.get(k)[t.getHours()] = 3000;
    }
  }
  return by;
}

test('first and last hour of a day', async () => {
  const f = await ui.load('components/overview/fmt.ts');
  const { hourFoot } = await ui.load('lib/categories.ts');
  // up from 9, to bed at 3 (the hour 2 is the last one used)
  const used = { '2026-12-14': [9, 10, 20, 23], '2026-12-15': [0, 1, 2, 9, 22] };
  for (const n of [0, 1, 2, 3, 5, 6]) {
    const by = usage(n, used);
    await at(n, new Date(2026, 11, 16, 14, 30), () => {
      const s = f.spanOf(by.get('2026-12-14'), by.get('2026-12-15'));
      assert.deepEqual([fmt.clockWord(s.first), fmt.clockWord(s.last)], ['早上 9 点', '凌晨 3 点'], `day starts at ${n}`);
      assert.equal(fmt.clockWord(f.firstHourOf(by.get('2026-12-15'))), '早上 9 点', `day starts at ${n}`);
    });
  }
  const profile = Array.from({ length: 24 }, (_, h) => (h >= 9 && h < 22 ? 100 : h === 1 ? 60 : 0));
  for (const n of [0, 2, 5]) {
    const cat = profile.map((_, h) => profile[(h + n) % 24]);
    await at(n, new Date(2026, 11, 16, 14, 30), () => assert.equal(fmt.hourText(hourFoot(cat, cat).start), '9 点', `day starts at ${n}`));
  }
});

/** The made-up records of the text comparison, seen with a day that starts at `n`. */
async function insightsOf(n, name, now) {
  const { backend } = await import('./i18n-data.mjs');
  const back = backend(n);
  const kept = globalThis.__TAURI_INTERNALS__;
  globalThis.__TAURI_INTERNALS__ = { invoke: back.invoke, transformCallback: () => 0, convertFileSrc: (f) => f };
  const m = await ui.load('components/overview/insights.ts');
  const L = await ui.load('components/overview/load.ts');
  const { rangeFor } = await ui.load('components/overview/data.ts');
  try {
    return await at(n, now, async () => {
      back.view.cut = day.usageNow();
      L.clearCaches();
      const r = rangeFor('day', new Date(+name.slice(0, 4), +name.slice(5, 7) - 1, +name.slice(8)), null);
      const b = await L.loadBento(r, true, new Set('aibefdnt'));
      const x = await L.loadInsightExtra(r, b, true);
      return m.buildInsights({ r, b, x, now: day.usageNow(), webEnabled: true }, 400).groups.flatMap((g) => g.rows);
    });
  } finally {
    globalThis.__TAURI_INTERNALS__ = kept;
    L.clearCaches();
  }
}

test('the insights about hours say the same whenever the day starts', async () => {
  const now = new Date(2026, 11, 31, 14, 30);
  const SAME = ['start_end_shift', 'rest_gap'];
  let seen = 0;
  for (let d = 1; d <= 28; d++) {
    const name = `2026-12-${String(d).padStart(2, '0')}`;
    const of = async (n) => Object.fromEntries((await insightsOf(n, name, now)).filter((i) => SAME.includes(i.id)).map((i) => [i.id, [i.headline, i.context]]));
    const plain = await of(0);
    seen += Object.keys(plain).length;
    assert.deepEqual(await of(2), plain, `${name}, day starts at 2`);
  }
  assert.ok(seen > 5, `only ${seen} rows compared`);
});

test('working hours: possible ones only, in the words and in what the catalogue is asked for', async () => {
  const w = await ui.load('lib/workHours.ts');
  const c = await ui.load('lib/categories.ts');
  const { state } = await ui.load('lib/store.ts');
  const kept = [state.config, globalThis.__TAURI_INTERNALS__];
  try {
    // like `working_hours` in tai-core/src/config.rs
    for (const [from, to, want] of [[9, 18, [9, 18]], [0, 24, [0, 24]], [18, 9, [18, 19]], [9, 9, [9, 10]], [99, 99, [23, 24]], [9, 99, [9, 24]], [99, 0, [23, 24]]]) {
      state.config = { Behavior: { WorkFrom: from, WorkTo: to } };
      assert.deepEqual(Object.values(w.workHours()), want);
    }
    state.config = null;
    assert.deepEqual(w.workHours(), { from: 9, to: 18 });

    const week = { period: 'week', anchor: new Date(2026, 11, 9), end: null };
    const [plain, work] = [c.catWords(week), c.catWords(week, true)];
    assert.deepEqual([plain.within, plain.name], [plain.withinDay, plain.pw]);
    assert.deepEqual([work.pw, work.withinDay, work.prev, work.tag], [plain.pw, plain.withinDay, plain.prev, plain.tag]);
    assert.ok(work.within !== plain.within && work.name !== plain.name);
    // not used in those hours before is not "not used before"
    assert.notEqual(c.cmpWord(3600, 0, week, true).text, c.cmpWord(3600, 0, week).text);
    assert.deepEqual(c.cmpWord(3600, 7200, week, true), c.cmpWord(3600, 7200, week));

    const asked = [];
    globalThis.__TAURI_INTERNALS__ = {
      ...kept[1],
      invoke: async (cmd, a) => {
        asked.push([cmd, (a.args ?? a).hours]);
        return cmd === 'app_catalog_shared' ? { items: [], sites: [], windows: [], browsers: [], hosts: [], month0: '' } : cmd === 'category_timeline' ? { items: [], cats: [], last: '' } : [];
      },
    };
    const hours = { from: 9, to: 18 };
    for (const kind of ['app', 'site']) for (const h of [undefined, hours]) assert.deepEqual((await c.loadCatPage(kind, week, h)).range.hours, h ?? null);
    assert.deepEqual(asked.filter(([cmd]) => cmd !== 'category_timeline'), [['app_catalog_shared', null], ['app_catalog_shared', hours], ['site_catalog', null], ['site_catalog', hours]]);
  } finally {
    [state.config, globalThis.__TAURI_INTERNALS__] = kept;
  }
});

test('a late night belongs to its evening', async () => {
  const now = new Date(2026, 11, 31, 14, 30);
  const late = async (n) => {
    const out = {};
    for (let d = 1; d <= 28; d++) {
      const name = `2026-12-${String(d).padStart(2, '0')}`;
      const i = (await insightsOf(n, name, now)).find((x) => x.id === 'late_night');
      if (i) out[d] = i.tip[0];
    }
    return out;
  };
  const [plain, later] = [await late(0), await late(5)];
  assert.ok(Object.keys(plain).length > 0);
  // the same nights, named after the day before; whether one is worth a row depends on the days around it
  const shared = Object.keys(later).filter((d) => plain[+d + 1]);
  assert.ok(shared.length > 0, JSON.stringify([plain, later]));
  for (const d of shared) assert.equal(later[d], plain[+d + 1]);
});
