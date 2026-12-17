<script lang="ts">
  import { store, branchColor, maskBitting, newId } from '../lib/store.svelte';
  import { call } from '../lib/engine';
  import type { DoorAccess, RoomKind, Hardware } from '../lib/types';
  import Icon from './Icon.svelte';

  const KINDS: RoomKind[] = ['classroom', 'office', 'admin', 'clinic', 'library', 'lab', 'assembly', 'kitchen', 'storage', 'mechanical', 'electrical', 'restroom', 'corridor', 'other'];
  const HARDWARE: Hardware[] = ['cylindrical', 'mortise', 'rim', 'sfic', 'padlock', 'other'];

  const p = $derived(store.project!);
  const sel = $derived(store.selection);
  const room = $derived(sel?.kind === 'room' ? p.rooms.find((r) => r.id === sel.id) : undefined);
  const door = $derived(sel?.kind === 'door' ? p.doors.find((d) => d.id === sel.id) : undefined);
  const role = $derived(sel?.kind === 'role' ? p.roles.find((r) => r.id === sel.id) : undefined);
  const floor = $derived(p.floors.find((f) => f.id === store.floorId));

  let access = $state<DoorAccess | null>(null);
  $effect(() => {
    const id = door?.id;
    const sys = p.system;
    access = null;
    if (!id || !sys) return;
    void call<DoorAccess>('doorAccess', { project: store.snapshot(), doorId: id }).then((a) => {
      if (store.selection?.kind === 'door' && store.selection.id === id) access = a;
    });
  });

  const cylNode = $derived(door && p.system ? store.node(p.system.cylinders.find((c) => c.doorId === door.id)?.nodeId) : undefined);

  function edit() {
    store.touch();
  }
  function begin() {
    store.checkpoint();
  }

  function removeRoleRoom(roleId: string, roomId: string) {
    const r = store.role(roleId);
    if (!r) return;
    store.checkpoint();
    r.rooms = r.rooms.filter((x) => x !== roomId);
    store.touch();
  }
  function removeRoleDoor(roleId: string, doorId: string) {
    const r = store.role(roleId);
    if (!r) return;
    store.checkpoint();
    r.doors = r.doors.filter((x) => x !== doorId);
    store.touch();
  }
  function deleteRole(id: string) {
    store.checkpoint();
    p.roles = p.roles.filter((r) => r.id !== id);
    for (const person of p.people) person.roleIds = person.roleIds.filter((r) => r !== id);
    store.selection = null;
    store.touch();
  }
  function deleteSelected() {
    if (!sel) return;
    const gone = sel.kind === 'room' ? new Set(p.doors.filter((d) => d.roomId === sel.id).map((d) => d.id)) : new Set([sel.id]);
    store.checkpoint();
    if (sel.kind === 'room') p.rooms = p.rooms.filter((r) => r.id !== sel.id);
    p.doors = p.doors.filter((d) => !gone.has(d.id));
    for (const r of p.roles) {
      r.doors = r.doors.filter((x) => !gone.has(x));
      if (sel.kind === 'room') r.rooms = r.rooms.filter((x) => x !== sel.id);
    }
    if (p.system) p.system.cylinders = p.system.cylinders.filter((c) => !gone.has(c.doorId));
    store.selection = null;
    store.touch();
  }
  async function keyDoor(nodeId: string) {
    if (!door) return;
    await store.attempt(() => store.exec('keyDoor', { doorId: door.id, nodeId }), 'Cylinder keyed');
  }
  async function newChangeKey(parentId: string) {
    if (!door) return;
    const doorId = door.id;
    await store.attempt(async () => {
      const r = await store.exec<{ project: never; id: string }>('addKey', { parentId, name: store.doorLabel(doorId) });
      await store.exec('keyDoor', { doorId, nodeId: r.id });
    }, 'New change key cut into the system');
  }
  function addFloor() {
    store.checkpoint();
    const id = newId('f');
    p.floors.push({ id, name: `Floor ${p.floors.length + 1}`, building: floor?.building ?? 'Main', level: p.floors.length + 1, width: 120, height: 80 });
    store.floorId = id;
    store.touch();
  }
  const masters = $derived(p.system ? p.system.nodes.filter((n) => n.level < p.system!.levels.length) : []);
  const roomRoles = $derived(room ? p.roles.filter((r) => r.rooms.includes(room.id)) : []);
  const doorRoles = $derived(door ? p.roles.filter((r) => store.roleDoors(r.id).has(door.id)) : []);
  const roleKeys = $derived(role && p.system ? (p.system.roleKeys.find((k) => k.roleId === role.id)?.nodeIds ?? []) : []);
