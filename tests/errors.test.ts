import { test } from 'node:test';
import assert from 'node:assert/strict';
import { errText, setLang } from '../src/i18n.ts';
test('errors can be read in both languages, whatever they come from', () => {
  (globalThis as { document?: unknown }).document = { documentElement: {} };
  const engine = { en: 'The disk is full.', zh: '硬盘满了。' };
  setLang('en');
  assert.equal(errText(engine), 'The disk is full.');
  assert.equal(errText(new Error('no answer')), 'no answer');
  assert.equal(errText('plain'), 'plain');
  for (const e of [{}, null, undefined, { odd: 1 }]) assert.doesNotMatch(errText(e), /object Object|undefined/);
  setLang('zh');
  assert.equal(errText(engine), '硬盘满了。');
  assert.equal(errText({ en: 'only English', zh: '' }), 'only English');
});
