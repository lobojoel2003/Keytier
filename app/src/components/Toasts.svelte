<script lang="ts">
  import { store } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
</script>

<div class="toasts" aria-live="polite">
  {#each store.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <Icon name={t.kind === 'error' ? 'alert' : t.kind === 'info' ? 'sparkle' : 'check'} size={16} />
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 18px;
    bottom: 18px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 60;
    pointer-events: none;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 9px;
    max-width: 420px;
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--panel-2);
    border: 1px solid var(--line-2);
    box-shadow: var(--shadow);
    font-size: 13px;
    animation: slide 0.18s ease-out;
  }
  .toast.ok :global(svg) { color: var(--ok); }
  .toast.info :global(svg) { color: var(--brass-2); }
  .toast.error { border-color: rgba(242, 95, 92, 0.5); }
  .toast.error :global(svg) { color: var(--danger); }
  @keyframes slide { from { opacity: 0; transform: translateY(8px); } }
</style>
