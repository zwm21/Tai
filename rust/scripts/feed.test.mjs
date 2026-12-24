// Tests of the background time in the activity list (rust/app/src/components/apps/feed.ts).
//   node --test rust/scripts/feed.test.mjs

import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { openUi } from './i18n-host.mjs';

let ui;
let m;
before(async () => {
  ui = await openUi();
  m = await ui.load('components/apps/feed.ts');
});
after(() => ui?.close());

const row = (uid, hour, secs) => ({ hour, uid, secs, e: { k: 'app', key: `a${hour}|${uid}`, item: { id: uid }, secs, hour } });
const back = (day, id, secs = 60) => ({ day, item: { id }, secs });
const list = (rows, backs, opt) => m.withBack(m.groupByHour(rows, { partialLast: false, ...opt }), backs, opt).map((e) => e.key).join(' ');

const one = { multiDay: false, focusDay: '2026-06-03' };
const week = { multiDay: true };

test('above the hours of its day', () => {
  assert.equal(
    list([row(1, '2026-06-03 10', 60), row(1, '2026-06-03 09', 60)], [back('2026-06-03', 7), back('2026-06-03', 8)], one),
    'bh2026-06-03 b2026-06-03|7 b2026-06-03|8 h2026-06-03 10 a2026-06-03 10|1 h2026-06-03 09 a2026-06-03 09|1',
  );
  assert.equal(
    list([row(1, '2026-06-03 10', 60), row(1, '2026-06-02 09', 60)], [back('2026-06-02', 7)], week),
    'd2026-06-03 h2026-06-03 10 a2026-06-03 10|1 d2026-06-02 bh2026-06-02 b2026-06-02|7 h2026-06-02 09 a2026-06-02 09|1',
  );
});

test('a day with nothing else', () => {
  assert.equal(list([], [back('2026-06-03', 7)], one), 'bh2026-06-03 b2026-06-03|7');
  // between two days that have hours
  assert.equal(
    list([row(1, '2026-06-05 10', 60), row(1, '2026-06-01 09', 60)], [back('2026-06-03', 7)], week),
    'd2026-06-05 h2026-06-05 10 a2026-06-05 10|1 d2026-06-03 bh2026-06-03 b2026-06-03|7 d2026-06-01 h2026-06-01 09 a2026-06-01 09|1',
  );
  // the day before is listed too, and there is no word about an empty day
  assert.equal(
    list([row(1, '2026-06-02 09', 60)], [back('2026-06-03', 7)], one),
    'bh2026-06-03 b2026-06-03|7 d2026-06-02 h2026-06-02 09 a2026-06-02 09|1',
  );
});

test('the counts and totals stay as they are', () => {
  const rows = [row(1, '2026-06-03 10', 60)];
  const without = m.groupByHour(rows, { partialLast: false, ...week });
  const all = m.withBack(without, [back('2026-06-03', 7, 9000)], week);
  assert.deepEqual(m.feedSummary(all, '2026-06-03', '2026-06-03'), m.feedSummary(without, '2026-06-03', '2026-06-03'));
  assert.equal(all[0].secs, 60);
  assert.equal(m.withBack(without, [], week), without);
});
