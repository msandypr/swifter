import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { envToLines, getDxvkHudMode, parseEnvLines, setDxvkHudMode } from './env-utils';

describe('env-utils', () => {
  it('parses KEY=VALUE lines and ignores comments/blanks', () => {
    const parsed = parseEnvLines('\n# comment\nDXVK_HUD=fps,devinfo\nEMPTY=\nBAD_LINE\n');
    assert.deepEqual(parsed, {
      DXVK_HUD: 'fps,devinfo',
      EMPTY: ''
    });
  });

  it('serializes env map back to lines', () => {
    assert.equal(envToLines(undefined), '');
    assert.equal(envToLines({ A: '1', B: 'two=2' }), 'A=1\nB=two=2');
  });

  it('reads and updates DXVK_HUD without clobbering other variables', () => {
    const base = 'MVK_CONFIG_LOG_LEVEL=1\nDXVK_HUD=fps\nWINE_TEST=yes';
    assert.equal(getDxvkHudMode(base), 'fps');

    const updated = setDxvkHudMode(base, 'full');
    assert.equal(getDxvkHudMode(updated), 'full');
    assert.ok(updated.includes('MVK_CONFIG_LOG_LEVEL=1'));
    assert.ok(updated.includes('WINE_TEST=yes'));

    const cleared = setDxvkHudMode(updated, 'off');
    assert.equal(getDxvkHudMode(cleared), 'off');
    assert.equal(cleared, 'MVK_CONFIG_LOG_LEVEL=1\nWINE_TEST=yes');
  });
});
