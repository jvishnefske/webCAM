// Node's own test runner (node --test), not Playwright: Playwright only picks up *.spec.ts.
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { fromOwnerPage } from '../www-cam/src/worker-origin.ts';

const OWN = 'https://cam.example.org';

test('messages from the page that made the worker carry no origin and are accepted', () => {
  assert.equal(fromOwnerPage('', OWN), true);
});

test("messages that name the worker's own origin are accepted", () => {
  assert.equal(fromOwnerPage(OWN, OWN), true);
});

test('messages that name any other origin are ignored', () => {
  assert.equal(fromOwnerPage('https://evil.example.net', OWN), false);
  assert.equal(fromOwnerPage('null', OWN), false);
  assert.equal(fromOwnerPage(OWN + '.evil.example.net', OWN), false);
});
