/* Run with: node scripts/test_editor_wrap.mjs */
import assert from 'node:assert/strict';
import { buildLineStarts, visibleWrappedLineWindow } from '../static/js/virtual-editor-layers.js';
import { offsetAtSourceLine, sourceLineAtOffset } from '../static/js/editor-wrap.js';

assert.deepEqual(buildLineStarts('first\nsecond\n'), [0, 6, 13]);
const tops = new Float64Array([0, 24, 96, 120, 240]);
assert.equal(sourceLineAtOffset(tops, 0), 1);
assert.equal(sourceLineAtOffset(tops, 24), 2);
assert.equal(sourceLineAtOffset(tops, 60), 2.5);
assert.equal(sourceLineAtOffset(tops, 120), 4);
assert.equal(sourceLineAtOffset(tops, 999), 5);
assert.equal(offsetAtSourceLine(tops, 1), 0);
assert.equal(offsetAtSourceLine(tops, 2), 24);
assert.equal(offsetAtSourceLine(tops, 2.5), 60);
assert.equal(offsetAtSourceLine(tops, 4), 120);
assert.equal(offsetAtSourceLine(tops, 5), 240);
assert.equal(offsetAtSourceLine(null, 3, 20), 40);
assert.equal(sourceLineAtOffset(null, 40, 20), 3);
assert.deepEqual(visibleWrappedLineWindow(0, 24, 0, tops, 0), { first: 0, end: 2 });
assert.deepEqual(visibleWrappedLineWindow(50, 40, 0, tops, 0), { first: 1, end: 2 });
assert.deepEqual(visibleWrappedLineWindow(140, 40, 0, tops, 0), { first: 3, end: 4 });
assert.deepEqual(visibleWrappedLineWindow(210, 100, 0, tops, 0), { first: 3, end: 4 });
assert.deepEqual(visibleWrappedLineWindow(0, 100, 0, new Float64Array([0, 24]), 8), { first: 0, end: 1 });

const huge = new Float64Array(2001);
for (let i = 0; i < huge.length; i++) huge[i] = i * 24 + Math.floor(i / 10) * 48;
const visible = visibleWrappedLineWindow(huge[1540], 500, 24, huge);
assert.ok(visible.first <= 1540 && visible.end > 1540);
assert.ok(visible.end - visible.first < 50, 'large documents remain virtualized');
for (const line of [1, 17.5, 860.25, 1549, 2000]) {
  const offset = offsetAtSourceLine(huge, line);
  assert.ok(Math.abs(sourceLineAtOffset(huge, offset) - line) < 1e-9);
}
console.log('Editor soft-wrap line layout: OK');
