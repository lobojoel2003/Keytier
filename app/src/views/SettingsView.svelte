<script lang="ts">
  import { store } from '../lib/store.svelte';
  import { call, isTauri } from '../lib/engine';
  import { dialogs } from '../lib/dialogs.svelte';
  import { saveAs } from '../lib/actions';
  import { buildInfo, fileToBase64, pickFile, vault, type BuildInfo } from '../lib/platform';
  import type { ReceiptVerification } from '../lib/types';
  import ViewHeader from '../components/ViewHeader.svelte';
  import Icon from '../components/Icon.svelte';

  const p = $derived(store.project!);
  let info = $state<BuildInfo | null>(null);
  let engine = $state('');
  let fingerprint = $state('');
  let verification = $state<ReceiptVerification | null>(null);

  $effect(() => {
    void buildInfo().then((b) => (info = b));
    void call<{ version: string }>('version').then((v) => (engine = v.version));
  });
  $effect(() => {
    const key = p.signing?.publicKey;
    if (key) void call<string>('fingerprint', { publicKey: key }).then((f) => (fingerprint = f));
  });

  function begin() {
    store.checkpoint();
  }

  async function verifyReceipt() {
    const file = await pickFile('application/pdf,.pdf');
    if (!file) return;
    await store.attempt(async () => {
      verification = await call<ReceiptVerification>('verifyReceipt', { pdf: await fileToBase64(file), expectedKey: p.signing?.publicKey ?? null });
    });
  }

  async function changePassphrase() {
    const current = await dialogs.passphrase({ title: 'Current passphrase', submit: 'Next' });
    if (current === null) return;
    const next = await dialogs.passphrase({ title: 'New passphrase', confirm: true, submit: 'Change passphrase' });
    if (next === null) return;
    await store.attempt(async () => {
      await vault.save(store.snapshot());
      await vault.changePassphrase(current, next);
      store.dirty = false;
    }, 'Passphrase changed and register re-encrypted');
  }
</script>

<div class="view">
  <ViewHeader title="Settings" subtitle="Register details, costs, security and verification" />
  <div class="content">
    <section class="card pad stack">
      <h3>Register</h3>
      <div class="grid2">
        <label class="field">Site name<input class="input" value={p.meta.name} onfocus={begin} oninput={(e) => { p.meta.name = e.currentTarget.value; store.touch(); }} /></label>
        <label class="field">Organization<input class="input" value={p.meta.organization} onfocus={begin} oninput={(e) => { p.meta.organization = e.currentTarget.value; store.touch(); }} /></label>
      </div>
      <label class="field">Notes<textarea class="input" rows="3" value={p.meta.notes} onfocus={begin} oninput={(e) => { p.meta.notes = e.currentTarget.value; store.touch(); }}></textarea></label>
      <p class="tiny muted">Created {p.meta.createdAt.slice(0, 10)} · format v{p.format}</p>
    </section>

    <section class="card pad stack">
      <h3>Rekey costs</h3>
      <p class="small muted">Used to rank rekey plans for lost keys.</p>
      <div class="grid3">
        <label class="field">Per cylinder re-pinned<input class="input" type="number" min="0" step="1" value={p.settings.cylinderCost} onfocus={begin} oninput={(e) => { p.settings.cylinderCost = Math.max(0, +e.currentTarget.value || 0); store.touch(); }} /></label>
        <label class="field">Per key cut<input class="input" type="number" min="0" step="1" value={p.settings.keyCost} onfocus={begin} oninput={(e) => { p.settings.keyCost = Math.max(0, +e.currentTarget.value || 0); store.touch(); }} /></label>
        <label class="field">Currency<input class="input" maxlength="3" value={p.settings.currency} onfocus={begin} oninput={(e) => { p.settings.currency = e.currentTarget.value.toUpperCase(); store.touch(); }} /></label>
      </div>
    </section>

    <section class="card pad stack">
      <h3>Security</h3>
      <div class="grid2">
        <div class="stack tight">
          <span class="eyebrow">Encryption</span>
          <p class="small">Argon2id (64 MiB, 3 passes) derives the key; XChaCha20-Poly1305 encrypts and authenticates the whole register. {isTauri ? 'The key stays in the native process, never in the web view.' : 'In the web demo everything happens in your browser.'}</p>
          <div class="row">
            {#if isTauri}
              <button class="btn" onclick={changePassphrase} disabled={!store.path}><Icon name="lock" size={15} /> Change passphrase</button>
            {/if}
            <button class="btn" onclick={() => store.attempt(saveAs)}><Icon name="save" size={15} /> {isTauri ? 'Save a copy as…' : 'Download encrypted'}</button>
          </div>
        </div>
        {#if isTauri}
          <label class="field">Auto-lock after (minutes, 0 = never)
            <input class="input" type="number" min="0" max="240" value={p.settings.autolockMinutes} onfocus={begin} oninput={(e) => { p.settings.autolockMinutes = Math.max(0, Math.min(240, +e.currentTarget.value || 0)); store.touch(); }} />
          </label>
        {/if}
      </div>
      <div class="divider"></div>
      <div class="grid2">
        <div class="stack tight">
          <span class="eyebrow">Receipt signing key</span>
          <p class="small">Ed25519. Fingerprint printed on every receipt:</p>
          <p class="mono fp">{fingerprint || '—'}</p>
        </div>
        <div class="stack tight">
          <span class="eyebrow">Verify a receipt</span>
          <p class="small">Check that a printed receipt PDF was signed by this register and has not been altered.</p>
          <button class="btn" onclick={verifyReceipt}><Icon name="receipt" size={15} /> Choose receipt PDF…</button>
          {#if verification}
            <div class="verify {verification.valid ? 'ok' : 'bad'}">
              <Icon name={verification.valid ? 'check' : 'alert'} size={16} />
              <div>
                <b>{verification.message}</b>
                {#if verification.payload}<p class="tiny muted">{verification.payload.copyStamp} · issued {verification.payload.issuedAt.slice(0, 10)} · {verification.payload.doors.length} doors · signer {verification.fingerprint}</p>{/if}
              </div>
            </div>
          {/if}
        </div>
      </div>
    </section>

    <section class="card pad stack">
      <h3>About</h3>
      {#if info}
        <p class="small">Keytier {info.version} · build {info.build} · {info.commit}{info.date ? ` · ${info.date}` : ''} · engine {engine} · {info.platform}</p>
      {/if}
      <p class="small muted">Desktop app GPL-3.0-or-later · keytier-core Apache-2.0. Built-in depth profiles carry commonly published values — confirm them with the manufacturer before cutting keys.</p>
    </section>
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
    padding: 18px 24px 40px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 980px;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .grid3 {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 16px;
  }
  .fp {
    font-size: 15px;
    letter-spacing: 0.06em;
    color: var(--brass-2);
  }
  .verify {
    display: flex;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 9px;
  }
  .verify.ok {
    background: rgba(62, 207, 142, 0.08);
    border: 1px solid rgba(62, 207, 142, 0.35);
    color: #b9f5d9;
  }
  .verify.bad {
    background: rgba(242, 95, 92, 0.08);
    border: 1px solid rgba(242, 95, 92, 0.4);
    color: #ffc9c7;
  }
</style>
