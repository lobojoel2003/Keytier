<script lang="ts">
  import { store, branchColor, newId, fmtDate } from '../lib/store.svelte';
  import type { CopyStatus, KeyCopy, Person } from '../lib/types';
  import { cutAndIssue, cutCopy, destroy, found, issueFromStock, openIssuance, receipt, recut, reportMissing, returnCopy } from '../lib/keyActions';
  import ViewHeader from '../components/ViewHeader.svelte';
  import Icon from '../components/Icon.svelte';

  let tab = $state<'people' | 'keys'>('people');
  let q = $state('');
  let selected = $state<string | null>(null);
  let expanded = $state<Record<string, boolean>>({});
  let issueNode = $state('');
  let due = $state('');

  const p = $derived(store.project!);
  const sys = $derived(p.system);
  const person = $derived(p.people.find((x) => x.id === selected));
  const filtered = $derived(
    p.people.filter((x) => !q || `${x.name} ${x.title}`.toLowerCase().includes(q.toLowerCase())),
  );
  const held = (pid: string) => p.copies.filter((c) => c.holderId === pid && c.status !== 'destroyed');
  const current = (c: KeyCopy) => store.node(c.nodeId)?.bitting === c.bitting;
  const recommended = $derived.by(() => {
    if (!person || !sys) return [] as string[];
    const ids = new Set<string>();
    for (const r of person.roleIds) for (const n of sys.roleKeys.find((k) => k.roleId === r)?.nodeIds ?? []) ids.add(n);
    const have = new Set(held(person.id).filter((c) => c.status === 'issued').map((c) => c.nodeId));
    // Skip keys already covered by a master the person holds.
    const covered = (id: string) => {
      for (let cur = store.node(id); cur; cur = store.node(cur.parent)) if (have.has(cur.id)) return true;
      return false;
    };
    return [...ids].filter((n) => !covered(n));
  });
  $effect(() => {
    issueNode = recommended[0] ?? '';
  });

  function initials(name: string): string {
    return name.split(/\s+/).filter((w) => /^\p{L}/u.test(w)).slice(0, 2).map((w) => w[0].toUpperCase()).join('') || '?';
  }

  function statusBadge(s: CopyStatus): string {
    return { issued: 'brass', 'in-stock': 'info', lost: 'error', stolen: 'error', destroyed: '' }[s];
  }

  function addPerson() {
    store.checkpoint();
    const id = newId('p');
    p.people.push({ id, name: 'New person', title: '', roleIds: [], email: '', phone: '', active: true });
    selected = id;
    tab = 'people';
    store.touch();
  }
  function toggleRole(x: Person, rid: string, on: boolean) {
    store.checkpoint();
    x.roleIds = on ? [...x.roleIds, rid] : x.roleIds.filter((r) => r !== rid);
    store.touch();
  }
  async function issue() {
    if (!person || !issueNode) return;
    const stock = p.copies.find((c) => c.nodeId === issueNode && c.status === 'in-stock' && current(c));
    if (stock) await issueFromStock(stock.id, person.id, due || null);
    else await cutAndIssue(issueNode, person.id, due || null);
  }
</script>

