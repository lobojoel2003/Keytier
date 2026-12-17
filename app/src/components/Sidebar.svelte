<script lang="ts">
  import { store, type View } from '../lib/store.svelte';
  import { isTauri } from '../lib/engine';
  import { closeRegister, lockRegister, saveRegister } from '../lib/actions';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';

  const items: { id: View; label: string; icon: 'plan' | 'tiers' | 'chart' | 'register' | 'lost' | 'audit' | 'settings' }[] = [
    { id: 'plan', label: 'Floor plan', icon: 'plan' },
    { id: 'tiers', label: 'Key tiers', icon: 'tiers' },
    { id: 'chart', label: 'Chart & checks', icon: 'chart' },
    { id: 'register', label: 'Register', icon: 'register' },
    { id: 'lost', label: 'Lost keys', icon: 'lost' },
    { id: 'audit', label: 'Audit log', icon: 'audit' },
    { id: 'settings', label: 'Settings', icon: 'settings' },
  ];

  const errors = $derived(store.report?.issues.filter((i) => i.severity === 'error').length ?? 0);
  const warnings = $derived(store.report?.issues.filter((i) => i.severity === 'warning').length ?? 0);
  const missing = $derived(store.project?.copies.filter((c) => c.status === 'lost' || c.status === 'stolen').length ?? 0);
  const exposed = $derived(store.report?.stats.doorsExposed ?? 0);
</script>

<aside>
  <div class="brand">
    <Logo size={34} />
    <div class="grow">
      <div class="name">Keytier</div>
      <div class="proj" title={store.project?.meta.name}>{store.project?.meta.name}</div>
    </div>
  </div>

  <nav>
    {#each items as it (it.id)}
      <button class:active={store.view === it.id} onclick={() => (store.view = it.id)}>
        <Icon name={it.icon} />
        <span class="grow">{it.label}</span>
        {#if it.id === 'chart' && errors > 0}
          <span class="badge error">{errors}</span>
        {:else if it.id === 'chart' && warnings > 0}
          <span class="badge warn">{warnings}</span>
        {:else if it.id === 'lost' && missing > 0}
          <span class="badge {exposed > 0 ? 'error' : 'ok'}">{missing}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="status card">
    {#if !store.project?.system}
      <div class="row small"><span class="dot" style="background:var(--muted)"></span> No key system yet</div>
    {:else if errors > 0}
      <div class="row small"><span class="dot" style="background:var(--danger)"></span> {errors} problem{errors === 1 ? '' : 's'} to fix</div>
    {:else}
      <div class="row small"><span class="dot" style="background:var(--ok)"></span> {store.report?.stats.pairsChecked ?? 0} key–lock pairs clear</div>
    {/if}
    {#if !isTauri}
      <div class="row tiny muted"><Icon name="globe" size={13} /> Web demo · runs in your browser</div>
    {/if}
  </div>

  <div class="foot">
    <button class="btn sm" onclick={() => store.attempt(saveRegister)} title="Save (Ctrl+S)">
      <Icon name={isTauri ? 'save' : 'download'} size={15} />
      {isTauri ? 'Save' : 'Download'}
      {#if store.dirty}<span class="dirty" title="Unsaved changes"></span>{/if}
    </button>
    <button class="btn sm icon" onclick={() => store.undo()} disabled={!store.canUndo} title="Undo (Ctrl+Z)"><Icon name="undo" size={15} /></button>
    <button class="btn sm icon" onclick={() => store.redo()} disabled={!store.canRedo} title="Redo (Ctrl+Shift+Z)"><Icon name="redo" size={15} /></button>
    {#if isTauri}
      <button class="btn sm icon" onclick={() => store.attempt(lockRegister)} title="Lock now"><Icon name="lock" size={15} /></button>
    {:else}
      <button class="btn sm icon" onclick={() => store.attempt(closeRegister)} title="Close"><Icon name="x" size={15} /></button>
    {/if}
  </div>
</aside>

<style>
  aside {
    width: 232px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 12px 12px;
    background: linear-gradient(180deg, #0c1427 0%, #0a1122 100%);
    border-right: 1px solid var(--line);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px 6px;
  }
  .name {
    font-weight: 750;
    letter-spacing: 0.01em;
    font-size: 16px;
  }
  .proj {
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    cursor: pointer;
    font-weight: 550;
    text-align: left;
  }
  nav button:hover {
    background: rgba(255, 255, 255, 0.04);
    color: var(--text);
  }
  nav button.active {
    background: linear-gradient(90deg, rgba(224, 168, 62, 0.16), rgba(224, 168, 62, 0.04));
    color: var(--brass-2);
    box-shadow: inset 2px 0 0 var(--brass);
  }
  .status {
    margin-top: auto;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: rgba(17, 26, 47, 0.7);
  }
  .foot {
    display: flex;
    gap: 6px;
  }
  .foot .btn:first-child {
    flex: 1;
    position: relative;
  }
  .dirty {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--brass);
    position: absolute;
    top: 5px;
    right: 6px;
  }
</style>
