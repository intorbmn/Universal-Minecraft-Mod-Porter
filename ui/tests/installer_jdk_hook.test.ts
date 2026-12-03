import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(__dirname, '..', 'src-tauri');

describe('installer JDK step', () => {
  it('the NSIS installer runs the JDK hook', () => {
    const conf = JSON.parse(readFileSync(resolve(root, 'tauri.conf.json'), 'utf8'));
    expect(conf.bundle.windows.nsis.installerHooks).toBe('./windows/hooks.nsh');
  });

  it('the hook names every needed Java, links the official page and stays quiet when silent', () => {
    const hook = readFileSync(resolve(root, 'windows', 'hooks.nsh'), 'utf8');
    expect(hook).toContain('!macro NSIS_HOOK_POSTINSTALL');
    for (const java of ['Java 17', 'Java 21', 'Java 25']) expect(hook).toContain(java);
    expect(hook).toContain('https://adoptium.net/temurin/releases/');
    expect(hook).toContain('/SD IDNO');
    expect(hook).not.toMatch(/NSISdl|inetc|download\s*\/|Exec\s+"?msiexec/i);
  });
});
