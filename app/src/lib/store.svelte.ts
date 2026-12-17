// Application state (Svelte 5 runes). The project document lives here; edits
// either mutate it directly (floor plan) or go through engine commands.

import { call, now } from './engine';
import type { Project, Report, Proposal } from './types';

export type View = 'plan' | 'tiers' | 'chart' | 'register' | 'lost' | 'audit' | 'settings';
export type Selection =
  | { kind: 'room'; id: string }
  | { kind: 'door'; id: string }
  | { kind: 'role'; id: string }
  | null;
export interface Toast { id: number; text: string; kind: 'ok' | 'error' | 'info' }

const UNDO_LIMIT = 60;

class Store {
  project = $state<Project | null>(null);
  report = $state<Report | null>(null);
  /** Doors each key node opens (by actual pinning). */
  access = $state<Record<string, string[]>>({});
  view = $state<View>('plan');
  floorId = $state('');
  selection = $state<Selection>(null);
  dirty = $state(false);
  /** Desktop: path of the open register file. */
  path = $state<string | null>(null);
  reveal = $state(false);
  busy = $state(false);
  toasts = $state<Toast[]>([]);
  proposal = $state<Proposal | null>(null);
  lostCopy = $state<string | null>(null);
  canUndo = $state(false);
  canRedo = $state(false);

  #undo: string[] = [];
  #redo: string[] = [];
  #timer: ReturnType<typeof setTimeout> | undefined;
  #toastId = 0;

  snapshot(): Project {
    return $state.snapshot(this.project) as Project;
  }

  async load(p: Project, path: string | null = null) {
    this.project = p;
    this.path = path;
    this.floorId = p.floors[0]?.id ?? '';
    this.selection = null;
    this.proposal = null;
    this.lostCopy = null;
    this.dirty = false;
    this.#undo = [];
    this.#redo = [];
    this.#sync();
    await this.refresh();
  }

  close() {
    this.project = null;
    this.report = null;
    this.access = {};
    this.path = null;
    this.proposal = null;
    this.selection = null;
    this.lostCopy = null;
    this.dirty = false;
    this.#undo = [];
    this.#redo = [];
    this.#sync();
  }

