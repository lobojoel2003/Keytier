<script lang="ts">
  import { store, branchColor, money } from '../lib/store.svelte';
  import { call } from '../lib/engine';
  import { dialogs } from '../lib/dialogs.svelte';
  import { found, reportMissing } from '../lib/keyActions';
  import type { Exposure, RekeyPlan } from '../lib/types';
  import ViewHeader from '../components/ViewHeader.svelte';
  import FloorPlan from '../components/FloorPlan.svelte';
  import Icon from '../components/Icon.svelte';

  const p = $derived(store.project!);
  const missing = $derived(p.copies.filter((c) => c.status === 'lost' || c.status === 'stolen'));
  const candidates = $derived(p.copies.filter((c) => c.status === 'issued' || c.status === 'in-stock'));
  let exposure = $state<Exposure | null>(null);
  let plans = $state<RekeyPlan[]>([]);
  let counts = $state<Record<string, number>>({});
  let open = $state<string | null>(null);
  let floorId = $state('');
  let pick = $state('');
  let justClosed = $state(false);

  $effect(() => {
    if (!store.lostCopy || !missing.some((c) => c.id === store.lostCopy)) store.lostCopy = missing[0]?.id ?? null;
  });

  // Exposure counts for the list.
  $effect(() => {
    void p.audit.length;
    const project = store.snapshot();
    const ids = missing.map((c) => c.id);
    void Promise.all(ids.map((id) => call<Exposure>('exposure', { project, copyId: id }).then((e) => [id, e.doors.length] as const))).then(
      (pairs) => (counts = Object.fromEntries(pairs)),
    );
  });

  $effect(() => {
    const id = store.lostCopy;
    void p.audit.length;
    exposure = null;
    plans = [];
    if (!id) return;
    const project = store.snapshot();
    void call<Exposure>('exposure', { project, copyId: id }).then((e) => {
      exposure = e;
      const firstDoor = e.doors.map((d) => store.door(d)).find(Boolean);
      floorId = firstDoor?.floorId ?? store.floorId ?? p.floors[0]?.id ?? '';
    });
    void call<RekeyPlan[]>('rekeyPlans', { project, copyId: id }).then((x) => {
      plans = x;
      open = x[0]?.id ?? null;
    });
  });

  const exposed = $derived(new Set(exposure?.doors ?? []));
  const copy = $derived(store.lostCopy ? store.copy(store.lostCopy) : undefined);
  const holders = $derived(new Set(p.copies.filter((c) => c.nodeId === copy?.nodeId && c.status === 'issued').map((c) => c.holderId)).size);

  async function apply(plan: RekeyPlan) {
    const ok = await dialogs.confirm({
      title: 'Apply this rekey?',
      body: `${plan.title}\n\n${plan.summary}\nEstimated ${money(plan.cost, plan.currency)}.\n\nKeytier records the new bittings; recut keys show as "recut needed" in the register until you recut them.`,
      confirm: 'Apply rekey',
    });
    if (!ok || !store.lostCopy) return;
    const res = await store.attempt(() => store.exec('applyRekey', { copyId: store.lostCopy, planId: plan.id }));
    if (res) {
      justClosed = true;
      store.toast(`Gap closed — ${exposure?.stamp ?? 'the key'} no longer opens any door`);
      setTimeout(() => (justClosed = false), 6000);
    }
  }

  function chamberText(xs: number[]) {
    return store.reveal ? xs.join('/') : xs.map(() => '•').join('/');
  }
</script>

