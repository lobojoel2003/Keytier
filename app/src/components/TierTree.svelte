<script lang="ts">
  import { store, branchColor, maskBitting } from '../lib/store.svelte';
  import type { KeySystem, KeyNode } from '../lib/types';

  let { system, preview = false }: { system: KeySystem; preview?: boolean } = $props();

  let collapsed = $state<Record<string, boolean>>({});

  const children = $derived.by(() => {
    const m = new Map<string, KeyNode[]>();
    for (const n of system.nodes) if (n.parent) m.set(n.parent, [...(m.get(n.parent) ?? []), n]);
    return m;
  });
  const roleName = $derived(new Map(store.project!.roles.map((r) => [r.id, r] as const)));
  const nodeRoles = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const rk of system.roleKeys) for (const id of rk.nodeIds) m.set(id, [...(m.get(id) ?? []), rk.roleId]);
    return m;
  });
  const copies = $derived.by(() => {
    const m = new Map<string, number>();
    for (const c of store.project!.copies) if (c.status === 'issued') m.set(c.nodeId, (m.get(c.nodeId) ?? 0) + 1);
    return m;
  });
  const doorsKeyed = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const c of system.cylinders) m.set(c.nodeId, [...(m.get(c.nodeId) ?? []), c.doorId]);
    return m;
  });
  const opens = (id: string) => (preview ? countBelow(id) : (store.access[id]?.length ?? countBelow(id)));
  function countBelow(id: string): number {
    let n = doorsKeyed.get(id)?.length ?? 0;
    for (const c of children.get(id) ?? []) n += countBelow(c.id);
    return n;
  }
  const levelIndex = (n: KeyNode) => system.nodes.filter((x) => x.level === 1).findIndex((x) => x.id === n.id);
  function color(n: KeyNode): string {
    if (n.level === 0) return '#e0a83e';
    let cur: KeyNode | undefined = n;
    while (cur && cur.level > 1) cur = system.nodes.find((x) => x.id === cur!.parent);
    return cur ? branchColor(levelIndex(cur)) : '#e0a83e';
  }
  const tierName = (level: number) => (level === 0 ? 'Top master' : (system.levels[level - 1]?.name ?? ''));
</script>

{#snippet branch(n: KeyNode, depth: number)}
  {@const kids = children.get(n.id) ?? []}
  {@const isLeaf = kids.length === 0}
  <div class="node" class:leaf={isLeaf} class:reserved={n.reserved} style:--c={color(n)} style:--d={depth}>
    {#if !isLeaf}
      <button class="tog" aria-label={collapsed[n.id] ? 'Expand' : 'Collapse'} onclick={() => (collapsed[n.id] = !collapsed[n.id])}>{collapsed[n.id] ? '+' : '–'}</button>
    {:else}
      <span class="tog spacer"></span>
    {/if}
    <span class="symbol" style:background={color(n)}>{n.symbol}</span>
    <div class="info grow">
      <div class="nm">{n.name}{#if n.reserved}<span class="tiny muted"> · reserved</span>{/if}</div>
      <div class="meta">
        <span class="tiny muted">{tierName(n.level)}</span>
        {#each nodeRoles.get(n.id) ?? [] as rid (rid)}
          {@const r = roleName.get(rid)}
          {#if r}<span class="rchip" style:--rc={r.color}>{r.name}</span>{/if}
        {/each}
      </div>
    </div>
    <span class="mono bit" title={store.reveal ? 'Bitting' : 'Bittings hidden — toggle "Reveal bittings"'}>{maskBitting(n.bitting, store.reveal)}</span>
    <span class="num" title="Doors this key opens">{opens(n.id)}<small>doors</small></span>
    <span class="num" title="Copies issued">{copies.get(n.id) ?? 0}<small>issued</small></span>
  </div>
  {#if !collapsed[n.id]}
    <div class="kids" style:--c={color(n)}>
      {#each kids as k (k.id)}{@render branch(k, depth + 1)}{/each}
    </div>
  {/if}
{/snippet}

<div class="tree">
  {#if system.nodes[0]}{@render branch(system.nodes[0], 0)}{/if}
</div>

<style>
  .tree {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .kids {
    margin-left: 22px;
    padding-left: 14px;
    border-left: 1px dashed color-mix(in srgb, var(--c) 45%, transparent);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .node {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 12px 7px 8px;
    border-radius: 9px;
    background: var(--panel);
    border: 1px solid var(--line);
    position: relative;
    box-shadow: inset 3px 0 0 var(--c);
  }
  .node.leaf {
    background: color-mix(in srgb, var(--panel) 80%, transparent);
  }
  .node.reserved {
    opacity: 0.72;
    border-style: dashed;
  }
  .tog {
    width: 20px;
    height: 20px;
    border-radius: 5px;
    border: 1px solid var(--line-2);
    background: var(--bg-2);
    color: var(--muted);
    cursor: pointer;
    display: grid;
    place-items: center;
    font-size: 12px;
    line-height: 1;
    flex: none;
  }
  .tog.spacer {
    border-color: transparent;
    background: none;
  }
  .nm {
    font-weight: 600;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .rchip {
    font-size: 10.5px;
    padding: 0 6px;
    border-radius: 99px;
    border: 1px solid color-mix(in srgb, var(--rc) 55%, transparent);
    color: color-mix(in srgb, var(--rc) 70%, white);
    background: color-mix(in srgb, var(--rc) 14%, transparent);
  }
  .bit {
    color: var(--text-2);
    letter-spacing: 0.12em;
    min-width: 76px;
    text-align: right;
  }
  .num {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    min-width: 44px;
    font-weight: 700;
    font-size: 13px;
    line-height: 1.1;
  }
  .num small {
    font-weight: 500;
    font-size: 10px;
    color: var(--muted);
  }
</style>
