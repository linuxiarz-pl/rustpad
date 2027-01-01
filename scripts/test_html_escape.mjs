/* Run with: node scripts/test_html_escape.mjs */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { escapeHtml } from '../static/js/security.js';

assert.equal(escapeHtml(`a & b < c > d "e" 'f'`), 'a &amp; b &lt; c &gt; d &quot;e&quot; &#039;f&#039;');
assert.equal(escapeHtml('&quot;'), '&amp;quot;');
assert.equal(escapeHtml('Zażółć 🦀'), 'Zażółć 🦀');
assert.equal(escapeHtml(null), '');
assert.equal(escapeHtml(undefined), '');
assert.equal(escapeHtml(0), '0');

// Serializing a text node leaves quotes unescaped, which is not safe in attributes.
const directory = new URL('../static/js/', import.meta.url);
for (const name of readdirSync(directory).filter(file => file.endsWith('.js'))) {
  const source = readFileSync(new URL(name, directory), 'utf8');
  assert.ok(!/\.textContent\s*=[^;]*;\s*return\s+\w+\.innerHTML/.test(source), `${name}: use escapeHtml from @rustpad/security`);
}
console.log('HTML escaping: OK');
