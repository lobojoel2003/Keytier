<script lang="ts">
  import { store, branchColor } from '../lib/store.svelte';
  import { call, now } from '../lib/engine';
  import { dialogs } from '../lib/dialogs.svelte';
  import type { GenParams, KeySystem, Profile, Proposal } from '../lib/types';
  import ViewHeader from '../components/ViewHeader.svelte';
  import TierTree from '../components/TierTree.svelte';
  import Icon from '../components/Icon.svelte';

  const p = $derived(store.project!);
  let profiles = $state<Profile[]>([]);
  let params = $state<GenParams>({ profileId: 'schlage-classic', pins: 6, headroom: 0.5, seed: 0, maxLevels: 4 });
  let working = $state(false);

  $effect(() => {
    void call<Profile[]>('profiles').then((ps) => (profiles = ps));
  });
  $effect(() => {
    const sys = p.system;
    if (sys) params = { ...$state.snapshot(sys.params), seed: 0 };
  });

  const profile = $derived(profiles.find((x) => x.id === params.profileId));
  const shown: KeySystem | null = $derived(store.proposal?.system ?? p.system ?? null);
  const issued = $derived(p.copies.filter((c) => c.status === 'issued').length);
  const emergency = $derived(store.report?.issues.find((i) => i.code === 'emergency-access'));
  const tierColors = ['#e0a83e', '#5aa9ff', '#3ecf8e', '#c084fc', '#f472b6'];

  async function propose() {
    working = true;
    try {
      const proposal = await call<Proposal>('propose', { project: store.snapshot(), params: $state.snapshot(params), now: now() });
      store.proposal = proposal;
      store.toast(`Proposed ${proposal.system.nodes.length} keys in ${proposal.system.levels.length + 1} tiers`, 'info');
    } catch (e) {
      store.toast((e as Error).message, 'error');
    } finally {
      working = false;
    }
  }

  async function adopt() {
    if (!store.proposal) return;
    if (p.system && issued > 0) {
      const ok = await dialogs.confirm({
        title: 'Replace the key system?',
        body: `${issued} issued key${issued === 1 ? '' : 's'} belong to the current system. Adopting a new system means re-pinning every cylinder and recutting every key.`,
        confirm: 'Replace system',
        danger: true,
      });
      if (!ok) return;
    }
    const proposal = $state.snapshot(store.proposal);
    await store.attempt(async () => {
      await store.exec('adopt', { proposal });
      store.proposal = null;
    }, 'Key system adopted');
  }

  function chambers(sys: KeySystem): { tier: number; label: string }[] {
    return Array.from({ length: sys.params.pins }, (_, i) => {
      const t = sys.levels.findIndex((l) => l.positions.includes(i));
      return { tier: t + 1, label: t < 0 ? 'const' : `T${t + 2}` };
    });
  }
</script>

