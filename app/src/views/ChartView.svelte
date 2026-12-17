<script lang="ts">
  import { store, branchColor, maskBitting } from '../lib/store.svelte';
  import { call, now } from '../lib/engine';
  import { dialogs } from '../lib/dialogs.svelte';
  import { saveBytes, slug, textToBase64 } from '../lib/platform';
  import type { DoorPinning, Kba } from '../lib/types';
  import ViewHeader from '../components/ViewHeader.svelte';
  import Icon from '../components/Icon.svelte';

  type Tab = 'checks' | 'keys' | 'pinning' | 'kba';
  let tab = $state<Tab>('checks');
  let pinning = $state<DoorPinning[]>([]);
  let kba = $state<Kba | null>(null);

  const p = $derived(store.project!);
  const sys = $derived(p.system);
  const r = $derived(store.report);

  $effect(() => {
    const has = !!sys;
    void sys?.revision;
    void sys?.cylinders.length;
    if (!has) return;
    const project = store.snapshot();
    void call<DoorPinning[]>('pinning', { project }).then((x) => (pinning = x));
    void call<Kba>('kba', { project }).then((x) => (kba = x));
  });

  const copiesBy = $derived.by(() => {
    const m = new Map<string, { out: number; stock: number; missing: number }>();
    for (const c of p.copies) {
      const e = m.get(c.nodeId) ?? { out: 0, stock: 0, missing: 0 };
      if (c.status === 'issued') e.out++;
      else if (c.status === 'in-stock') e.stock++;
      else if (c.status === 'lost' || c.status === 'stolen') e.missing++;
      m.set(c.nodeId, e);
    }
    return m;
  });

  async function confidential(): Promise<boolean> {
    return dialogs.confirm({
      title: 'Export confidential data?',
      body: 'Pinning charts contain every bitting in the system. Anyone with this file can cut working keys. Store it encrypted and share it only with your locksmith.',
      confirm: 'Export',
    });
  }

  async function exportPdf() {
    if (!(await confidential())) return;
    await store.attempt(async () => {
      const { pdf } = await call<{ pdf: string }>('chartPdf', { project: store.snapshot(), now: now() });
      const path = await saveBytes(`${slug(p.meta.name)}-pinning-chart.pdf`, pdf, 'pdf', 'PDF');
      if (path) store.toast(`Chart saved: ${path.split(/[\\/]/).pop()}`);
    });
  }
  async function exportCsv(kind: 'pinningCsv' | 'keysCsv') {
    if (!(await confidential())) return;
    await store.attempt(async () => {
      const { csv } = await call<{ csv: string }>(kind, { project: store.snapshot() });
      const name = `${slug(p.meta.name)}-${kind === 'keysCsv' ? 'keys' : 'pinning'}.csv`;
      const path = await saveBytes(name, textToBase64(csv), 'csv', 'CSV');
      if (path) store.toast(`Saved ${path.split(/[\\/]/).pop()}`);
    });
  }

  const sevIcon = { error: 'alert', warning: 'alert', info: 'sparkle' } as const;
</script>

