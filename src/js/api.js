// The API layer. In Tauri it calls the Rust commands; in a plain browser it
// calls the in-memory mock backend. The contract is docs/API.md.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { createMock } from './mock/index.js';

export const isTauri = () => typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;

let mock = null;
/** The browser mock, made on first use with the mockup's demo run. */
export const getMock = () => (mock ??= createMock({ demo: true }));
/** Replaces the mock (tests). */
export const setMock = m => { mock?.dispose?.(); mock = m; };

/** Runs a command. Rejects with the error text. */
export function call(cmd, args = {}) {
  return isTauri() ? invoke(cmd, args) : getMock().call(cmd, args);
}

/** Listens to an event. Resolves to an unlisten function. */
export async function on(event, cb) {
  if (isTauri()) return listen(event, e => cb(e.payload));
  return getMock().on(event, cb);
}
