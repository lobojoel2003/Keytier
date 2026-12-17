// Key copy actions shared by the Register and Lost views.

import { dialogs } from './dialogs.svelte';
import { saveBytes } from './platform';
import { store } from './store.svelte';
import type { Project } from './types';

export async function cutAndIssue(nodeId: string, personId: string, due: string | null) {
  await store.attempt(async () => {
    const { ids } = await store.exec<{ project: Project; ids: string[] }>('cut', { nodeId, count: 1 });
    await store.exec('issue', { copyId: ids[0], personId, due: due || null });
  }, `Issued ${store.node(nodeId)?.symbol ?? 'key'} to ${store.person(personId)?.name ?? 'holder'}`);
}

export async function issueFromStock(copyId: string, personId: string, due: string | null) {
  await store.attempt(() => store.exec('issue', { copyId, personId, due: due || null }), `Issued ${store.stamp(copyId)}`);
}

export async function cutCopy(nodeId: string) {
  await store.attempt(() => store.exec('cut', { nodeId, count: 1 }), 'Copy cut into stock');
}

export async function returnCopy(copyId: string) {
  await store.attempt(() => store.exec('return', { copyId }), `${store.stamp(copyId)} returned`);
}

export async function recut(copyId: string) {
  await store.attempt(() => store.exec('recut', { copyId }), `${store.stamp(copyId)} recut to the current bitting`);
}

export async function destroy(copyId: string) {
  const ok = await dialogs.confirm({ title: `Destroy ${store.stamp(copyId)}?`, body: 'Record that this key was physically destroyed.', confirm: 'Destroy', danger: true });
  if (ok) await store.attempt(() => store.exec('destroy', { copyId }), 'Recorded as destroyed');
}

export async function found(copyId: string) {
  await store.attempt(() => store.exec('markFound', { copyId }), `${store.stamp(copyId)} recovered`);
}

export async function reportMissing(copyId: string, stolen: boolean) {
  const stamp = store.stamp(copyId);
  const v = await dialogs.form({
    title: `Report ${stamp} ${stolen ? 'stolen' : 'lost'}`,
    body: 'Keytier will show every door this key still opens and the smallest rekey that closes the gap.',
    fields: [{ key: 'note', label: 'What happened (optional)', placeholder: stolen ? 'e.g. bag taken from car' : 'e.g. last seen in the gym' }],
    submit: `Report ${stolen ? 'stolen' : 'lost'}`,
  });
  if (!v) return;
  const res = await store.attempt(() => store.exec('markMissing', { copyId, stolen, note: v.note ?? '' }));
  if (res) {
    store.lostCopy = copyId;
    store.view = 'lost';
  }
}

export async function receipt(issuanceId: string) {
  await store.attempt(async () => {
    const res = await store.exec<{ project: Project; pdf: string; receipt: { payload: { receiptNo: string; holder: string } } }>('receipt', { issuanceId });
    const r = res.receipt.payload;
    const path = await saveBytes(`receipt-${r.receiptNo}.pdf`, res.pdf, 'pdf', 'PDF');
    if (path) store.toast(`Signed receipt ${r.receiptNo} for ${r.holder}`);
  });
}

export function openIssuance(copyId: string) {
  return store.project?.issuances.filter((i) => i.copyId === copyId && !i.returnedAt).at(-1);
}