<div class="view">
  <ViewHeader title="Chart & checks" subtitle="Every key against every cylinder, before anything is cut">
    {#snippet actions()}
      <label class="check small"><input type="checkbox" bind:checked={store.reveal} /> Reveal bittings</label>
      <button class="btn" onclick={exportPdf} disabled={!sys}><Icon name="file" size={15} /> Chart PDF</button>
      <button class="btn" onclick={() => exportCsv('pinningCsv')} disabled={!sys}><Icon name="download" size={15} /> Pinning CSV</button>
      <button class="btn" onclick={() => exportCsv('keysCsv')} disabled={!sys}><Icon name="download" size={15} /> Keys CSV</button>
    {/snippet}
  </ViewHeader>

  {#if r}
    <div class="kpis">
      <div class="kpi"><span class="eyebrow">Keys</span><b>{r.stats.keys}</b><span class="tiny muted">{r.stats.levels} tiers</span></div>
      <div class="kpi"><span class="eyebrow">Cylinders</span><b>{r.stats.cylinders}</b><span class="tiny muted">of {r.stats.doors} doors</span></div>
      <div class="kpi"><span class="eyebrow">Pairs checked</span><b>{r.stats.pairsChecked.toLocaleString()}</b><span class="tiny muted">key × cylinder</span></div>
      <div class="kpi" class:good={r.stats.unintended === 0 && !!sys} class:bad={r.stats.unintended > 0}>
        <span class="eyebrow">Cross-keying</span><b>{r.stats.unintended}</b><span class="tiny muted">{r.stats.unintended === 0 ? 'no unintended access' : 'unintended openings'}</span>
      </div>
      <div class="kpi"><span class="eyebrow">Incidental keys</span><b>{r.stats.maxTheoreticalKeys}</b><span class="tiny muted">max bittings per cylinder</span></div>
      <div class="kpi" class:bad={r.stats.doorsExposed > 0}><span class="eyebrow">Exposed doors</span><b>{r.stats.doorsExposed}</b><span class="tiny muted">via missing keys</span></div>
    </div>
  {/if}

  <div class="tabbar">
    <div class="tabs">
      <button class:active={tab === 'checks'} onclick={() => (tab = 'checks')}>Checks {#if r?.issues.length}<span class="badge">{r.issues.length}</span>{/if}</button>
      <button class:active={tab === 'keys'} onclick={() => (tab = 'keys')} disabled={!sys}>Keys</button>
      <button class:active={tab === 'pinning'} onclick={() => (tab = 'pinning')} disabled={!sys}>Pinning</button>
      <button class:active={tab === 'kba'} onclick={() => (tab = 'kba')} disabled={!sys}>Bitting array</button>
    </div>
  </div>

  <div class="content">
    {#if tab === 'checks'}
      {#if r && r.issues.length === 0 && sys}
        <div class="empty">
          <div class="okring"><Icon name="check" size={34} /></div>
          <h3>Ready to cut</h3>
          <p>All {r.stats.keys} keys meet {sys.profile.name} depth rules and MACS {sys.profile.macs}; no key opens a cylinder outside its branch; every master pin is at least {sys.profile.minMasterPin} increments.</p>
        </div>
      {:else}
        <div class="issues">
          {#each r?.issues ?? [] as i, n (n)}
            <div class="issue {i.severity}">
              <Icon name={sevIcon[i.severity]} size={18} />
              <div class="grow">
                <div class="row"><b>{i.title}</b><span class="badge {i.severity === 'warning' ? 'warn' : i.severity}">{i.code}</span></div>
                <p class="small muted">{i.detail}</p>
              </div>
              {#if i.code === 'lost-key-exposure'}
                <button class="btn sm" onclick={() => { store.lostCopy = i.copies?.[0] ?? null; store.view = 'lost'; }}>Close the gap <Icon name="arrow-right" size={14} /></button>
              {:else if i.doors?.length && i.code !== 'cross-keying'}
                <button class="btn sm ghost" onclick={() => { store.selection = { kind: 'door', id: i.doors![0] }; store.view = 'plan'; }}>Show</button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else if tab === 'keys' && sys}
      <table class="table">
        <thead><tr><th>Key</th><th>Name</th><th>Tier</th><th>Bitting</th><th>Opens</th><th>Issued</th><th>Stock</th><th>Missing</th></tr></thead>
        <tbody>
          {#each sys.nodes as n (n.id)}
            {@const c = copiesBy.get(n.id)}
            <tr>
              <td style:padding-left="{12 + n.level * 14}px"><span class="symbol" style:background={branchColor(store.branchIndex(n.id))}>{n.symbol}</span></td>
              <td>{n.name}{#if n.reserved}<span class="tiny muted"> · reserved</span>{/if}</td>
              <td class="muted small">{n.level === 0 ? 'Top master' : sys.levels[n.level - 1]?.name}</td>
              <td class="mono bit">{maskBitting(n.bitting, store.reveal)}</td>
              <td>{store.access[n.id]?.length ?? 0}</td>
              <td>{c?.out ?? 0}</td>
              <td>{c?.stock ?? 0}</td>
              <td>{#if c?.missing}<span class="badge error">{c.missing}</span>{:else}0{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if tab === 'pinning' && sys}
      {#if !store.reveal}
        <p class="reveal-note small muted"><Icon name="eye-off" size={14} /> Pin sizes reveal bittings. Turn on “Reveal bittings” to show them.</p>
      {/if}
      <table class="table">
        <thead>
          <tr><th>Door</th><th>Keyed to</th>{#each Array(sys.params.pins) as _, i (i)}<th class="c">Ch {i + 1}</th>{/each}</tr>
        </thead>
        <tbody>
          {#each pinning as row (row.doorId)}
            <tr>
              <td>{row.door}{#if row.room && !row.door.includes(row.room)}<span class="muted"> · {row.room}</span>{/if}</td>
              <td><span class="symbol" style:background={branchColor(store.branchIndex(sys.cylinders.find((c) => c.doorId === row.doorId)?.nodeId ?? ''))}>{row.keySymbol}</span></td>
              {#each row.stacks as s (s.chamber)}
                <td class="c">
                  {#if store.reveal}
                    <div class="stack-viz" title="Shear points {s.shear.join(', ')}">
                      {#each [...s.masters].reverse() as m, k (k)}<span class="mp" style:height="{4 + m * 2}px"></span>{/each}
                      <span class="bp" style:height="{6 + s.bottom * 2}px"></span>
                    </div>
                    <span class="mono tiny">{s.bottom}{#each s.masters as m, k (k)}<span class="m">+{m}</span>{/each}</span>
                  {:else}
                    <span class="mono muted">{s.masters.length ? '•+•' : '•'}</span>
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if tab === 'kba' && sys && kba}
      <div class="kba card">
        <table class="table">
          <thead><tr><th></th>{#each kba.tmk as _, i (i)}<th class="c">Ch {i + 1}</th>{/each}</tr></thead>
          <tbody>
            <tr><td class="muted">Tier</td>{#each kba.tierOfChamber as t, i (i)}<td class="c">{t === 0 ? 'const' : `T${t + 1}`}</td>{/each}</tr>
            <tr class="tmk"><td><b>TMK</b></td>{#each kba.tmk as d, i (i)}<td class="c mono">{store.reveal ? d : '•'}</td>{/each}</tr>
            {#each Array(Math.max(...kba.progressions.map((x) => x.length))) as _, row (row)}
              <tr><td class="muted">Progression {row + 1}</td>{#each kba.progressions as list, i (i)}<td class="c mono">{list[row] === undefined ? '' : store.reveal ? list[row] : '•'}</td>{/each}</tr>
            {/each}
          </tbody>
        </table>
        <p class="tiny muted">Key bitting array for {sys.profile.name}: each tier draws its depths from the progression rows of its own chambers; the top master (TMK) row is shared by every key in constant chambers.</p>
      </div>
    {/if}
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .kpis {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 12px;
    padding: 16px 24px 4px;
  }
  .kpi {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .kpi b {
    font-size: 24px;
    letter-spacing: -0.02em;
  }
  .kpi.good {
    border-color: rgba(62, 207, 142, 0.4);
    background: linear-gradient(180deg, rgba(62, 207, 142, 0.1), var(--panel));
  }
  .kpi.good b {
    color: #7ff0bd;
  }
  .kpi.bad {
    border-color: rgba(242, 95, 92, 0.45);
    background: linear-gradient(180deg, rgba(242, 95, 92, 0.12), var(--panel));
  }
  .kpi.bad b {
    color: #ffb3b1;
  }
  .tabbar {
    padding: 12px 24px 0;
    display: flex;
  }
  .tabs button:disabled {
    opacity: 0.4;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 14px 24px 30px;
  }
  .issues {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .issue {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--panel);
    border: 1px solid var(--line);
  }
  .issue.error {
    border-color: rgba(242, 95, 92, 0.4);
  }
  .issue.error > :global(svg) {
    color: var(--danger);
  }
  .issue.warning > :global(svg) {
    color: var(--warn);
  }
  .issue.info > :global(svg) {
    color: var(--info);
  }
  .okring {
    width: 72px;
    height: 72px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--ok);
    background: rgba(62, 207, 142, 0.1);
    border: 1px solid rgba(62, 207, 142, 0.4);
    box-shadow: 0 0 40px rgba(62, 207, 142, 0.2);
  }
  .empty p {
    max-width: 560px;
  }
  .bit {
    letter-spacing: 0.14em;
  }
  .c {
    text-align: center;
  }
  .stack-viz {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    margin-bottom: 3px;
  }
  .mp {
    width: 12px;
    border-radius: 2px;
    background: var(--brass);
  }
  .bp {
    width: 12px;
    border-radius: 2px 2px 5px 5px;
    background: #8fb4ec;
  }
  .m {
    color: var(--brass-2);
  }
  .reveal-note {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-bottom: 10px;
  }
  .kba {
    padding: 6px;
    max-width: 760px;
  }
  .kba p {
    padding: 8px 12px;
  }
  tr.tmk td {
    color: var(--brass-2);
    font-weight: 700;
  }
</style>
