<script lang="ts">
  import { store } from './lib/store.svelte';
  import { isTauri } from './lib/engine';
  import { lockRegister, openRegister, saveRegister } from './lib/actions';
  import Sidebar from './components/Sidebar.svelte';
  import Toasts from './components/Toasts.svelte';
  import DialogHost from './components/DialogHost.svelte';
  import Welcome from './views/Welcome.svelte';
  import PlanView from './views/PlanView.svelte';
  import TiersView from './views/TiersView.svelte';
  import ChartView from './views/ChartView.svelte';
  import RegisterView from './views/RegisterView.svelte';
  import LostView from './views/LostView.svelte';
  import AuditView from './views/AuditView.svelte';
  import SettingsView from './views/SettingsView.svelte';

  // Open a register the app was launched with (file association).
  $effect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    void (async () => {
      const { invoke } = await import('@tauri-apps/api/core');
      const { listen } = await import('@tauri-apps/api/event');
      const path = await invoke<string | null>('startup_file');
      if (path && !store.project) void store.attempt(() => openRegister(path));
      unlisten = await listen<string>('keytier://open', (e) => {
        if (!store.project) void store.attempt(() => openRegister(e.payload));
        else store.toast('Close the current register to open another', 'info');
      });
    })();
    return () => unlisten?.();
  });

  function onKey(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod || !store.project) return;
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    if (e.key.toLowerCase() === 's') {
      e.preventDefault();
      void store.attempt(saveRegister);
    } else if (!typing && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) store.redo();
      else store.undo();
    } else if (!typing && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      store.redo();
    }
  }

  // Auto-lock the desktop vault after inactivity.
  let idle = 0;
  $effect(() => {
    if (!isTauri || !store.project) return;
    const minutes = store.project.settings.autolockMinutes;
    if (!minutes) return;
    idle = Date.now();
    const bump = () => (idle = Date.now());
    const events = ['pointerdown', 'keydown', 'wheel', 'pointermove'] as const;
    for (const ev of events) window.addEventListener(ev, bump, { passive: true });
    const t = setInterval(() => {
      if (Date.now() - idle > minutes * 60_000 && store.project) {
        void store.attempt(lockRegister).then(() => store.toast('Locked after inactivity', 'info'));
      }
    }, 15_000);
    return () => {
      clearInterval(t);
      for (const ev of events) window.removeEventListener(ev, bump);
    };
  });

  $effect(() => {
    const warn = (e: BeforeUnloadEvent) => {
      if (store.dirty && !isTauri) e.preventDefault();
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  });
</script>

<svelte:window onkeydown={onKey} />

{#if store.project}
  <div class="shell">
    <Sidebar />
    <main>
      {#if store.view === 'plan'}<PlanView />
      {:else if store.view === 'tiers'}<TiersView />
      {:else if store.view === 'chart'}<ChartView />
      {:else if store.view === 'register'}<RegisterView />
      {:else if store.view === 'lost'}<LostView />
      {:else if store.view === 'audit'}<AuditView />
      {:else}<SettingsView />{/if}
    </main>
  </div>
{:else}
  <Welcome />
{/if}

<Toasts />
<DialogHost />

<style>
  .shell {
    display: flex;
    height: 100%;
  }
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
</style>