<div class="view">
  <ViewHeader title="Lost keys" subtitle="What a missing key still opens, and the smallest rekey that closes the gap">
    {#snippet actions()}
      <label class="check small"><input type="checkbox" bind:checked={store.reveal} /> Reveal bittings</label>
    {/snippet}
  </ViewHeader>

  <div class="body">
    <aside class="left">
      <div class="eyebrow">Missing keys</div>
      {#each missing as c (c.id)}
        <button class="item" class:sel={store.lostCopy === c.id} onclick={() => (store.lostCopy = c.id)}>
          <span class="symbol" style:background={branchColor(store.branchIndex(c.nodeId))}>{store.stamp(c.id)}</span>
          <div class="grow">
            <div class="small">{store.node(c.nodeId)?.name ?? 'Replaced system'}</div>
            <div class="tiny muted">{c.status} · {store.person(c.holderId)?.name ?? 'from stock'}</div>
          </div>
          {#if counts[c.id] === 0}
            <span class="badge ok"><Icon name="check" size={11} /> closed</span>
          {:else if counts[c.id]}
            <span class="badge error">{counts[c.id]} doors</span>
          {/if}
        </button>
      {:else}
        <p class="small muted">No keys reported missing.</p>
      {/each}

      <div class="divider"></div>
      <div class="eyebrow">Report a key missing</div>
      <select class="select" bind:value={pick}>
        <option value="">Choose a key copy…</option>
        {#each candidates as c (c.id)}<option value={c.id}>{store.stamp(c.id)} · {store.person(c.holderId)?.name ?? 'stock'}</option>{/each}
      </select>
      <div class="row">
        <button class="btn danger grow" disabled={!pick} onclick={() => { const id = pick; pick = ''; void reportMissing(id, false); }}>Lost</button>
        <button class="btn grow" disabled={!pick} onclick={() => { const id = pick; pick = ''; void reportMissing(id, true); }}>Stolen</button>
      </div>
    </aside>

    <section class="center">
      {#if copy && exposure}
        <div class="overlay card">
          {#if exposure.doors.length}
            <div class="big bad">{exposure.doors.length}</div>
            <div>
              <b>doors open to {exposure.stamp}</b>
              <p class="tiny muted">{exposure.floors.length} floor{exposure.floors.length === 1 ? '' : 's'} · {holders} other holder{holders === 1 ? '' : 's'} of this key{exposure.unintended.length ? ` · ${exposure.unintended.length} through cross-keying` : ''}</p>
            </div>
          {:else}
            <div class="big good"><Icon name="check" size={26} /></div>
            <div><b>Gap closed</b><p class="tiny muted">{exposure.stamp} opens no door after the rekey.</p></div>
          {/if}
        </div>
        {#if p.floors.length > 1}
          <div class="floors tabs">
            {#each p.floors as f (f.id)}<button class:active={floorId === f.id} onclick={() => (floorId = f.id)}>{f.name}</button>{/each}
          </div>
        {/if}
        {#if floorId}<FloorPlan {floorId} editable={false} overlay="exposure" {exposed} closed={exposure.doors.length === 0} />{/if}
        <div class="legend card">
          <span><i style="background:#ff5d5a"></i> opens</span>
          <span><i style="background:#53607c"></i> safe</span>
          {#if justClosed || exposure.doors.length === 0}<span><i style="background:#3ecf8e"></i> secured</span>{/if}
        </div>
      {:else}
        <div class="empty full">
          <div class="ring"><Icon name="shield" size={36} /></div>
          <h3>No exposure</h3>
          <p>When a key is reported lost or stolen, its doors light up here from the real pinning — including any opened through cross-keying — next to the cheapest verified rekey.</p>
        </div>
      {/if}
    </section>

    <aside class="right">
      <div class="eyebrow">Rekey options</div>
      {#if copy && exposure && exposure.doors.length === 0}
        <div class="card pad stack">
          <p class="small">This copy no longer opens anything. If it turns up, record it as found.</p>
          <button class="btn" onclick={() => found(copy.id)}>Mark found</button>
        </div>
      {/if}
      {#each plans as plan, i (plan.id)}
        <div class="plan card" class:best={i === 0}>
          <button class="phead" onclick={() => (open = open === plan.id ? null : plan.id)}>
            <div class="grow">
              {#if i === 0}<span class="badge ok">smallest rekey</span>{/if}
              <div class="ptitle">{plan.title}</div>
              <div class="small muted">{plan.summary}</div>
            </div>
            <div class="cost">{money(plan.cost, plan.currency)}<span class="tiny muted">estimate</span></div>
          </button>
          {#if open === plan.id}
            <div class="pbody">
              <div class="eyebrow">Cylinders to re-pin</div>
              <div class="chg">
                {#each plan.cylinders.slice(0, 40) as ch, k (k)}
                  <div class="row tiny"><span class="grow">{store.doorLabel(ch.doorId)}</span><span class="muted">ch {ch.chamber}</span><span class="mono">{chamberText(ch.before)} → {chamberText(ch.after)}</span></div>
                {/each}
                {#if plan.cylinders.length > 40}<div class="tiny muted">… {plan.cylinders.length - 40} more</div>{/if}
              </div>
              <div class="eyebrow">Key bittings that change</div>
              <div class="row wrap">
                {#each plan.keys as k (k.nodeId)}<span class="symbol" style:background={branchColor(store.branchIndex(k.nodeId))} title="{store.reveal ? `${k.before} → ${k.after}` : ''}">{k.symbol}</span>{/each}
              </div>
              {#if plan.people.length}
                <div class="eyebrow">People who swap keys</div>
                <p class="small">{plan.people.map((id) => store.person(id)?.name).filter(Boolean).join(', ')}</p>
              {/if}
              <button class="btn primary" onclick={() => apply(plan)} disabled={store.busy}><Icon name="check" size={15} /> Apply this rekey</button>
            </div>
          {/if}
        </div>
      {:else}
        {#if copy && exposure && exposure.doors.length > 0}
          <p class="small muted">No automatic plan fits this copy. Rekey the exposed cylinders manually.</p>
        {/if}
      {/each}
      {#if plans.length}
        <p class="tiny muted">Every option was simulated: the missing bitting opens nothing afterwards, and every other key opens exactly what it did before. Costs use the rates in Settings.</p>
      {/if}
    </aside>
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 290px 1fr 380px;
  }
  .left,
  .right {
    background: var(--bg-2);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: auto;
  }
  .left {
    border-right: 1px solid var(--line);
  }
  .right {
    border-left: 1px solid var(--line);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: var(--panel);
    cursor: pointer;
    text-align: left;
  }
  .item.sel {
    border-color: rgba(242, 95, 92, 0.6);
    background: rgba(242, 95, 92, 0.07);
  }
  .center {
    position: relative;
    min-width: 0;
  }
  .overlay {
    position: absolute;
    top: 16px;
    left: 16px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 18px 12px 14px;
    background: rgba(13, 21, 40, 0.88);
    backdrop-filter: blur(8px);
    box-shadow: var(--shadow);
  }
  .big {
    font-size: 34px;
    font-weight: 800;
    letter-spacing: -0.03em;
    min-width: 48px;
    height: 48px;
    display: grid;
    place-items: center;
    border-radius: 12px;
  }
  .big.bad {
    color: #ffb3b1;
    background: rgba(242, 95, 92, 0.14);
    box-shadow: 0 0 30px rgba(242, 95, 92, 0.25);
  }
  .big.good {
    color: var(--ok);
    background: rgba(62, 207, 142, 0.12);
    box-shadow: 0 0 30px rgba(62, 207, 142, 0.25);
  }
  .floors {
    position: absolute;
    top: 16px;
    right: 16px;
    z-index: 2;
  }
  .legend {
    position: absolute;
    bottom: 16px;
    left: 16px;
    z-index: 2;
    display: flex;
    gap: 14px;
    padding: 8px 12px;
    font-size: 12px;
    color: var(--text-2);
    background: rgba(13, 21, 40, 0.85);
  }
  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    margin-right: 5px;
  }
  .empty.full {
    height: 100%;
  }
  .empty p {
    max-width: 460px;
  }
  .ring {
    width: 76px;
    height: 76px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--ok);
    background: rgba(62, 207, 142, 0.08);
    border: 1px solid rgba(62, 207, 142, 0.35);
  }
  .plan {
    overflow: hidden;
  }
  .plan.best {
    border-color: rgba(62, 207, 142, 0.45);
  }
  .phead {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    border: 0;
    background: transparent;
    text-align: left;
    cursor: pointer;
  }
  .ptitle {
    font-weight: 650;
    margin: 4px 0 2px;
  }
  .cost {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-weight: 750;
    font-size: 17px;
    white-space: nowrap;
  }
  .pbody {
    padding: 0 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
  .chg {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 180px;
    overflow: auto;
  }
</style>
