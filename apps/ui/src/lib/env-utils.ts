/** Parse `KEY=VALUE` lines into a string map, skipping blank lines and `#` comments. */
export function parseEnvLines(text: string): Record<string, string> {
  const result: Record<string, string> = {};
  for (const line of text.split('\n')) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;
    const eqIdx = trimmed.indexOf('=');
    if (eqIdx > 0) {
      const k = trimmed.slice(0, eqIdx).trim();
      const v = trimmed.slice(eqIdx + 1).trim();
      if (k) result[k] = v;
    }
  }
  return result;
}

/** Serialize an environment variable map into `KEY=VALUE` lines. */
export function envToLines(env: Record<string, string> | undefined): string {
  if (!env) return '';
  return Object.entries(env)
    .map(([k, v]) => `${k}=${v}`)
    .join('\n');
}

/** Read the active `DXVK_HUD` value from raw env text, defaulting to `'off'`. */
export function getDxvkHudMode(envText: string): string {
  const match = envText.match(/^\s*DXVK_HUD\s*=\s*([^\r\n]+)/m);
  return match ? match[1].trim() : 'off';
}

/** Update or remove the `DXVK_HUD` entry in raw env text while preserving other lines. */
export function setDxvkHudMode(envText: string, mode: string): string {
  const filtered = envText
    .split('\n')
    .filter((l) => !l.trim().startsWith('DXVK_HUD=') && l.trim().length > 0);
  if (mode !== 'off') {
    filtered.push(`DXVK_HUD=${mode}`);
  }
  return filtered.join('\n');
}
