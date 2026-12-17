<script module lang="ts">
  export type Tool = 'select' | 'room' | 'door' | 'pan';
  export type Overlay = 'roles' | 'tiers' | 'exposure';
</script>

<script lang="ts">
  import { store, branchColor, newId } from '../lib/store.svelte';
  import type { Door, Room } from '../lib/types';

  interface Props {
    floorId: string;
    editable?: boolean;
    overlay?: Overlay;
    tool?: Tool;
    exposed?: Set<string>;
    closed?: boolean;
    focusRole?: string | null;
  }
  let { floorId, editable = true, overlay = 'roles', tool = $bindable('select'), exposed = new Set(), closed = false, focusRole = null }: Props = $props();

  const p = $derived(store.project!);
  const floor = $derived(p.floors.find((f) => f.id === floorId));
  const rooms = $derived(p.rooms.filter((r) => r.floorId === floorId));
  const doors = $derived(p.doors.filter((d) => d.floorId === floorId));
  const sys = $derived(p.system);

  let host: HTMLDivElement | undefined = $state();
  let svg: SVGSVGElement | undefined = $state();
  let box = $state({ w: 900, h: 600 });
  let view = $state({ x: -6, y: -6, w: 144, h: 92 });
  let fitted = '';

  // Drag state (not reactive except preview rect).
  type Drag =
    | { kind: 'pan'; sx: number; sy: number; vx: number; vy: number }
    | { kind: 'move-room'; room: Room; ox: number; oy: number; moved: boolean; doors: { d: Door; dx: number; dy: number }[] }
    | { kind: 'resize'; room: Room; moved: boolean }
    | { kind: 'move-door'; door: Door; moved: boolean }
    | { kind: 'draw'; x0: number; y0: number };
  let drag: Drag | null = null;
  let draft = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let hoverRoom = $state<string | null>(null);
  let hoverDoor = $state<string | null>(null);
  let spaceDown = false;

  const roleNeeds = $derived.by(() => {
    if (!focusRole) return null;
    const r = p.roles.find((x) => x.id === focusRole);
    if (!r) return null;
    const ds = store.roleDoors(r.id);
    return { color: r.color || '#e0a83e', rooms: new Set(r.rooms), doors: ds };
  });

  const roleDots = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const r of p.roles) for (const room of r.rooms) m.set(room, [...(m.get(room) ?? []), r.color || '#e0a83e']);
    return m;
  });

  function doorNode(doorId: string) {
    const c = sys?.cylinders.find((x) => x.doorId === doorId);
    return c ? store.node(c.nodeId) : undefined;
  }

  function doorColor(d: Door): string {
    if (overlay === 'exposure') return exposed.has(d.id) ? '#ff5d5a' : closed && exposed.size === 0 ? '#3ecf8e' : '#53607c';
    if (overlay === 'tiers') {
      const n = doorNode(d.id);
      return n ? branchColor(store.branchIndex(n.id)) : '#53607c';
    }
    if (roleNeeds) return roleNeeds.doors.has(d.id) ? roleNeeds.color : '#53607c';
    return d.exterior ? '#f5c46b' : '#e0a83e';
  }

  function roomFill(r: Room): string {
    if (overlay === 'exposure') {
      const hit = doors.some((d) => d.roomId === r.id && exposed.has(d.id));
      return hit ? 'rgba(255,93,90,0.16)' : 'rgba(90,169,255,0.025)';
    }
    if (overlay === 'tiers') {
      const d = doors.find((x) => x.roomId === r.id);
      const n = d ? doorNode(d.id) : undefined;
      return n ? hexA(branchColor(store.branchIndex(n.id)), 0.13) : 'rgba(90,169,255,0.04)';
    }
    if (roleNeeds && roleNeeds.rooms.has(r.id)) return hexA(roleNeeds.color, 0.2);
    if (r.kind === 'corridor') return 'rgba(90,169,255,0.02)';
    return 'rgba(90,169,255,0.055)';
  }

  function hexA(hex: string, a: number): string {
    const h = hex.replace('#', '');
    const n = parseInt(h.length === 3 ? h.replace(/./g, (c) => c + c) : h, 16);
    return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
  }

  function swing(d: Door): number {
    const r = rooms.find((x) => x.id === d.roomId);
    if (!r) return 1;
    if (d.orientation === 'horizontal') return Math.abs(d.y - r.y) < Math.abs(d.y - (r.y + r.h)) ? 1 : -1;
    return Math.abs(d.x - r.x) < Math.abs(d.x - (r.x + r.w)) ? -1 : 1;
  }

  // Geometry ------------------------------------------------------------------
  function toPlan(e: { clientX: number; clientY: number }) {
    if (!svg) return { x: 0, y: 0 };
    const m = svg.getScreenCTM();
    if (!m) return { x: 0, y: 0 };
    const pt = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return { x: pt.x, y: pt.y };
  }
  const snap = (v: number) => Math.round(v);

  export function fit() {
    if (!floor) return;
    const pad = 4;
    const fw = floor.width + pad * 2;
    const fh = floor.height + pad * 2;
    const s = Math.min(box.w / fw, box.h / fh);
    const w = box.w / s;
    const h = box.h / s;
    view = { x: -pad - (w - fw) / 2, y: -pad - (h - fh) / 2, w, h };
  }

  let measured = false;
  $effect(() => {
    if (!host) return;
    const ro = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width <= 0 || height <= 0) return;
      const sx = width / box.w;
      box = { w: width, h: height };
      if (!measured || fitted !== floorId) {
        measured = true;
        fitted = floorId;
        fit();
      } else {
        view = { ...view, w: view.w * sx, h: view.w * sx * (height / width) };
      }
    });
    ro.observe(host);
    return () => ro.disconnect();
  });

  $effect(() => {
    if (measured && floorId !== fitted) {
      fitted = floorId;
      fit();
    }
  });

  $effect(() => {
    if (!svg) return;
    const el = svg;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const pt = toPlan(e);
      const f = Math.pow(1.0015, e.deltaY);
      const w = Math.min(600, Math.max(12, view.w * f));
      const k = w / view.w;
      view = { x: pt.x - (pt.x - view.x) * k, y: pt.y - (pt.y - view.y) * k, w, h: view.h * k };
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  });

  $effect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.code === 'Space' && !(e.target instanceof HTMLInputElement) && !(e.target instanceof HTMLTextAreaElement)) spaceDown = true;
      if (!editable || !store.selection) return;
      if ((e.key === 'Delete' || e.key === 'Backspace') && !(e.target instanceof HTMLInputElement) && !(e.target instanceof HTMLTextAreaElement) && !(e.target instanceof HTMLSelectElement)) {
        e.preventDefault();
        removeSelected();
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.code === 'Space') spaceDown = false;
    };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
    };
  });

  export function removeSelected() {
    const sel = store.selection;
    const proj = store.project;
    if (!sel || !proj) return;
    store.checkpoint();
    if (sel.kind === 'room') {
      const gone = new Set(proj.doors.filter((d) => d.roomId === sel.id).map((d) => d.id));
      proj.rooms = proj.rooms.filter((r) => r.id !== sel.id);
      proj.doors = proj.doors.filter((d) => !gone.has(d.id));
      for (const r of proj.roles) {
        r.rooms = r.rooms.filter((x) => x !== sel.id);
        r.doors = r.doors.filter((x) => !gone.has(x));
      }
      if (proj.system) proj.system.cylinders = proj.system.cylinders.filter((c) => !gone.has(c.doorId));
    } else if (sel.kind === 'door') {
      proj.doors = proj.doors.filter((d) => d.id !== sel.id);
      for (const r of proj.roles) r.doors = r.doors.filter((x) => x !== sel.id);
      if (proj.system) proj.system.cylinders = proj.system.cylinders.filter((c) => c.doorId !== sel.id);
    } else {
      return;
    }
    store.selection = null;
    store.touch();
  }

  // Nearest wall for door placement.
  function nearestWall(pt: { x: number; y: number }) {
    let best: { room: Room; x: number; y: number; o: 'horizontal' | 'vertical'; dist: number } | null = null;
    for (const r of rooms) {
      if (r.kind === 'corridor') continue;
      const cx = Math.min(Math.max(pt.x, r.x + 1.5), r.x + r.w - 1.5);
      const cy = Math.min(Math.max(pt.y, r.y + 1.5), r.y + r.h - 1.5);
      const cands = [
        { x: cx, y: r.y, o: 'horizontal' as const },
        { x: cx, y: r.y + r.h, o: 'horizontal' as const },
        { x: r.x, y: cy, o: 'vertical' as const },
        { x: r.x + r.w, y: cy, o: 'vertical' as const },
      ];
      for (const c of cands) {
        const dist = Math.hypot(c.x - pt.x, c.y - pt.y);
        if (!best || dist < best.dist) best = { room: r, ...c, dist };
      }
    }
    return best && best.dist < 4 ? best : null;
  }

  // Pointer handling -------------------------------------------------------------
  function onBackgroundDown(e: PointerEvent) {
    const pt = toPlan(e);
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    if (e.button === 1 || spaceDown || tool === 'pan' || !editable || tool === 'select') {
      if (tool === 'select' && e.button === 0) store.selection = null;
      drag = { kind: 'pan', sx: e.clientX, sy: e.clientY, vx: view.x, vy: view.y };
      return;
    }
    if (tool === 'room') {
      drag = { kind: 'draw', x0: snap(pt.x), y0: snap(pt.y) };
      draft = { x: snap(pt.x), y: snap(pt.y), w: 0, h: 0 };
    } else if (tool === 'door') {
      placeDoor(pt);
    }
  }

  function placeDoor(pt: { x: number; y: number }) {
    const proj = store.project!;
    const wall = nearestWall(pt);
    store.checkpoint();
    const id = newId('d');
    const n = proj.doors.length + 1;
    proj.doors.push({
      id,
      floorId,
      roomId: wall?.room.id ?? null,
      number: wall?.room.number ? `${wall.room.number}${proj.doors.some((d) => d.number === wall.room.number) ? '-' + n : ''}` : `D${n}`,
      name: '',
      x: wall ? Math.round(wall.x * 2) / 2 : snap(pt.x),
      y: wall ? Math.round(wall.y * 2) / 2 : snap(pt.y),
      orientation: wall?.o ?? 'horizontal',
      exterior: !wall,
      keyedAlike: null,
      hardware: 'cylindrical',
      critical: false,
    });
    store.selection = { kind: 'door', id };
    store.touch();
  }

  function onRoomDown(e: PointerEvent, r: Room) {
    if (e.button === 1 || spaceDown || tool === 'pan') return onBackgroundDown(e);
    e.stopPropagation();
    if (!editable) {
      store.selection = { kind: 'room', id: r.id };
      return;
    }
    if (tool === 'door') return placeDoor(toPlan(e));
    if (tool === 'room') return onBackgroundDown(e);
    store.selection = { kind: 'room', id: r.id };
    const pt = toPlan(e);
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    store.checkpoint();
    drag = {
      kind: 'move-room',
      room: r,
      ox: pt.x - r.x,
      oy: pt.y - r.y,
      moved: false,
      doors: doors.filter((d) => d.roomId === r.id).map((d) => ({ d, dx: d.x - r.x, dy: d.y - r.y })),
    };
  }

  function onResizeDown(e: PointerEvent, r: Room) {
    e.stopPropagation();
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    store.checkpoint();
    drag = { kind: 'resize', room: r, moved: false };
  }

  function onDoorDown(e: PointerEvent, d: Door) {
    e.stopPropagation();
    store.selection = { kind: 'door', id: d.id };
    if (!editable || tool !== 'select') return;
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    store.checkpoint();
    drag = { kind: 'move-door', door: d, moved: false };
  }

  function onMove(e: PointerEvent) {
    if (!drag) return;
    if (drag.kind === 'pan') {
      const k = view.w / box.w;
      view = { ...view, x: drag.vx - (e.clientX - drag.sx) * k, y: drag.vy - (e.clientY - drag.sy) * k };
      return;
    }
    const pt = toPlan(e);
    if (drag.kind === 'draw') {
      const x = snap(pt.x);
      const y = snap(pt.y);
      draft = { x: Math.min(x, drag.x0), y: Math.min(y, drag.y0), w: Math.abs(x - drag.x0), h: Math.abs(y - drag.y0) };
    } else if (drag.kind === 'move-room') {
      const nx = snap(pt.x - drag.ox);
      const ny = snap(pt.y - drag.oy);
      if (nx !== drag.room.x || ny !== drag.room.y) {
        drag.moved = true;
        drag.room.x = nx;
        drag.room.y = ny;
        for (const { d, dx, dy } of drag.doors) {
          d.x = nx + dx;
          d.y = ny + dy;
        }
      }
    } else if (drag.kind === 'resize') {
      const w = Math.max(3, snap(pt.x - drag.room.x));
      const h = Math.max(3, snap(pt.y - drag.room.y));
      if (w !== drag.room.w || h !== drag.room.h) {
        drag.moved = true;
        drag.room.w = w;
        drag.room.h = h;
      }
    } else if (drag.kind === 'move-door') {
      const wall = nearestWall(pt);
      drag.moved = true;
      if (wall) {
        drag.door.x = Math.round(wall.x * 2) / 2;
        drag.door.y = Math.round(wall.y * 2) / 2;
        drag.door.orientation = wall.o;
        drag.door.roomId = wall.room.id;
      } else {
        drag.door.x = snap(pt.x);
        drag.door.y = snap(pt.y);
      }
    }
  }

  function onUp() {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (d.kind === 'draw' && draft) {
      const proj = store.project!;
      if (draft.w >= 3 && draft.h >= 3) {
        const id = newId('r');
        const n = proj.rooms.length + 1;
        proj.rooms.push({ id, floorId, name: `Room ${n}`, number: `${100 + n}`, kind: 'other', ...draft });
        store.selection = { kind: 'room', id };
        store.touch();
        tool = 'select';
      }
      draft = null;
    } else if ((d.kind === 'move-room' || d.kind === 'resize' || d.kind === 'move-door') && d.moved) {
      store.touch();
    }
  }

  // Role drag & drop ------------------------------------------------------------
  function dropRole(e: DragEvent, target: { room?: string; door?: string }) {
    e.preventDefault();
    hoverRoom = null;
    hoverDoor = null;
    const roleId = e.dataTransfer?.getData('application/x-keytier-role');
    const role = roleId ? store.role(roleId) : undefined;
    if (!role || !editable) return;
    store.checkpoint();
    if (target.door) {
      if (!role.doors.includes(target.door)) role.doors.push(target.door);
      store.toast(`${role.name} → door ${store.doorLabel(target.door)}`, 'info');
    } else if (target.room) {
      if (!role.rooms.includes(target.room)) role.rooms.push(target.room);
      store.toast(`${role.name} → ${store.room(target.room)?.name ?? 'room'}`, 'info');
    }
    store.selection = { kind: 'role', id: role.id };
    store.touch();
  }

  const isSel = (kind: string, id: string) => store.selection?.kind === kind && store.selection.id === id;
  const cursor = $derived(tool === 'room' ? 'crosshair' : tool === 'door' ? 'copy' : tool === 'pan' ? 'grab' : 'default');
  // Label size in plan units for ~13 px text at the current zoom.
  const pxPerUnit = $derived(box.w / view.w);
  const labelSize = $derived(Math.min(2.6, Math.max(0.8, 13 / pxPerUnit)));
  function fitName(name: string, w: number): string {
    const max = Math.max(3, Math.floor((w * 0.92) / (labelSize * 0.72 * 0.55)));
    return name.length > max ? name.slice(0, max - 1) + '…' : name;
  }
