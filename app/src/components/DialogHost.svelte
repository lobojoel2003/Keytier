<script lang="ts">
  import { dialogs } from '../lib/dialogs.svelte';

  let pass = $state('');
  let pass2 = $state('');
  let values = $state<Record<string, string>>({});
  let error = $state('');

  $effect(() => {
    const d = dialogs.current;
    pass = '';
    pass2 = '';
    error = '';
    if (d?.kind === 'form') values = Object.fromEntries(d.opts.fields.map((f) => [f.key, f.value ?? '']));
  });

  function cancel() {
    const d = dialogs.current;
    if (!d) return;
    dialogs.close();
    if (d.kind === 'confirm') d.resolve(false);
    else d.resolve(null);
  }

  function submit(e?: Event) {
    e?.preventDefault();
    const d = dialogs.current;
    if (!d) return;
    if (d.kind === 'confirm') {
      dialogs.close();
      d.resolve(true);
    } else if (d.kind === 'passphrase') {
      if (d.opts.confirm) {
        if (pass.length < 10) return (error = 'Use at least 10 characters — a short sentence works well.');
        if (pass !== pass2) return (error = 'The passphrases do not match.');
      } else if (!pass) {
        return (error = 'Enter the passphrase.');
      }
      dialogs.close();
      d.resolve(pass);
    } else {
      dialogs.close();
      d.resolve({ ...values });
    }
  }

  function autofocus(node: HTMLElement) {
    setTimeout(() => node.focus(), 30);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && dialogs.current && cancel()} />

{#if dialogs.current}
  {@const d = dialogs.current}
  <div class="backdrop" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && cancel()}>
    <div role="dialog" aria-modal="true" aria-label={d.opts.title} class="wrap">
    <form class="modal card" onsubmit={submit}>
      <h2>{d.opts.title}</h2>
      {#if d.opts.body}<p class="body">{d.opts.body}</p>{/if}

      {#if d.kind === 'passphrase'}
        <label class="field">Passphrase
          <input class="input" type="password" autocomplete={d.opts.confirm ? 'new-password' : 'current-password'} bind:value={pass} use:autofocus />
        </label>
        {#if d.opts.confirm}
          <label class="field">Repeat passphrase
            <input class="input" type="password" autocomplete="new-password" bind:value={pass2} />
          </label>
          <p class="hint">The register is encrypted with this passphrase (Argon2id + XChaCha20-Poly1305). There is no recovery if it is lost — store it in your password manager.</p>
        {/if}
      {:else if d.kind === 'form'}
        {#each d.opts.fields as f, i (f.key)}
          <label class="field">{f.label}
            {#if i === 0}
              <input class="input" type={f.type ?? 'text'} placeholder={f.placeholder} bind:value={values[f.key]} use:autofocus />
            {:else}
              <input class="input" type={f.type ?? 'text'} placeholder={f.placeholder} bind:value={values[f.key]} />
            {/if}
          </label>
        {/each}
      {/if}

      {#if error}<p class="error">{error}</p>{/if}

      <div class="row actions">
        <button type="button" class="btn ghost" onclick={cancel}>Cancel</button>
        {#if d.kind === 'confirm'}
          <button type="submit" class="btn {d.opts.danger ? 'danger' : 'primary'}" use:autofocus>{d.opts.confirm ?? 'Continue'}</button>
        {:else}
          <button type="submit" class="btn primary">{d.kind === 'passphrase' ? (d.opts.submit ?? 'Unlock') : (d.opts.submit ?? 'Save')}</button>
        {/if}
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(3, 7, 18, 0.62);
    backdrop-filter: blur(3px);
    display: grid;
    place-items: center;
    z-index: 50;
    animation: fade 0.12s ease-out;
  }
  .wrap {
    display: contents;
  }
  .modal {
    width: min(460px, calc(100vw - 32px));
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    box-shadow: var(--shadow);
    animation: rise 0.16s ease-out;
  }
  .body {
    color: var(--text-2);
    white-space: pre-line;
  }
  .hint {
    font-size: 12px;
    color: var(--muted);
  }
  .error {
    color: #ffb3b1;
    font-size: 13px;
  }
  .actions {
    justify-content: flex-end;
    margin-top: 4px;
  }
  @keyframes fade { from { opacity: 0; } }
  @keyframes rise { from { opacity: 0; transform: translateY(6px) scale(0.99); } }
</style>