{#snippet copyActions(c: KeyCopy)}
  {@const iss = openIssuance(c.id)}
  <div class="row acts">
    {#if c.status === 'issued'}
      {#if iss}<button class="btn sm" onclick={() => receipt(iss.id)} title="Signed PDF receipt"><Icon name="receipt" size={14} /> Receipt</button>{/if}
      <button class="btn sm ghost" onclick={() => returnCopy(c.id)}>Return</button>
      <button class="btn sm danger" onclick={() => reportMissing(c.id, false)}>Lost</button>
      <button class="btn sm ghost" onclick={() => reportMissing(c.id, true)}>Stolen</button>
    {:else if c.status === 'in-stock'}
      {#if !current(c)}<button class="btn sm" onclick={() => recut(c.id)}>Recut</button>{/if}
      <button class="btn sm danger" onclick={() => reportMissing(c.id, false)}>Lost</button>
      <button class="btn sm ghost" onclick={() => destroy(c.id)}>Destroy</button>
    {:else if c.status === 'lost' || c.status === 'stolen'}
      <button class="btn sm" onclick={() => { store.lostCopy = c.id; store.view = 'lost'; }}>Exposure</button>
      <button class="btn sm ghost" onclick={() => found(c.id)}>Found</button>
    {/if}
  </div>
{/snippet}

<div class="view">
  <ViewHeader title="Key register" subtitle="Who holds which key — every change is signed into the audit log">
    {#snippet actions()}
      <div class="tabs">
        <button class:active={tab === 'people'} onclick={() => (tab = 'people')}>People</button>
        <button class:active={tab === 'keys'} onclick={() => (tab = 'keys')}>Keys</button>
      </div>
      <button class="btn" onclick={addPerson}><Icon name="plus" size={15} /> Person</button>
    {/snippet}
  </ViewHeader>

  {#if tab === 'people'}
    <div class="split">
      <section class="list">
        <div class="search">
          <Icon name="search" size={15} />
          <input class="input" placeholder="Search people" bind:value={q} />
        </div>
        <table class="table">
          <thead><tr><th>Name</th><th>Roles</th><th>Keys held</th></tr></thead>
          <tbody>
            {#each filtered as x (x.id)}
              <tr class:selected={selected === x.id} onclick={() => (selected = x.id)}>
                <td>
                  <div class="who"><span class="avatar">{initials(x.name)}</span>
                    <div><div class="nm">{x.name}{#if !x.active}<span class="badge">inactive</span>{/if}</div><div class="tiny muted">{x.title}</div></div>
                  </div>
                </td>
                <td><div class="row wrap">{#each x.roleIds as rid (rid)}{@const r = store.role(rid)}{#if r}<span class="dot" title={r.name} style:background={r.color}></span>{/if}{/each}</div></td>
                <td>
                  <div class="row wrap">
                    {#each held(x.id) as c (c.id)}
                      <span class="stamp" class:missing={c.status === 'lost' || c.status === 'stolen'} class:old={!current(c)} title={c.status}>{store.stamp(c.id)}</span>
                    {/each}
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </section>

      <aside class="detail">
        {#if person}
          <div class="row"><span class="avatar lg">{initials(person.name)}</span>
            <div class="grow stack tight">
              <input class="input name" value={person.name} onfocus={() => store.checkpoint()} oninput={(e) => { person.name = e.currentTarget.value; store.touch(); }} />
              <input class="input" placeholder="Title" value={person.title} onfocus={() => store.checkpoint()} oninput={(e) => { person.title = e.currentTarget.value; store.touch(); }} />
            </div>
          </div>
          <label class="check"><input type="checkbox" checked={person.active} onchange={(e) => { store.checkpoint(); person.active = e.currentTarget.checked; store.touch(); }} /> Active (uncheck when someone leaves — Keytier flags keys they still hold)</label>
          <div class="eyebrow">Roles</div>
          <div class="roles">
            {#each p.roles as r (r.id)}
              <label class="check small"><input type="checkbox" checked={person.roleIds.includes(r.id)} onchange={(e) => toggleRole(person, r.id, e.currentTarget.checked)} /><span class="dot" style:background={r.color}></span>{r.name}</label>
            {/each}
          </div>

          <div class="eyebrow">Keys held</div>
          {#each held(person.id) as c (c.id)}
            {@const n = store.node(c.nodeId)}
            <div class="copy card">
              <span class="symbol" style:background={branchColor(store.branchIndex(c.nodeId))}>{store.stamp(c.id)}</span>
              <div class="grow">
                <div class="small">{n?.name ?? 'Key from a replaced system'}</div>
                <div class="tiny muted">
                  <span class="badge {statusBadge(c.status)}">{c.status}</span>
                  {#if !current(c) && c.status !== 'lost' && c.status !== 'stolen'}<span class="badge warn">recut needed</span>{/if}
                  · opens {store.access[c.nodeId]?.length ?? 0} doors · since {fmtDate(openIssuance(c.id)?.issuedAt)}
                </div>
              </div>
              {@render copyActions(c)}
            </div>
          {:else}
            <p class="small muted">No keys.</p>
          {/each}

          {#if sys}
            <div class="issue card">
              <div class="eyebrow">Issue a key</div>
              <select class="select" bind:value={issueNode}>
                {#if recommended.length}
                  <optgroup label="Recommended for their roles">
                    {#each recommended as id (id)}{@const n = store.node(id)}{#if n}<option value={n.id}>{n.symbol} · {n.name}</option>{/if}{/each}
                  </optgroup>
                {/if}
                <optgroup label="All keys">
                  {#each sys.nodes as n (n.id)}<option value={n.id}>{n.symbol} · {n.name}{n.reserved ? ' (reserved)' : ''}</option>{/each}
                </optgroup>
              </select>
              <div class="row">
                <label class="field grow">Return by (optional)<input class="input" type="date" bind:value={due} /></label>
              </div>
              <button class="btn primary" onclick={issue} disabled={!issueNode || !person.active}><Icon name="key" size={15} /> Issue key</button>
              <p class="tiny muted">Uses a current copy from stock when there is one, otherwise records a new cut. Then sign a receipt for the holder.</p>
            </div>
          {/if}
        {:else}
          <div class="empty"><Icon name="user" size={34} /><h3>Select a person</h3><p class="small">See their keys, issue new ones and print signed receipts.</p></div>
        {/if}
      </aside>
    </div>
  {:else if sys}
    <div class="keys">
      <table class="table">
        <thead><tr><th>Key</th><th>Name</th><th>Opens</th><th>Copies</th><th></th></tr></thead>
        <tbody>
          {#each sys.nodes as n (n.id)}
            {@const cs = p.copies.filter((c) => c.nodeId === n.id && c.status !== 'destroyed')}
            <tr>
              <td style:padding-left="{12 + n.level * 14}px">
                <button class="tog" onclick={() => (expanded[n.id] = !expanded[n.id])} disabled={!cs.length}>{expanded[n.id] ? '–' : '+'}</button>
                <span class="symbol" style:background={branchColor(store.branchIndex(n.id))}>{n.symbol}</span>
              </td>
              <td>{n.name}{#if n.reserved}<span class="tiny muted"> · reserved</span>{/if}</td>
              <td>{store.access[n.id]?.length ?? 0} doors</td>
              <td>
                <div class="row wrap">
                  {#each cs as c (c.id)}<span class="stamp" class:missing={c.status === 'lost' || c.status === 'stolen'} class:stock={c.status === 'in-stock'} class:old={!current(c)} title="{c.status}{c.holderId ? ' · ' + store.person(c.holderId)?.name : ''}">{c.number}</span>{/each}
                </div>
              </td>
              <td class="r"><button class="btn sm" onclick={() => cutCopy(n.id)}><Icon name="plus" size={13} /> Cut copy</button></td>
            </tr>
            {#if expanded[n.id]}
              {#each cs as c (c.id)}
                <tr class="sub">
                  <td style:padding-left="{40 + n.level * 14}px" class="mono">{store.stamp(c.id)}</td>
                  <td><span class="badge {statusBadge(c.status)}">{c.status}</span> {#if !current(c)}<span class="badge warn">recut needed</span>{/if} <span class="small">{store.person(c.holderId)?.name ?? ''}</span></td>
                  <td class="small muted">{fmtDate(openIssuance(c.id)?.issuedAt ?? c.createdAt)}</td>
                  <td colspan="2">{@render copyActions(c)}</td>
                </tr>
              {/each}
            {/if}
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div class="empty"><Icon name="tiers" size={34} /><h3>No key system yet</h3><p>Propose and adopt tiers first.</p><button class="btn primary" onclick={() => (store.view = 'tiers')}>Go to Key tiers</button></div>
  {/if}
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 430px;
  }
  .list {
    overflow: auto;
    padding: 14px 20px 30px;
  }
  .search {
    position: relative;
    margin-bottom: 10px;
    max-width: 340px;
  }
  .search :global(svg) {
    position: absolute;
    left: 10px;
    top: 9px;
    color: var(--muted);
  }
  .search .input {
    padding-left: 32px;
  }
  tbody tr {
    cursor: pointer;
  }
  .who {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .nm {
    font-weight: 600;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .avatar {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #22335a, #16213a);
    border: 1px solid var(--line-2);
    font-size: 11px;
    font-weight: 700;
    color: var(--text-2);
    flex: none;
  }
  .avatar.lg {
    width: 48px;
    height: 48px;
    font-size: 15px;
  }
  .stamp {
    font-family: var(--mono);
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(224, 168, 62, 0.12);
    color: var(--brass-2);
    border: 1px solid rgba(224, 168, 62, 0.3);
  }
  .stamp.stock {
    background: rgba(122, 167, 255, 0.1);
    color: #b9d0ff;
    border-color: rgba(122, 167, 255, 0.3);
  }
  .stamp.missing {
    background: rgba(242, 95, 92, 0.15);
    color: #ffb3b1;
    border-color: rgba(242, 95, 92, 0.45);
  }
  .stamp.old {
    text-decoration: line-through;
    opacity: 0.7;
  }
  .detail {
    border-left: 1px solid var(--line);
    background: var(--bg-2);
    padding: 18px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .name {
    font-weight: 650;
    font-size: 15px;
  }
  .roles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px 10px;
  }
  .copy {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
  }
  .copy .acts {
    width: 100%;
    justify-content: flex-end;
  }
  .issue {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-color: rgba(224, 168, 62, 0.3);
  }
  .keys {
    flex: 1;
    overflow: auto;
    padding: 14px 20px 30px;
  }
  .tog {
    width: 20px;
    height: 20px;
    border-radius: 5px;
    border: 1px solid var(--line-2);
    background: var(--bg-2);
    color: var(--muted);
    cursor: pointer;
    margin-right: 6px;
    font-size: 12px;
    line-height: 1;
  }
  .tog:disabled {
    opacity: 0.3;
    cursor: default;
  }
  tr.sub td {
    background: rgba(255, 255, 255, 0.015);
  }
  .r {
    text-align: right;
  }
</style>
