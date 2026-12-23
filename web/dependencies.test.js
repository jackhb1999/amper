
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const assert = require('assert');

const code = fs.readFileSync(path.join(__dirname, 'dependencies.js'), 'utf8');
const elements = {};
function element(id) {
  if (elements[id]) return elements[id];
  const handlers = {};
  elements[id] = {
    id, value: '', textContent: '', innerHTML: '', placeholder: '', scrollTop: 0,
    options: { length: 0 }, disabled: false, style: {}, tagName: 'DIV',
    handlers,
    addEventListener(type, fn) { (handlers[type] ||= []).push(fn); },
    setAttribute() {}, getAttribute() { return null; },
    querySelector() { return null; }, closest() { return null; }, scrollIntoView() {},
  };
  return elements[id];
}
element('initial-state').textContent = '{}';
const posted = [];
let now = 0, nextId = 1;
const timers = new Map();
const sandbox = {
  document: {
    getElementById: element,
    addEventListener() {},
    activeElement: null,
  },
  openidea: { postMessage: (text) => posted.push(JSON.parse(text)), onMessage(fn) { sandbox.__onMessage = fn; } },
  setTimeout(fn, delay) { const id = nextId++; timers.set(id, { fn, at: now + delay }); return id; },
  clearTimeout(id) { timers.delete(id); },
  JSON, String, Object, Number, Math, Array, console,
};
vm.createContext(sandbox);
vm.runInContext(code, sandbox, { filename: 'dependencies.js' });
function fire(id, type, event) {
  for (const fn of element(id).handlers[type] || []) fn(event || {});
}
function advance(ms) {
  now += ms;
  for (const [id, t] of [...timers]) {
    if (t.at <= now) { timers.delete(id); t.fn(); }
  }
}
function input(text) { element('query').value = text; fire('query', 'input'); }

// A burst of keystrokes must produce exactly one search, with the final text.
for (const ch of 'ktor') input('ktor'.slice(0, 'ktor'.indexOf(ch) + 1));
input('k'); input('kt'); input('kto'); input('ktor');
assert.strictEqual(posted.length, 0, 'no request before the debounce window');
advance(349);
assert.strictEqual(posted.length, 0, 'still waiting at 349ms');
advance(1);
assert.strictEqual(posted.length, 1, `expected one debounced search, got ${posted.length}`);
assert.strictEqual(posted[0].op, 'search');
assert.strictEqual(posted[0].query, 'ktor');

// A repeated identical burst must not trigger a duplicate request.
input('kto'); input('ktor');
advance(400);
assert.strictEqual(posted.length, 1, 'duplicate search suppressed');

// Explicit Enter bypasses the wait and forces a request.
input('compose');
fire('query', 'keydown', { key: 'Enter', preventDefault() {} });
assert.strictEqual(posted.length, 2, 'Enter submits immediately');
assert.strictEqual(posted[1].query, 'compose');
advance(400);
assert.strictEqual(posted.length, 2, 'pending debounce cancelled by Enter');

// Changing platform cancels the pending debounce and searches immediately.
input('ktorx');
element('platform').value = 'JVM';
fire('platform', 'change');
assert.strictEqual(posted.length, 3, 'platform change submits immediately');
assert.strictEqual(posted[2].query, 'ktorx');
assert.strictEqual(posted[2].platform, 'JVM');
advance(400);
assert.strictEqual(posted.length, 3, 'pending debounce cancelled by platform change');
console.log('debounce behaviour OK:', posted.map(p => `${p.op}:${p.query}/${p.platform}`).join(', '));
