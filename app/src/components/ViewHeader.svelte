<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, subtitle = '', actions }: { title: string; subtitle?: string; actions?: Snippet } = $props();
</script>

<header>
  <div class="grow">
    <h1>{title}</h1>
    {#if subtitle}<p class="muted small">{subtitle}</p>{/if}
  </div>
  {#if actions}<div class="row">{@render actions()}</div>{/if}
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 18px 24px 14px;
    border-bottom: 1px solid var(--line);
    background: linear-gradient(180deg, rgba(17, 26, 47, 0.6), transparent);
  }
  h1 {
    font-size: 20px;
  }
</style>