</script>

<div class="inspector">
  {#if room}
    <div class="eyebrow">Room</div>
    <label class="field">Name<input class="input" value={room.name} onfocus={begin} oninput={(e) => { room.name = e.currentTarget.value; edit(); }} /></label>
    <div class="row">
      <label class="field grow">Number<input class="input" value={room.number} onfocus={begin} oninput={(e) => { room.number = e.currentTarget.value; edit(); }} /></label>
      <label class="field grow">Use
        <select class="select" value={room.kind} onchange={(e) => { begin(); room.kind = e.currentTarget.value as RoomKind; edit(); }}>
          {#each KINDS as k (k)}<option value={k}>{k}</option>{/each}
        </select>
      </label>
    </div>
    <div class="row tiny muted">{room.w} × {room.h} ft · drag the corner handle to resize</div>
    <div class="divider"></div>
    <div class="eyebrow">Roles that need this room</div>
    <div class="row wrap">
      {#each roomRoles as r (r.id)}
        <span class="chip"><span class="dot" style:background={r.color}></span>{r.name}<button class="x" title="Remove" onclick={() => removeRoleRoom(r.id, room.id)}><Icon name="x" size={12} /></button></span>
      {:else}
        <span class="muted small">Drag a role from the left onto this room.</span>
      {/each}
    </div>
    <div class="eyebrow">Doors</div>
    <div class="stack tight">
      {#each p.doors.filter((d) => d.roomId === room.id) as d (d.id)}
        <button class="btn sm ghost left" onclick={() => (store.selection = { kind: 'door', id: d.id })}><Icon name="door" size={14} /> {d.number || d.id} {d.exterior ? '· exterior' : ''}</button>
      {:else}
        <span class="muted small">Use the door tool and click a wall.</span>
      {/each}
    </div>
    <button class="btn danger sm" onclick={deleteSelected}><Icon name="trash" size={14} /> Delete room</button>
  {:else if door}
    <div class="eyebrow">Door</div>
    <div class="row">
      <label class="field grow">Number<input class="input" value={door.number} onfocus={begin} oninput={(e) => { door.number = e.currentTarget.value; edit(); }} /></label>
      <label class="field grow">Name<input class="input" value={door.name} placeholder="optional" onfocus={begin} oninput={(e) => { door.name = e.currentTarget.value; edit(); }} /></label>
    </div>
    <div class="row">
      <label class="field grow">Hardware
        <select class="select" value={door.hardware} onchange={(e) => { begin(); door.hardware = e.currentTarget.value as Hardware; edit(); }}>
          {#each HARDWARE as h (h)}<option value={h}>{h}</option>{/each}
        </select>
      </label>
      <label class="field grow">Keyed alike tag<input class="input" value={door.keyedAlike ?? ''} placeholder="e.g. RR" onfocus={begin} oninput={(e) => { door.keyedAlike = e.currentTarget.value || null; edit(); }} /></label>
    </div>
    <div class="row wrap">
      <label class="check"><input type="checkbox" checked={door.exterior} onchange={(e) => { begin(); door.exterior = e.currentTarget.checked; edit(); }} /> Exterior</label>
      <label class="check"><input type="checkbox" checked={door.critical} onchange={(e) => { begin(); door.critical = e.currentTarget.checked; edit(); }} /> Safety-critical</label>
    </div>
    <label class="field">Secures room
      <select class="select" value={door.roomId ?? ''} onchange={(e) => { begin(); door.roomId = e.currentTarget.value || null; edit(); }}>
        <option value="">— building / none —</option>
        {#each p.rooms.filter((r) => r.floorId === door.floorId) as r (r.id)}<option value={r.id}>{r.number} {r.name}</option>{/each}
      </select>
    </label>
    {#if doorRoles.length}
      <div class="eyebrow">Needed by</div>
      <div class="row wrap">
        {#each doorRoles as r (r.id)}
          <span class="chip"><span class="dot" style:background={r.color}></span>{r.name}{#if r.doors.includes(door.id)}<button class="x" title="Remove" onclick={() => removeRoleDoor(r.id, door.id)}><Icon name="x" size={12} /></button>{/if}</span>
        {/each}
      </div>
    {/if}
    {#if p.system}
      <div class="divider"></div>
      <div class="eyebrow">Cylinder</div>
      {#if cylNode}
        <div class="row">
          <span class="symbol" style:background={branchColor(store.branchIndex(cylNode.id))}>{cylNode.symbol}</span>
          <span class="small grow">{cylNode.name}</span>
        </div>
      {:else}
        <p class="small" style="color:var(--warn)">Not keyed into the system yet.</p>
      {/if}
      <div class="row">
        <select class="select grow" onchange={(e) => { const v = e.currentTarget.value; e.currentTarget.value = ''; if (v.startsWith('new:')) void newChangeKey(v.slice(4)); else if (v) void keyDoor(v); }}>
          <option value="">{cylNode ? 'Re-key to…' : 'Key this door to…'}</option>
          <optgroup label="New change key under">
            {#each masters as n (n.id)}<option value="new:{n.id}">{n.symbol} · {n.name}</option>{/each}
          </optgroup>
          <optgroup label="Existing key">
            {#each p.system.nodes as n (n.id)}<option value={n.id}>{n.symbol} · {n.name}</option>{/each}
          </optgroup>
        </select>
      </div>
      {#if access}
        <div class="eyebrow">Opened by</div>
        <div class="row wrap">
          {#each access.keys as k (k.nodeId)}
            <span class="symbol" class:bad={!k.intended} title={k.intended ? k.name : `Unintended: ${k.name}`} style:background={k.intended ? branchColor(store.branchIndex(k.nodeId)) : 'var(--danger)'}>{k.symbol}</span>
          {/each}
        </div>
        <div class="stack tight">
          {#each access.people as h (h.copyId)}
            <div class="row small">
              <span class="mono">{h.stamp}</span>
              <span class="grow muted">{h.holder ?? (h.status === 'in-stock' ? 'in stock' : h.status)}</span>
              {#if h.status === 'lost' || h.status === 'stolen'}<span class="badge error">{h.status}</span>{/if}
            </div>
          {/each}
        </div>
        {#if access.pins && store.reveal}
          <div class="eyebrow">Pinning (bottom + masters)</div>
          <div class="pins">
            {#each access.pins as s (s.chamber)}
              <div class="pin" title="Chamber {s.chamber}: shear at {s.shear.join(', ')}">
                <span class="tiny muted">{s.chamber}</span>
                <span class="mono">{s.bottom}{#each s.masters as m, i (i)}<span class="m">+{m}</span>{/each}</span>
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    {/if}
    <button class="btn danger sm" onclick={deleteSelected}><Icon name="trash" size={14} /> Delete door</button>
  {:else if role}
    <div class="eyebrow">Role</div>
    <div class="row">
      <input type="color" class="swatch" value={role.color || '#e0a83e'} onfocus={begin} oninput={(e) => { role.color = e.currentTarget.value; edit(); }} />
      <input class="input grow" value={role.name} onfocus={begin} oninput={(e) => { role.name = e.currentTarget.value; edit(); }} />
    </div>
    <label class="check"><input type="checkbox" checked={role.emergency} onchange={(e) => { begin(); role.emergency = e.currentTarget.checked; edit(); }} /> Emergency responders (must open every interior door)</label>
    <label class="field">Notes<textarea class="input" rows="2" value={role.notes} onfocus={begin} oninput={(e) => { role.notes = e.currentTarget.value; edit(); }}></textarea></label>
    <div class="eyebrow">Needs {store.roleDoors(role.id).size} doors</div>
    <div class="row wrap">
      {#each role.rooms as rid (rid)}
        {@const r = store.room(rid)}
        {#if r}<span class="chip">{r.number} {r.name}<button class="x" title="Remove" onclick={() => removeRoleRoom(role.id, rid)}><Icon name="x" size={12} /></button></span>{/if}
      {/each}
      {#each role.doors as did (did)}
        <span class="chip"><Icon name="door" size={12} />{store.doorLabel(did)}<button class="x" title="Remove" onclick={() => removeRoleDoor(role.id, did)}><Icon name="x" size={12} /></button></span>
      {/each}
      {#if !role.rooms.length && !role.doors.length}<span class="muted small">Drag this role onto rooms or doors on the plan.</span>{/if}
    </div>
    {#if roleKeys.length}
      <div class="eyebrow">Recommended keys</div>
      <div class="row wrap">
        {#each roleKeys as k (k)}
          {@const n = store.node(k)}
          {#if n}<span class="symbol" style:background={branchColor(store.branchIndex(n.id))} title={n.name}>{n.symbol}</span>{/if}
        {/each}
        {#if roleKeys.length > 1}<span class="tiny muted">Overlaps another role, so it carries {roleKeys.length} keys.</span>{/if}
      </div>
      {#if roleKeys.length === 1}
        {@const n = store.node(roleKeys[0])}
        {#if n}<p class="tiny muted">Bitting {maskBitting(n.bitting, store.reveal)}</p>{/if}
      {/if}
    {/if}
    <button class="btn danger sm" onclick={() => deleteRole(role.id)}><Icon name="trash" size={14} /> Delete role</button>
  {:else if floor}
    <div class="eyebrow">Floor</div>
    <label class="field">Name<input class="input" value={floor.name} onfocus={begin} oninput={(e) => { floor.name = e.currentTarget.value; edit(); }} /></label>
    <div class="row">
      <label class="field grow">Width (ft)<input class="input" type="number" min="20" value={floor.width} onfocus={begin} oninput={(e) => { floor.width = Math.max(20, +e.currentTarget.value || 20); edit(); }} /></label>
      <label class="field grow">Depth (ft)<input class="input" type="number" min="20" value={floor.height} onfocus={begin} oninput={(e) => { floor.height = Math.max(20, +e.currentTarget.value || 20); edit(); }} /></label>
    </div>
    <div class="stats">
      <div><b>{p.rooms.filter((r) => r.floorId === floor.id).length}</b><span>rooms</span></div>
      <div><b>{p.doors.filter((d) => d.floorId === floor.id).length}</b><span>doors</span></div>
      <div><b>{p.roles.length}</b><span>roles</span></div>
    </div>
    <div class="tips small muted">
      <p><span class="kbd">R</span> room tool: drag to draw · <span class="kbd">D</span> door tool: click a wall · <span class="kbd">V</span> select · <span class="kbd">Space</span>+drag pans · wheel zooms · <span class="kbd">Del</span> deletes.</p>
    </div>
    <button class="btn sm" onclick={addFloor}><Icon name="layers" size={14} /> Add floor</button>
  {/if}
</div>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    overflow: auto;
    height: 100%;
  }
  .x {
    border: 0;
    background: transparent;
    color: var(--muted);
    padding: 0;
    display: flex;
    cursor: pointer;
  }
  .x:hover {
    color: var(--text);
  }
  .left {
    justify-content: flex-start;
  }
  .swatch {
    width: 34px;
    height: 32px;
    padding: 0;
    border: 1px solid var(--line-2);
    border-radius: 7px;
    background: none;
    cursor: pointer;
  }
  .symbol.bad {
    color: #fff;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .stats div {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 9px;
    padding: 10px;
    display: flex;
    flex-direction: column;
  }
  .stats b {
    font-size: 20px;
  }
  .stats span {
    color: var(--muted);
    font-size: 12px;
  }
  .tips p {
    line-height: 1.9;
  }
  .pins {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .pin {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 4px 8px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--panel);
  }
  .m {
    color: var(--brass-2);
  }
</style>
