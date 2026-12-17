// One entry point to the Rust engine: native through Tauri on the desktop,
// WebAssembly in the browser demo. Both run keytier-core's JSON commands.

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

interface WasmEngine {
  dispatch(method: string, input: string): string;
}

let wasm: Promise<WasmEngine> | null = null;

function loadWasm(): Promise<WasmEngine> {
  if (!wasm) {
    wasm = (async () => {
      const base = document.baseURI;
      const url = new URL('wasm/keytier_wasm.js', base).href;
      const mod = await import(/* @vite-ignore */ url);
      await mod.default({ module_or_path: new URL('wasm/keytier_wasm_bg.wasm', base) });
      return mod as WasmEngine;
    })();
  }
  return wasm;
}

/** Run an engine command. Throws an Error with the engine's message on failure. */
export async function call<T>(method: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isTauri) {
    const { invoke } = await import('@tauri-apps/api/core');
    try {
      return await invoke<T>('engine', { method, input: args });
    } catch (e) {
      throw new Error(String(e));
    }
  }
  const engine = await loadWasm();
  const res = JSON.parse(engine.dispatch(method, JSON.stringify(args)));
  if (res.error !== undefined) throw new Error(res.error);
  return res.ok as T;
}

/** Current time as RFC 3339 without milliseconds. */
export function now(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
}
