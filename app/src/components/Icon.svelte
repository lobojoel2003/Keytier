<script lang="ts">
  // Small stroke icon set drawn for Keytier (24×24 grid).
  type Name =
    | 'plan' | 'tiers' | 'chart' | 'register' | 'lost' | 'audit' | 'settings' | 'key' | 'lock' | 'unlock' | 'save'
    | 'plus' | 'trash' | 'door' | 'undo' | 'redo' | 'download' | 'upload' | 'check' | 'x' | 'eye' | 'eye-off'
    | 'search' | 'room' | 'cursor' | 'hand' | 'fit' | 'shield' | 'alert' | 'file' | 'sparkle' | 'user' | 'receipt'
    | 'refresh' | 'arrow-right' | 'chevron' | 'dice' | 'layers' | 'globe';
  let { name, size = 18 }: { name: Name; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if name === 'plan'}
    <rect x="3" y="3" width="18" height="18" rx="2" /><path d="M3 10h8v11M11 3v4M15 10h6M15 10v4" />
  {:else if name === 'tiers'}
    <rect x="9" y="2.5" width="6" height="4.5" rx="1" /><rect x="3" y="17" width="5" height="4.5" rx="1" /><rect x="9.5" y="17" width="5" height="4.5" rx="1" /><rect x="16" y="17" width="5" height="4.5" rx="1" /><path d="M12 7v5M5.5 17v-2.5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2V17M12 12v5" />
  {:else if name === 'chart'}
    <rect x="3" y="4" width="18" height="16" rx="2" /><path d="M3 9h18M3 14.5h18M9 4v16M15 4v16" />
  {:else if name === 'register'}
    <circle cx="9" cy="8" r="3.2" /><path d="M3.5 19.5c.6-3.2 2.8-5 5.5-5s4.9 1.8 5.5 5" /><circle cx="17.5" cy="9.5" r="2" /><path d="M17.5 11.5v6l1.5-1.2M17.5 15h1.6" />
  {:else if name === 'lost'}
    <path d="M12 3 2.8 19a1.2 1.2 0 0 0 1 1.8h16.4a1.2 1.2 0 0 0 1-1.8Z" /><path d="M12 9.5v4.5M12 17.2v.1" />
  {:else if name === 'audit'}
    <path d="M12 2.8 4.5 6v5.6c0 4.6 3.1 8.2 7.5 9.6 4.4-1.4 7.5-5 7.5-9.6V6Z" /><path d="m8.8 12.2 2.2 2.2 4.4-4.6" />
  {:else if name === 'settings'}
    <circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-2.7 1.1V21a2 2 0 0 1-4 0v-.1a1.6 1.6 0 0 0-2.7-1.1l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0-1.1-2.7H3a2 2 0 0 1 0-4h.1a1.6 1.6 0 0 0 1.1-2.7l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 2.7-1.1V3a2 2 0 0 1 4 0v.1a1.6 1.6 0 0 0 2.7 1.1l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0 1.1 2.7H21a2 2 0 0 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1.3Z" />
  {:else if name === 'key'}
    <circle cx="7.5" cy="14.5" r="4" /><path d="m10.3 11.7 9.2-9.2M16.5 5.5l2.5 2.5M14 8l2 2" />
  {:else if name === 'lock'}
    <rect x="4.5" y="10.5" width="15" height="10.5" rx="2" /><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" />
  {:else if name === 'unlock'}
    <rect x="4.5" y="10.5" width="15" height="10.5" rx="2" /><path d="M8 10.5V7.5a4 4 0 0 1 7.6-1.7" />
  {:else if name === 'save'}
    <path d="M5 3h11l4 4v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4a1 1 0 0 1 1-1Z" /><path d="M8 3v5h7V3M8 21v-6h8v6" />
  {:else if name === 'plus'}
    <path d="M12 5v14M5 12h14" />
  {:else if name === 'trash'}
    <path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />
  {:else if name === 'door'}
    <path d="M5 21V4.5a1.5 1.5 0 0 1 1.5-1.5h11A1.5 1.5 0 0 1 19 4.5V21M3 21h18" /><circle cx="15.5" cy="12.5" r=".9" fill="currentColor" />
  {:else if name === 'undo'}
    <path d="M9 14 4 9l5-5" /><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
  {:else if name === 'redo'}
    <path d="m15 14 5-5-5-5" /><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" />
  {:else if name === 'download'}
    <path d="M12 3v12M7 10l5 5 5-5M4 20h16" />
  {:else if name === 'upload'}
    <path d="M12 21V9M7 14l5-5 5 5M4 4h16" />
  {:else if name === 'check'}
    <path d="m5 12.5 4.5 4.5L19 7.5" />
  {:else if name === 'x'}
    <path d="M6 6l12 12M18 6 6 18" />
  {:else if name === 'eye'}
    <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Z" /><circle cx="12" cy="12" r="3" />
  {:else if name === 'eye-off'}
    <path d="M3 3l18 18M10.6 5.6A9.8 9.8 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-3 3.7M6.5 6.6C4 8.3 2.5 12 2.5 12S6 18.5 12 18.5a9.5 9.5 0 0 0 4.4-1.1M9.9 9.9a3 3 0 0 0 4.2 4.2" />
  {:else if name === 'search'}
    <circle cx="11" cy="11" r="6.5" /><path d="m20 20-4.2-4.2" />
  {:else if name === 'room'}
    <rect x="3.5" y="5" width="17" height="14" rx="1.5" stroke-dasharray="3 2.2" />
  {:else if name === 'cursor'}
    <path d="m5 3 14 7-6.2 1.8L10.5 18Z" />
  {:else if name === 'hand'}
    <path d="M8 13V5.5a1.5 1.5 0 0 1 3 0V12M11 11V4a1.5 1.5 0 0 1 3 0v7M14 11V5.5a1.5 1.5 0 0 1 3 0V14a7 7 0 0 1-7 7h-.5a6 6 0 0 1-4.6-2.2L3 15.5a1.6 1.6 0 0 1 2.4-2l2.6 2.5" />
  {:else if name === 'fit'}
    <path d="M4 9V5a1 1 0 0 1 1-1h4M15 4h4a1 1 0 0 1 1 1v4M20 15v4a1 1 0 0 1-1 1h-4M9 20H5a1 1 0 0 1-1-1v-4" />
  {:else if name === 'shield'}
    <path d="M12 2.8 4.5 6v5.6c0 4.6 3.1 8.2 7.5 9.6 4.4-1.4 7.5-5 7.5-9.6V6Z" />
  {:else if name === 'alert'}
    <circle cx="12" cy="12" r="9" /><path d="M12 7.5v5.5M12 16.4v.1" />
  {:else if name === 'file'}
    <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8Z" /><path d="M14 3v5h5" />
  {:else if name === 'sparkle'}
    <path d="M12 3c.6 3.6 2.4 5.4 6 6-3.6.6-5.4 2.4-6 6-.6-3.6-2.4-5.4-6-6 3.6-.6 5.4-2.4 6-6ZM19 15c.3 1.6 1 2.3 2.5 2.5-1.5.3-2.2 1-2.5 2.5-.3-1.5-1-2.2-2.5-2.5 1.5-.2 2.2-.9 2.5-2.5Z" />
  {:else if name === 'user'}
    <circle cx="12" cy="8" r="3.5" /><path d="M5 20c.7-3.6 3.4-5.6 7-5.6s6.3 2 7 5.6" />
  {:else if name === 'receipt'}
    <path d="M6 3h12v18l-2-1.4-2 1.4-2-1.4-2 1.4-2-1.4L6 21Z" /><path d="M9 8h6M9 12h6M9 16h3" />
  {:else if name === 'refresh'}
    <path d="M20 11a8 8 0 0 0-14.6-4.5L4 8M4 4v4h4M4 13a8 8 0 0 0 14.6 4.5L20 16M20 20v-4h-4" />
  {:else if name === 'arrow-right'}
    <path d="M5 12h14M13 6l6 6-6 6" />
  {:else if name === 'chevron'}
    <path d="m9 6 6 6-6 6" />
  {:else if name === 'dice'}
    <rect x="4" y="4" width="16" height="16" rx="3" /><circle cx="9" cy="9" r=".8" fill="currentColor" /><circle cx="15" cy="15" r=".8" fill="currentColor" /><circle cx="15" cy="9" r=".8" fill="currentColor" /><circle cx="9" cy="15" r=".8" fill="currentColor" />
  {:else if name === 'layers'}
    <path d="m12 3 9 5-9 5-9-5Z" /><path d="m3 13 9 5 9-5" />
  {:else if name === 'globe'}
    <circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
  {/if}
</svg>