</script>

<div class="plan" bind:this={host} style:cursor>
  {#if floor}
    <svg
      bind:this={svg}
      viewBox="{view.x} {view.y} {view.w} {view.h}"
      role="application"
      aria-label="Floor plan of {floor.name}"
      onpointerdown={onBackgroundDown}
      onpointermove={onMove}
      onpointerup={onUp}
      onpointercancel={onUp}
    >
      <defs>
        <pattern id="grid-minor" width="1" height="1" patternUnits="userSpaceOnUse">
          <path d="M1 0H0V1" fill="none" stroke="rgba(120,170,255,0.06)" stroke-width="0.05" />
        </pattern>
        <pattern id="grid-major" width="8" height="8" patternUnits="userSpaceOnUse">
          <rect width="8" height="8" fill="url(#grid-minor)" />
          <path d="M8 0H0V8" fill="none" stroke="rgba(120,170,255,0.12)" stroke-width="0.08" />
        </pattern>
        <radialGradient id="glow-red">
          <stop offset="0" stop-color="#ff5d5a" stop-opacity="0.85" />
          <stop offset="1" stop-color="#ff5d5a" stop-opacity="0" />
        </radialGradient>
        <radialGradient id="glow-green">
          <stop offset="0" stop-color="#3ecf8e" stop-opacity="0.7" />
          <stop offset="1" stop-color="#3ecf8e" stop-opacity="0" />
        </radialGradient>
      </defs>
      <rect x={view.x - 400} y={view.y - 400} width={view.w + 800} height={view.h + 800} fill="url(#grid-major)" />
      <rect x="0" y="0" width={floor.width} height={floor.height} fill="none" stroke="rgba(120,170,255,0.18)" stroke-width="0.12" stroke-dasharray="0.8 0.6" rx="0.5" />

      {#each rooms as r (r.id)}
        {@const sel = isSel('room', r.id)}
        {@const hover = hoverRoom === r.id}
        <g
          class="room"
          class:corridor={r.kind === 'corridor'}
          role="button"
          tabindex="-1"
          aria-label="{r.number} {r.name}"
          onpointerdown={(e) => onRoomDown(e, r)}
          ondragover={(e) => {
            e.preventDefault();
            hoverRoom = r.id;
          }}
          ondragleave={() => (hoverRoom = hoverRoom === r.id ? null : hoverRoom)}
          ondrop={(e) => dropRole(e, { room: r.id })}
        >
          <rect
            x={r.x}
            y={r.y}
            width={r.w}
            height={r.h}
            fill={hover ? 'rgba(224,168,62,0.22)' : roomFill(r)}
            stroke={sel ? '#f5c46b' : hover ? '#f5c46b' : roleNeeds?.rooms.has(r.id) ? roleNeeds.color : 'rgba(140,185,255,0.55)'}
            stroke-width={sel || hover ? 0.32 : 0.2}
          />
          {#if r.kind !== 'corridor' || r.w > 20}
            <text x={r.x + r.w / 2} y={r.y + r.h / 2 - (r.w >= labelSize * 4 && r.h >= labelSize * 3 ? labelSize * 0.25 : -labelSize * 0.35)} class="rnum" font-size={labelSize}>{r.number}</text>
            {#if r.w >= labelSize * 4 && r.h >= labelSize * 3}
              <text x={r.x + r.w / 2} y={r.y + r.h / 2 + labelSize * 1.0} class="rname" font-size={labelSize * 0.72}>{fitName(r.name, r.w)}</text>
            {/if}
          {/if}
          {#if overlay === 'roles' && !roleNeeds}
            {#each (roleDots.get(r.id) ?? []).slice(0, 6) as c, i (i)}
              <circle cx={r.x + 1.2 + i * 1.25} cy={r.y + 1.2} r="0.45" fill={c} />
            {/each}
          {/if}
          {#if sel && editable}
            <rect class="handle" role="button" tabindex="-1" aria-label="Resize room" x={r.x + r.w - 0.7} y={r.y + r.h - 0.7} width="1.4" height="1.4" rx="0.25" onpointerdown={(e) => onResizeDown(e, r)} />
          {/if}
        </g>
      {/each}

      {#each doors as d (d.id)}
        {@const s = swing(d)}
        {@const col = doorColor(d)}
        {@const node = sys ? doorNode(d.id) : undefined}
        {@const hot = overlay === 'exposure' && exposed.has(d.id)}
        <g
          class="door"
          class:hot
          role="button"
          tabindex="-1"
          aria-label="Door {d.number}"
          onpointerdown={(e) => onDoorDown(e, d)}
          ondragover={(e) => {
            e.preventDefault();
            hoverDoor = d.id;
          }}
          ondragleave={() => (hoverDoor = hoverDoor === d.id ? null : hoverDoor)}
          ondrop={(e) => dropRole(e, { door: d.id })}
        >
          {#if hot}
            <circle cx={d.x} cy={d.y} r="3.6" fill="url(#glow-red)" class="pulse" />
          {:else if overlay === 'exposure' && closed && exposed.size === 0}
            <circle cx={d.x} cy={d.y} r="2.4" fill="url(#glow-green)" />
          {/if}
          <g transform="translate({d.x} {d.y}) rotate({d.orientation === 'vertical' ? 90 : 0})">
            <rect x="-1.6" y="-0.42" width="3.2" height="0.84" fill="#0a1426" />
            <path d="M -1.5 0 L -1.5 {3 * s} A 3 3 0 0 {s > 0 ? 0 : 1} 1.5 0" fill="none" stroke={col} stroke-width="0.14" stroke-opacity="0.75" />
            <line x1="-1.6" y1="0" x2="1.6" y2="0" stroke={col} stroke-width={d.exterior ? 0.42 : 0.3} />
          </g>
          <circle cx={d.x} cy={d.y} r={isSel('door', d.id) || hoverDoor === d.id ? 0.95 : 0.72} fill={col} stroke={isSel('door', d.id) ? '#fff' : '#0a1426'} stroke-width="0.18" />
          {#if overlay === 'tiers' && node}
            {@const fs = Math.max(0.9, labelSize * 0.62)}
            {@const off = 1.2 + fs * 0.9}
            <g transform="translate({d.x + (d.orientation === 'vertical' ? (off + node.symbol.length * fs * 0.32) * -swing(d) : 0)} {d.y + (d.orientation === 'horizontal' ? -off * swing(d) : 0)})">
              <rect x={-(node.symbol.length * fs * 0.33 + fs * 0.4)} y={-fs * 0.72} width={node.symbol.length * fs * 0.66 + fs * 0.8} height={fs * 1.44} rx={fs * 0.35} fill={col} />
              <text class="sym" font-size={fs}>{node.symbol}</text>
            </g>
          {/if}
        </g>
      {/each}

      {#if draft}
        <rect x={draft.x} y={draft.y} width={draft.w} height={draft.h} fill="rgba(224,168,62,0.12)" stroke="#f5c46b" stroke-width="0.2" stroke-dasharray="0.6 0.4" />
      {/if}
    </svg>
  {/if}
</div>

<style>
  .plan {
    position: relative;
    width: 100%;
    height: 100%;
    background: radial-gradient(1200px 700px at 50% 40%, #0e2142 0%, #0a1730 55%, #08122a 100%);
    overflow: hidden;
    user-select: none;
    touch-action: none;
  }
  svg {
    width: 100%;
    height: 100%;
    display: block;
  }
  .room {
    cursor: inherit;
  }
  .rnum {
    fill: #dbe7ff;
    font-weight: 700;
    text-anchor: middle;
    font-family: var(--font);
    pointer-events: none;
  }
  .rname {
    fill: #9fb3d6;
    text-anchor: middle;
    font-family: var(--font);
    pointer-events: none;
  }
  .corridor .rnum {
    fill: #5d7299;
  }
  .handle {
    fill: #f5c46b;
    stroke: #0a1426;
    stroke-width: 0.15;
    cursor: nwse-resize;
  }
  .door {
    cursor: pointer;
  }
  .sym {
    fill: #0b1020;
    font-family: var(--mono);
    font-weight: 800;
    text-anchor: middle;
    dominant-baseline: central;
    pointer-events: none;
  }
  .pulse {
    transform-box: fill-box;
    transform-origin: center;
    animation: pulse 1.6s ease-in-out infinite;
  }
  @keyframes pulse {
    0%, 100% { opacity: 0.55; transform: scale(0.8); }
    50% { opacity: 1; transform: scale(1.15); }
  }
</style>
