// Tests of how the times of the apps are drawn on a line (rust/app/src/lib/timeline.ts).
//   node --test rust/scripts/timeline.test.mjs

import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import { openUi } from './i18n-host.mjs';

let ui;
let m;
before(async () => {
  ui = await openUi();
  m = await ui.load('lib/timeline.ts');
});
after(() => ui?.close());

const H = 1000 * 3600;
/** A use from second `a` to second `b` of the hour. */
const use = (id, a, b, used = b - a) => ({ id, start: H + a, end: H + b, used });
/** `app@x+width` of an hour on 360 px (10 s = 1 px). */
const drawn = (times, w = 360) => m.pieces(times, H, H + 3600, w).map((p) => `${p.id}@${+p.x.toFixed(2)}+${+p.w.toFixed(2)}`).join(' ');

test('one piece per use', () => {
  assert.equal(drawn([use(1, 0, 600), use(2, 600, 900), use(1, 1800, 3600)]), '1@0+60 2@60+30 1@180+180');
  assert.equal(drawn([]), '');
  assert.equal(drawn([use(1, 0, 600)], 0), '');
});

test('a use that goes on in the next hour says its whole time', () => {
  const [p] = m.pieces([use(1, 3000, 4800, 1500)], H, H + 3600, 360);
  assert.deepEqual([p.x, p.w, p.start, p.end, p.used], [300, 60, H + 3000, H + 4800, 1500]);
  const [q] = m.pieces([use(1, 3000, 4800, 1500)], H + 3600, H + 7200, 360);
  assert.deepEqual([q.x, q.w, q.start, q.used], [0, 120, H + 3000, 1500]);
});

test('the longer use wins where two overlap', () => {
  assert.equal(drawn([use(1, 0, 1800), use(2, 1200, 2400)]), '1@0+180 2@180+60');
  // a click on another window within a use cuts it in two, and both say what is left
  const ps = m.pieces([use(1, 0, 3600, 3500), use(2, 600, 700)], H, H + 3600, 360);
  assert.equal(ps.length, 1);
  assert.equal(ps[0].used, 3500);
  const cut = m.pieces([use(1, 0, 1200), use(2, 1100, 2400)], H, H + 3600, 360);
  assert.deepEqual(cut.map((p) => [p.id, p.end - p.start, p.used]), [[1, 1100, 1100], [2, 1300, 1300]]);
});

test('thin pieces become one', () => {
  // 20 s = 2 px each
  const turns = Array.from({ length: 10 }, (_, i) => use(1 + (i % 3), i * 20, i * 20 + 20));
  const [p, ...rest] = m.pieces(turns, H, H + 3600, 360);
  assert.equal(rest.length, 0);
  assert.deepEqual([p.id, p.w, p.used], [0, 20, 200]);
  assert.deepEqual(p.parts, [{ id: 1, secs: 80 }, { id: 2, secs: 60 }, { id: 3, secs: 60 }]);
  // most of it is one app: its colour
  const most = [use(1, 0, 25), use(2, 25, 30), use(1, 30, 55), use(2, 55, 60)];
  assert.equal(drawn(most), '1@0+6');
  // not across an empty stretch, and not across a use that can be seen
  assert.equal(drawn([use(1, 0, 20), use(2, 100, 120)]), '1@0+2 2@10+2');
  assert.equal(drawn([use(1, 0, 20), use(2, 20, 320), use(1, 320, 340)]), '1@0+2 2@2+30 1@32+2');
});

test('pieces never overlap and never have more time than there is', () => {
  let seed = 7;
  const r = (n) => (seed = (seed * 48271) % 2147483647) % n;
  for (let k = 0; k < 300; k++) {
    const times = Array.from({ length: 1 + r(60) }, () => {
      const a = r(3500);
      const n = 1 + r([20, 200, 2000][r(3)]);
      return use(1 + r(5), a, Math.min(3600, a + n));
    }).sort((p, q) => p.start - q.start);
    const ps = m.pieces(times, H, H + 3600, 100 + r(400));
    for (let i = 1; i < ps.length; i++) assert.ok(ps[i].x >= ps[i - 1].x + ps[i - 1].w - 1e-6);
    assert.ok(ps.every((p) => p.used <= p.end - p.start));
  }
});

test('clock times', () => {
  const day = m.stampOf('2026-12-15');
  assert.equal(m.stampOf('2026-12-15 09'), day + 9 * 3600);
  assert.equal(m.spanOf(day + 9 * 3600 + 130, day + 24 * 3600), '09:02 – 24:00');
  assert.equal(m.spanOf(day, day + 59), '00:00 – 00:00');
});