  #sync() {
    this.canUndo = this.#undo.length > 0;
    this.canRedo = this.#redo.length > 0;
  }

  /** Remember the current state before a user edit. */
  checkpoint() {
    if (!this.project) return;
    this.#undo.push(JSON.stringify(this.snapshot()));
    if (this.#undo.length > UNDO_LIMIT) this.#undo.shift();
    this.#redo = [];
    this.#sync();
  }

  undo() {
    const prev = this.#undo.pop();
    if (!prev || !this.project) return;
    this.#redo.push(JSON.stringify(this.snapshot()));
    this.project = JSON.parse(prev);
    this.dirty = true;
    this.#sync();
    this.scheduleRefresh();
  }

  redo() {
    const next = this.#redo.pop();
    if (!next || !this.project) return;
    this.#undo.push(JSON.stringify(this.snapshot()));
    this.project = JSON.parse(next);
    this.dirty = true;
    this.#sync();
    this.scheduleRefresh();
  }

  /** Mark a direct edit and re-run checks shortly. */
  touch() {
    this.dirty = true;
    this.scheduleRefresh();
  }

  scheduleRefresh() {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.refresh(), 250);
  }

  async refresh() {
    if (!this.project) return;
    const project = this.snapshot();
    try {
      this.report = await call<Report>('check', { project, now: now() });
      this.access = project.system ? await call<Record<string, string[]>>('access', { project }) : {};
    } catch (e) {
      this.toast(`Checks failed: ${(e as Error).message}`, 'error');
    }
  }

  /** Run an engine command that returns `{ project, ... }` and adopt the result. */
  async exec<T extends { project: Project }>(method: string, args: Record<string, unknown> = {}): Promise<T> {
    if (!this.project) throw new Error('no register open');
    this.busy = true;
    try {
      const before = JSON.stringify(this.snapshot());
      const res = await call<T>(method, { project: this.snapshot(), now: now(), ...args });
      this.#undo.push(before);
      if (this.#undo.length > UNDO_LIMIT) this.#undo.shift();
      this.#redo = [];
      this.#sync();
      this.project = res.project;
      this.dirty = true;
      await this.refresh();
      return res;
    } finally {
      this.busy = false;
    }
  }

  toast(text: string, kind: Toast['kind'] = 'ok') {
    const id = ++this.#toastId;
    this.toasts.push({ id, text, kind });
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === 'error' ? 7000 : 4200);
  }

  /** Run an async action and surface errors as a toast. */
  async attempt<T>(fn: () => Promise<T>, success?: string): Promise<T | undefined> {
    try {
      const r = await fn();
      if (success) this.toast(success);
      return r;
    } catch (e) {
      this.toast((e as Error).message ?? String(e), 'error');
      return undefined;
    }
  }

  // Lookups -----------------------------------------------------------------
  node(id: string | null | undefined) {
    return this.project?.system?.nodes.find((n) => n.id === id);
  }
  door(id: string) {
    return this.project?.doors.find((d) => d.id === id);
  }
  room(id: string | null | undefined) {
    return this.project?.rooms.find((r) => r.id === id);
  }
  person(id: string | null | undefined) {
    return this.project?.people.find((p) => p.id === id);
  }
  role(id: string) {
    return this.project?.roles.find((r) => r.id === id);
  }
  copy(id: string) {
    return this.project?.copies.find((c) => c.id === id);
  }
  stamp(copyId: string) {
    const c = this.copy(copyId);
    if (!c) return '?';
    return `${this.node(c.nodeId)?.symbol ?? c.symbol}-${c.number}`;
  }
  doorLabel(id: string) {
    const d = this.door(id);
    if (!d) return id;
    const base = [d.number, d.name].filter(Boolean).join(' ');
    const room = this.room(d.roomId)?.name;
    return room && !base.includes(room) ? `${base} · ${room}` : base || d.id;
  }
  /** Doors a role needs (its doors plus every door of its rooms). */
  roleDoors(roleId: string): Set<string> {
    const p = this.project;
    const r = p?.roles.find((x) => x.id === roleId);
    const out = new Set<string>();
    if (!p || !r) return out;
    for (const d of r.doors) out.add(d);
    for (const d of p.doors) if (d.roomId && r.rooms.includes(d.roomId)) out.add(d.id);
    return out;
  }
  /** Colour of the top-level branch a node belongs to. */
  branchIndex(nodeId: string): number {
    const sys = this.project?.system;
    if (!sys) return -1;
    let cur = sys.nodes.find((n) => n.id === nodeId);
    while (cur && cur.level > 1) cur = sys.nodes.find((n) => n.id === cur!.parent);
    if (!cur || cur.level === 0) return -1;
    return sys.nodes.filter((n) => n.level === 1).findIndex((n) => n.id === cur!.id);
  }
}

export const store = new Store();

export const BRANCH_COLORS = ['#5aa9ff', '#f5a524', '#3ecf8e', '#c084fc', '#f472b6', '#2dd4bf', '#facc15', '#fb7185', '#a3e635', '#60a5fa'];

export function branchColor(i: number): string {
  return i < 0 ? '#e0a83e' : BRANCH_COLORS[i % BRANCH_COLORS.length];
}

export function newId(prefix: string): string {
  const bytes = new Uint8Array(6);
  crypto.getRandomValues(bytes);
  return `${prefix}_${Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')}`;
}

export function money(n: number, currency: string): string {
  try {
    return new Intl.NumberFormat(undefined, { style: 'currency', currency, maximumFractionDigits: 0 }).format(n);
  } catch {
    return `${currency} ${n.toFixed(0)}`;
  }
}

export function maskBitting(b: string, reveal: boolean): string {
  return reveal ? b : '•'.repeat(b.length);
}

export function fmtDate(ts: string | null | undefined): string {
  return ts ? ts.slice(0, 10) : '—';
}
