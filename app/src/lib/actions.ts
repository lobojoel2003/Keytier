// Register-level actions: new, open, save, lock, close.

import { call, isTauri, now } from './engine';
import { dialogs } from './dialogs.svelte';
import { pickFile, pickOpenPath, pickSavePath, slug, vault, webDownload, webOpen } from './platform';
import { store } from './store.svelte';
import type { Project } from './types';

const LAST = 'keytier.lastPath';

export function lastPath(): string | null {
  return isTauri ? localStorage.getItem(LAST) : null;
}

export async function newRegister(name: string, organization: string) {
  const p = await call<Project>('new', { name, organization, now: now() });
  await store.load(p, null);
  store.dirty = true;
  store.view = 'plan';
}

export async function trySample() {
  const p = await call<Project>('sample', { now: now() });
  await store.load(p, null);
  store.view = 'plan';
  store.toast('Loaded the fictional sample school', 'info');
}

export async function openRegister(path?: string) {
  if (isTauri) {
    const target = path ?? (await pickOpenPath());
    if (!target) return;
    const pass = await dialogs.passphrase({ title: 'Unlock register', body: target.split(/[\\/]/).pop() });
    if (pass === null) return;
    const p = await vault.open(target, pass);
    localStorage.setItem(LAST, target);
    await store.load(p, target);
    store.toast('Register unlocked');
  } else {
    const file = await pickFile('.keytier');
    if (!file) return;
    const pass = await dialogs.passphrase({ title: 'Unlock register', body: file.name });
    if (pass === null) return;
    const p = await webOpen(file, pass);
    await store.load(p, null);
    store.toast('Register unlocked');
  }
}

export async function saveRegister(): Promise<boolean> {
  if (!store.project) return false;
  if (isTauri && store.path) {
    await vault.save(store.snapshot());
    store.dirty = false;
    store.toast('Saved and encrypted');
    return true;
  }
  return saveAs();
}

export async function saveAs(): Promise<boolean> {
  if (!store.project) return false;
  const name = `${slug(store.project.meta.name)}.keytier`;
  if (isTauri) {
    const path = await pickSavePath(name);
    if (!path) return false;
    const pass = await dialogs.passphrase({ title: 'Choose a passphrase', body: 'Protects this register on disk.', confirm: true, submit: 'Encrypt and save' });
    if (pass === null) return false;
    await vault.create(path, pass, store.snapshot());
    store.path = path;
    localStorage.setItem(LAST, path);
    store.dirty = false;
    store.toast('Saved and encrypted');
    return true;
  }
  const pass = await dialogs.passphrase({
    title: 'Download encrypted register',
    body: 'The file is encrypted in your browser before it is downloaded. Nothing is uploaded.',
    confirm: true,
    submit: 'Encrypt and download',
  });
  if (pass === null) return false;
  await webDownload(store.snapshot(), pass, name);
  store.dirty = false;
  store.toast(`Downloaded ${name}`);
  return true;
}

export async function closeRegister(): Promise<void> {
  if (store.dirty) {
    const ok = await dialogs.confirm({
      title: 'Close without saving?',
      body: 'Unsaved changes to this register will be lost.',
      confirm: 'Close anyway',
      danger: true,
    });
    if (!ok) return;
  }
  if (isTauri) await vault.lock();
  store.close();
}

/** Lock: save if possible, forget the key, clear the screen. */
export async function lockRegister(): Promise<void> {
  if (isTauri && store.path && store.dirty) await vault.save(store.snapshot());
  if (isTauri) await vault.lock();
  store.close();
}
