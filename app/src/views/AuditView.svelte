<script lang="ts">
  import { store } from '../lib/store.svelte';
  import { call } from '../lib/engine';
  import type { AuditVerification } from '../lib/types';
  import ViewHeader from '../components/ViewHeader.svelte';
  import Icon from '../components/Icon.svelte';

  const p = $derived(store.project!);
  let q = $state('');
  let v = $state<AuditVerification | null>(null);

  $effect(() => {
    void p.audit.length;
    void call<AuditVerification>('auditVerify', { project: store.snapshot() }).then((x) => (v = x));
  });

  const rows = $derived(
    [...p.audit].reverse().filter((e) => !q || `${e.action} ${e.subject} ${e.detail}`.toLowerCase().includes(q.toLowerCase())),
  );
  const tone: Record<string, string> = { lost: 'error', stolen: 'error', rekey: 'brass', issue: 'info', receipt: 'ok', return: '', found: 'ok' };
</script>

<div class="view">
  <ViewHeader title="Audit log" subtitle="Append-only and hash-chained: editing or deleting any entry breaks the chain">
    {#snippet actions()}
      {#if v}
        <span class="badge {v.ok ? 'ok' : 'error'}"><Icon name={v.ok ? 'check' : 'alert'} size={12} /> {v.ok ? `Chain intact · ${v.entries} entries` : `Chain broken at #${v.brokenAt}`}</span>
      {/if}
    {/snippet}
  </ViewHeader>
  <div class="content">
    <div class="row between top">
      <input class="input search" placeholder="Filter events" bind:value={q} />
      {#if v}<span class="tiny muted mono" title="SHA-256 of the newest entry">head {v.head.slice(0, 16)}…</span>{/if}
    </div>
    <table class="table">
      <thead><tr><th>#</th><th>When (UTC)</th><th>Event</th><th>Subject</th><th>Detail</th><th>Hash</th></tr></thead>
      <tbody>
        {#each rows as e (e.seq)}
          <tr>
            <td class="muted">{e.seq}</td>
            <td class="mono small">{e.at.replace('T', ' ').replace('Z', '')}</td>
            <td><span class="badge {tone[e.action] ?? ''}">{e.action}</span></td>
            <td class="mono small">{e.subject}</td>
            <td class="small">{e.detail}</td>
            <td class="mono tiny muted" title={e.hash}>{e.hash.slice(0, 10)}</td>
          </tr>
        {:else}
          <tr><td colspan="6" class="muted">No events yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .content {
    flex: 1;
    overflow: auto;
    padding: 14px 24px 30px;
  }
  .top {
    margin-bottom: 10px;
  }
  .search {
    max-width: 320px;
  }
</style>
