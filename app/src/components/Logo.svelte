<script lang="ts">
  let { size = 32 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 64 64" aria-label="Keytier">
  <defs>
    <linearGradient id="kt-b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f8d488" /><stop offset="1" stop-color="#d6962a" /></linearGradient>
    <linearGradient id="kt-n" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#14224a" /><stop offset="1" stop-color="#0a1226" /></linearGradient>
  </defs>
  <rect width="64" height="64" rx="14" fill="url(#kt-n)" />
  <circle cx="20" cy="28" r="9.5" fill="none" stroke="url(#kt-b)" stroke-width="5.5" />
  <circle cx="20" cy="28" r="2.6" fill="#0a1226" />
  <path d="M29 25.2h25.5v5.6H51v12.2h-5.6V30.8h-2.6v9h-5.6v-9h-2.6v5.8H29z" fill="url(#kt-b)" />
</svg>
