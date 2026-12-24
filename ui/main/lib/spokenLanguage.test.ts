import assert from 'node:assert/strict';
import { test } from 'node:test';
import { spokenLanguage } from './spokenLanguage.ts';

test('the first language of the system that can be dictated in', () => {
  assert.equal(spokenLanguage(['en-GB']), 'en');
  assert.equal(spokenLanguage(['ja-JP', 'en-US']), 'ja');
  assert.equal(spokenLanguage(['fr-FR', 'ko-KR', 'en-US']), 'ko');
});

test('Chinese in the characters the region writes', () => {
  assert.equal(spokenLanguage(['zh-CN']), 'zh-CN');
  assert.equal(spokenLanguage(['zh-Hans-HK']), 'zh-CN');
  assert.equal(spokenLanguage(['zh']), 'zh-CN');
  assert.equal(spokenLanguage(['zh-Hant-TW']), 'zh-TW');
  assert.equal(spokenLanguage(['zh-HK']), 'zh-TW');
});

test('English when none of them can be', () => {
  assert.equal(spokenLanguage(['fr-FR']), 'en');
  assert.equal(spokenLanguage([]), 'en');
});