<div class="view">
  <ViewHeader title="Key tiers" subtitle={shown ? `${shown.profile.name} · ${shown.params.pins} chambers · ${shown.nodes.length} keys · ${shown.levels.length + 1} tiers` : 'Total position progression from your floor plan and roles'}>
    {#snippet actions()}
      <label class="check small"><input type="checkbox" bind:checked={store.reveal} /> Reveal bittings</label>
    {/snippet}
  </ViewHeader>

  <div class="body">
    <section class="tree-pane">
      {#if store.proposal}
        <div class="banner">
          <Icon name="sparkle" size={18} />
          <div class="grow">
            <b>Proposal — not adopted yet.</b>
            <span class="small muted">Seed {store.proposal.system.params.seed}. Every key below already passed depth, MACS and cross-keying checks.</span>
          </div>
          <button class="btn ghost" onclick={() => (store.proposal = null)}>Discard</button>
          <button class="btn primary" onclick={adopt} disabled={store.busy}><Icon name="check" size={16} /> Adopt</button>
        </div>
      {/if}
      {#if shown}
        <TierTree system={shown} preview={!!store.proposal} />
      {:else}
        <div class="empty">
          <Icon name="tiers" size={40} />
          <h3>No key system yet</h3>
          <p>Draw doors, drag roles onto rooms, then propose tiers. Keytier groups doors by who needs them,<br />gives each role a single key wherever the building allows, and pads the rest with reserved masters.</p>
          <button class="btn primary" onclick={propose} disabled={working || !p.doors.length}><Icon name="sparkle" size={16} /> Propose tiers</button>
        </div>
      {/if}
    </section>

    <aside class="panel">
      <div class="card pad stack">
        <div class="row between"><h3>Proposal settings</h3><span class="badge brass">TPP</span></div>
        <label class="field">Lock profile
          <select class="select" bind:value={params.profileId} onchange={() => { if (profile) params.pins = Math.min(Math.max(params.pins, profile.minPins), profile.maxPins); }}>
            {#each profiles as pr (pr.id)}<option value={pr.id}>{pr.name}</option>{/each}
          </select>
        </label>
        {#if profile}
          <p class="tiny muted">Depths {profile.minDepth}–{profile.maxDepth} · MACS {profile.macs} · {profile.step}-step progression · master pins ≥ {profile.minMasterPin}. {profile.notes}</p>
        {/if}
        <div class="row">
          <label class="field grow">Chambers
            <input class="input" type="number" min={profile?.minPins ?? 4} max={profile?.maxPins ?? 9} bind:value={params.pins} />
          </label>
          <label class="field grow">Seed
            <div class="row">
              <input class="input" type="number" min="0" bind:value={params.seed} title="0 = random" />
              <button class="btn icon" title="Random seed" onclick={() => (params.seed = 0)}><Icon name="dice" size={16} /></button>
            </div>
          </label>
        </div>
        <label class="field">Growth headroom · {Math.round(params.headroom * 100)} %
          <input type="range" min="0" max="2" step="0.25" bind:value={params.headroom} />
        </label>
        <button class="btn primary" onclick={propose} disabled={working || !p.doors.length}>
          <Icon name="sparkle" size={16} /> {working ? 'Proposing…' : p.system ? 'Propose a new system' : 'Propose tiers'}
        </button>
      </div>

      {#if shown}
        <div class="card pad stack">
          <h3>Chamber allocation</h3>
          <div class="chambers">
            {#each chambers(shown) as c, i (i)}
              <div class="ch" style:--tc={c.tier ? tierColors[c.tier % tierColors.length] : '#334155'}>
                <span class="tiny muted">{i + 1}</span><b>{c.label}</b>
              </div>
            {/each}
          </div>
          <div class="stack tight">
            <div class="lvl"><span class="sw" style:background={tierColors[0]}></span><span class="grow small">Top master</span><span class="tiny muted">1 key</span></div>
            {#each shown.levels as l, i (i)}
              <div class="lvl">
                <span class="sw" style:background={tierColors[(i + 1) % tierColors.length]}></span>
                <span class="grow small">{l.name}<span class="tiny muted"> · chamber{l.positions.length > 1 ? 's' : ''} {l.positions.map((x) => x + 1).join(', ')}</span></span>
                <span class="tiny muted">{l.used}/{l.capacity}</span>
              </div>
              <div class="bar"><span style:width="{Math.min(100, (l.used / Math.max(1, l.capacity)) * 100)}%" style:background={tierColors[(i + 1) % tierColors.length]}></span></div>
            {/each}
          </div>
          <p class="tiny muted">Each tier changes its own chambers; constant chambers keep the top-master depth in every key, so they need no master pins at all.</p>
        </div>

        {#if store.proposal?.notes.length || (!store.proposal && emergency)}
          <div class="card pad stack">
            <h3>Notes</h3>
            {#each store.proposal?.notes ?? [] as n, i (i)}<p class="small note">{n}</p>{/each}
            {#if emergency && !store.proposal}<p class="small note warn">{emergency.title}. {emergency.detail}</p>{/if}
          </div>
        {/if}
        {#if !store.proposal && p.system && !emergency}
          <div class="card pad row safe">
            <Icon name="shield" size={20} />
            <p class="small">The top master opens every interior door and is held by an emergency role — responders never have to hunt for keys.</p>
          </div>
        {/if}
      {/if}

      {#if shown}
        <div class="card pad stack">
          <h3>Branches</h3>
          {#each shown.nodes.filter((n) => n.level === 1) as n, i (n.id)}
            <div class="row small"><span class="symbol" style:background={branchColor(i)}>{n.symbol}</span><span class="grow">{n.name}</span></div>
          {/each}
        </div>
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
    grid-template-columns: 1fr 360px;
  }
  .tree-pane {
    overflow: auto;
    padding: 20px 24px 40px;
  }
  .panel {
    border-left: 1px solid var(--line);
    background: var(--bg-2);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow: auto;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    margin-bottom: 14px;
    border-radius: 10px;
    border: 1px solid rgba(224, 168, 62, 0.5);
    background: linear-gradient(90deg, rgba(224, 168, 62, 0.14), rgba(224, 168, 62, 0.04));
  }
  .banner :global(svg) {
    color: var(--brass-2);
  }
  .banner .grow {
    display: flex;
    flex-direction: column;
  }
  .chambers {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(38px, 1fr));
    gap: 6px;
  }
  .ch {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 6px 0;
    border-radius: 8px;
    background: color-mix(in srgb, var(--tc) 18%, transparent);
    border: 1px solid color-mix(in srgb, var(--tc) 55%, transparent);
  }
  .ch b {
    font-size: 12px;
    color: color-mix(in srgb, var(--tc) 70%, white);
  }
  .lvl {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    flex: none;
  }
  .bar {
    height: 4px;
    border-radius: 3px;
    background: var(--panel-3);
    overflow: hidden;
    margin: -2px 0 4px 18px;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 3px;
  }
  .note {
    padding-left: 10px;
    border-left: 2px solid var(--line-2);
    color: var(--text-2);
  }
  .note.warn {
    border-color: var(--warn);
  }
  .safe {
    border-color: rgba(62, 207, 142, 0.35);
    background: rgba(62, 207, 142, 0.06);
  }
  .safe :global(svg) {
    color: var(--ok);
    flex: none;
  }
</style>
