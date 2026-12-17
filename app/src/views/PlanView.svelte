<script lang="ts">
  import { store } from '../lib/store.svelte';
  import FloorPlan, { type Tool, type Overlay } from '../components/FloorPlan.svelte';
  import RolePalette from '../components/RolePalette.svelte';
  import Inspector from '../components/Inspector.svelte';
  import Icon from '../components/Icon.svelte';

  let tool = $state<Tool>('select');
  let overlay = $state<Overlay>('roles');
  let plan: ReturnType<typeof FloorPlan> | undefined = $state();

  const p = $derived(store.project!);
  const focusRole = $derived(store.selection?.kind === 'role' ? store.selection.id : null);
  const unkeyed = $derived(p.system ? p.doors.filter((d) => !p.system!.cylinders.some((c) => c.doorId === d.id)).length : 0);

  $effect(() => {
    if (!p.floors.some((f) => f.id === store.floorId)) store.floorId = p.floors[0]?.id ?? '';
  });

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) return;
    const map: Record<string, Tool> = { v: 'select', r: 'room', d: 'door', h: 'pan' };
    const t = map[e.key.toLowerCase()];
    if (t) tool = t;
    if (e.key === 'Escape') {
      store.selection = null;
      tool = 'select';
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="view">
  <div class="toolbar">
    <div class="tabs floors">
      {#each p.floors as f (f.id)}
        <button class:active={store.floorId === f.id} onclick={() => (store.floorId = f.id)}>{f.name}</button>
      {/each}
    </div>
    <div class="tools" role="toolbar" aria-label="Drawing tools">
      <button class:active={tool === 'select'} title="Select and move (V)" onclick={() => (tool = 'select')}><Icon name="cursor" size={16} /></button>
      <button class:active={tool === 'room'} title="Draw room (R)" onclick={() => (tool = 'room')}><Icon name="room" size={16} /></button>
      <button class:active={tool === 'door'} title="Place door on a wall (D)" onclick={() => (tool = 'door')}><Icon name="door" size={16} /></button>
      <button class:active={tool === 'pan'} title="Pan (H or Space)" onclick={() => (tool = 'pan')}><Icon name="hand" size={16} /></button>
      <span class="sep"></span>
      <button title="Fit to floor" onclick={() => plan?.fit()}><Icon name="fit" size={16} /></button>
    </div>
    <div class="grow"></div>
    {#if unkeyed > 0}
      <span class="badge warn">{unkeyed} door{unkeyed === 1 ? '' : 's'} not keyed</span>
    {/if}
    <div class="tabs">
      <button class:active={overlay === 'roles'} onclick={() => (overlay = 'roles')}>Roles</button>
      <button class:active={overlay === 'tiers'} onclick={() => (overlay = 'tiers')} disabled={!p.system}>Key tiers</button>
    </div>
  </div>

  <div class="body">
    <div class="side left"><RolePalette /></div>
    <div class="canvas">
      {#if store.floorId}
        <FloorPlan bind:this={plan} floorId={store.floorId} bind:tool {overlay} {focusRole} />
      {/if}
      {#if p.rooms.length === 0}
        <div class="coach card">
          <Icon name="room" size={20} />
          <div>
            <b>Draw your building.</b>
            <p class="small muted">Press <span class="kbd">R</span> and drag to draw rooms, then <span class="kbd">D</span> and click walls to add doors.</p>
          </div>
        </div>
      {:else if !p.system && p.roles.some((r) => r.rooms.length || r.doors.length)}
        <button class="coach card cta" onclick={() => (store.view = 'tiers')}>
          <Icon name="tiers" size={20} />
          <div><b>Ready for tiers.</b><p class="small muted">Let Keytier propose the master key hierarchy.</p></div>
          <Icon name="arrow-right" size={18} />
        </button>
      {/if}
    </div>
    <div class="side right"><Inspector /></div>
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
    background: var(--bg-2);
  }
  .floors {
    max-width: 40%;
    overflow: auto;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--bg);
  }
  .tools button {
    width: 32px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .tools button:hover {
    background: var(--panel-2);
  }
  .tools button.active {
    background: var(--brass);
    color: var(--brass-ink);
  }
  .sep {
    width: 1px;
    height: 18px;
    background: var(--line-2);
    margin: 0 4px;
  }
  .tabs button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 250px 1fr 320px;
  }
  .side {
    min-height: 0;
    background: var(--bg-2);
  }
  .left {
    border-right: 1px solid var(--line);
  }
  .right {
    border-left: 1px solid var(--line);
  }
  .canvas {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .coach {
    position: absolute;
    left: 50%;
    bottom: 22px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    background: rgba(17, 26, 47, 0.92);
    backdrop-filter: blur(6px);
    box-shadow: var(--shadow);
    text-align: left;
  }
  .coach :global(svg) {
    color: var(--brass-2);
    flex: none;
  }
  .cta {
    cursor: pointer;
    border-color: rgba(224, 168, 62, 0.5);
  }
  .cta:hover {
    background: var(--panel-2);
  }
</style>
