/** WebGPUサポートチェック */
export async function checkWebGpuSupport(): Promise<{ supported: boolean; reason: string }> {
  if (!navigator.gpu) {
    return { supported: false, reason: 'WebGPU API が利用できません' };
  }
  try {
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) {
      return { supported: false, reason: 'GPUアダプターが見つかりません' };
    }
    return { supported: true, reason: '' };
  } catch {
    return { supported: false, reason: 'WebGPU の初期化に失敗しました' };
  }
}

/** geo_terrain WASM を遅延ロード */
export async function initTerrainWasm() {
  const module = await import('../wasm/geo_terrain/geo_terrain');
  return module;
}
