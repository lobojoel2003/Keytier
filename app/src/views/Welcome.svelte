<script lang="ts">
  import { isTauri } from '../lib/engine';
  import { lastPath, newRegister, openRegister, trySample } from '../lib/actions';
  import { store } from '../lib/store.svelte';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';

  let name = $state('');
  let org = $state('');
  let creating = $state(false);
  const last = lastPath();
</script>

<div class="welcome">
  <div class="hero">
    <Logo size={64} />
    <h1>Keytier</h1>
    <p class="lead">Plan the master key hierarchy. Keep the living register of doors, keys and holders. Know exactly what a lost key opens.</p>
  </div>

  <div class="cards">
    <button class="card action" onclick={() => store.attempt(trySample)}>
      <Icon name="sparkle" size={22} />
      <h3>Explore the sample school</h3>
      <p class="muted small">A fictional elementary school with 23 doors, 12 roles and keys already issued.</p>
    </button>

    <div class="card action form">
      <Icon name="plus" size={22} />
      <h3>Start a new register</h3>
      {#if creating}
        <input class="input" placeholder="Site name, e.g. North Campus" bind:value={name} />
        <input class="input" placeholder="Organization (optional)" bind:value={org} />
        <button class="btn primary" onclick={() => store.attempt(() => newRegister(name, org))}>Create</button>
      {:else}
        <p class="muted small">Draw the building, drag roles onto rooms, and let Keytier propose the tiers.</p>
        <button class="btn" onclick={() => (creating = true)}>New register</button>
      {/if}
    </div>

    <button class="card action" onclick={() => store.attempt(() => openRegister())}>
      <Icon name="unlock" size={22} />
      <h3>Open a register</h3>
      <p class="muted small">Unlock an encrypted <code>.keytier</code> file{isTauri ? '' : ' (decrypted in your browser)'}.</p>
    </button>
  </div>

  {#if last}
    <button class="btn ghost reopen" onclick={() => store.attempt(() => openRegister(last))}>
      <Icon name="lock" size={15} /> Unlock {last.split(/[\\/]/).pop()}
    </button>
  {/if}

  <p class="foot muted small">
    {#if isTauri}
      Registers stay on this device, encrypted with your passphrase.
    {:else}
      Web demo: everything runs in your browser with the same Rust engine as the desktop app. Nothing is uploaded.
    {/if}
  </p>
</div>

<style>
  .welcome {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 34px;
    padding: 40px;
    background:
      radial-gradient(900px 500px at 50% -10%, rgba(224, 168, 62, 0.12), transparent 60%),
      radial-gradient(900px 600px at 80% 120%, rgba(90, 169, 255, 0.1), transparent 60%),
      var(--bg);
  }
  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    text-align: center;
  }
  h1 {
    font-size: 40px;
    letter-spacing: -0.03em;
  }
  .lead {
    max-width: 560px;
    color: var(--text-2);
    font-size: 16px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(3, 260px);
    gap: 16px;
  }
  .action {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 20px;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.15s, transform 0.15s, background 0.15s;
  }
  .action.form {
    cursor: default;
  }
  .action :global(svg) {
    color: var(--brass-2);
  }
  button.action:hover {
    border-color: rgba(224, 168, 62, 0.55);
    background: var(--panel-2);
    transform: translateY(-2px);
  }
  .foot {
    max-width: 560px;
    text-align: center;
  }
  @media (max-width: 900px) {
    .cards {
      grid-template-columns: 1fr;
    }
  }
</style>
