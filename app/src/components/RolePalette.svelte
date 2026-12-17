<script lang="ts">
  import { store, newId } from '../lib/store.svelte';
  import Icon from './Icon.svelte';

  const COLORS = ['#0ea5e9', '#22c55e', '#f59e0b', '#8b5cf6', '#ec4899', '#14b8a6', '#ef4444', '#a3e635', '#f97316', '#64748b'];
  const p = $derived(store.project!);
  const heads = $derived.by(() => {
    const m = new Map<string, number>();
    for (const person of p.people) if (person.active) for (const r of person.roleIds) m.set(r, (m.get(r) ?? 0) + 1);
    return m;
  });

  function addRole() {
    store.checkpoint();
    const id = newId('role');
    p.roles.push({ id, name: `Role ${p.roles.length + 1}`, color: COLORS[p.roles.length % COLORS.length], emergency: false, rooms: [], doors: [], notes: '' });
    store.selection = { kind: 'role', id };
    store.touch();
  }

  function dragStart(e: DragEvent, id: string) {
    e.dataTransfer?.setData('application/x-keytier-role', id);
    e.dataTransfer?.setData('text/plain', store.role(id)?.name ?? id);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copy';
  }
</script>

<div class="palette">
  <div class="row between head">
    <h3>Roles</h3>
    <button class="btn sm" onclick={addRole}><Icon name="plus" size={14} /> Role</button>
  </div>
  <p class="tiny muted hint">Drag a role onto rooms or doors it needs. Keytier turns overlapping needs into tiers.</p>
  <div class="list">
    {#each p.roles as r (r.id)}
      {@const sel = store.selection?.kind === 'role' && store.selection.id === r.id}
      <div
        class="role"
        class:sel
        draggable="true"
        role="button"
        tabindex="0"
        ondragstart={(e) => dragStart(e, r.id)}
        onclick={() => (store.selection = sel ? null : { kind: 'role', id: r.id })}
        onkeydown={(e) => e.key === 'Enter' && (store.selection = { kind: 'role', id: r.id })}
      >
        <span class="dot" style:background={r.color || '#e0a83e'}></span>
        <div class="grow">
          <div class="nm">{r.name}</div>
          <div class="tiny muted">{store.roleDoors(r.id).size} doors · {heads.get(r.id) ?? 0} people</div>
        </div>
        {#if r.emergency}<span title="Emergency access role" class="em"><Icon name="shield" size={15} /></span>{/if}
        <span class="grip" aria-hidden="true">⋮⋮</span>
      </div>
    {:else}
      <p class="muted small">No roles yet. Add one, then drag it onto the plan.</p>
    {/each}
  </div>
</div>

<style>
  .palette {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 12px;
    height: 100%;
    min-height: 0;
  }
  .head {
    padding: 0 4px;
  }
  .hint {
    padding: 0 4px 4px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: auto;
    min-height: 0;
    padding-right: 2px;
  }
  .role {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: var(--panel);
    cursor: grab;
    transition: border-color 0.12s, background 0.12s;
  }
  .role:hover {
    border-color: var(--line-2);
    background: var(--panel-2);
  }
  .role.sel {
    border-color: rgba(224, 168, 62, 0.6);
    background: rgba(224, 168, 62, 0.07);
  }
  .role:active {
    cursor: grabbing;
  }
  .nm {
    font-weight: 600;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .em {
    color: #ff8a87;
    display: flex;
  }
  .grip {
    color: var(--line-2);
    letter-spacing: -2px;
    font-size: 12px;
  }
</style>
