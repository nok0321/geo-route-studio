import pako from 'pako';

interface SharePayload {
  v: number;
  coords: Array<{ lat: number; lon: number }>;
  name?: string;
  divisionKm?: number;
}

/** ルートデータをURL hashにエンコード */
export function buildHashUrl(
  coords: Array<{ latitude: number; longitude: number }>,
  name?: string,
  divisionKm?: number
): string {
  const payload: SharePayload = {
    v: 1,
    coords: coords.map(c => ({
      lat: Math.round(c.latitude * 100000) / 100000,
      lon: Math.round(c.longitude * 100000) / 100000,
    })),
  };
  if (name) payload.name = name;
  if (divisionKm) payload.divisionKm = divisionKm;

  const json = JSON.stringify(payload);
  const compressed = pako.deflate(new TextEncoder().encode(json));
  const base64 = btoa(String.fromCharCode(...compressed))
    .replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

  return `#v=1&d=${base64}`;
}

/** URL hashからルートデータをデコード */
export function parseHashUrl(hash: string): SharePayload | null {
  try {
    if (!hash.startsWith('#v=1&d=')) return null;
    const base64 = hash.slice(7)
      .replace(/-/g, '+').replace(/_/g, '/');
    // Add padding
    const padded = base64 + '='.repeat((4 - base64.length % 4) % 4);
    const binary = atob(padded);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    const decompressed = pako.inflate(bytes);
    const json = new TextDecoder().decode(decompressed);
    const payload = JSON.parse(json) as SharePayload;

    // Validate
    if (!payload.coords || !Array.isArray(payload.coords) || payload.coords.length < 2) {
      return null;
    }
    return payload;
  } catch {
    return null;
  }
}

/** hash URLが2000文字を超えるか判定 */
export function isHashUrlTooLong(hash: string): boolean {
  return hash.length > 2000;
}
