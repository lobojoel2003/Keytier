// Promise-based modal dialogs rendered by DialogHost.

export interface ConfirmOpts { title: string; body?: string; confirm?: string; danger?: boolean }
export interface PassOpts { title: string; body?: string; confirm?: boolean; submit?: string }
export interface FormField { key: string; label: string; value?: string; placeholder?: string; type?: string }
export interface FormOpts { title: string; body?: string; fields: FormField[]; submit?: string }

type Pending =
  | { kind: 'confirm'; opts: ConfirmOpts; resolve: (v: boolean) => void }
  | { kind: 'passphrase'; opts: PassOpts; resolve: (v: string | null) => void }
  | { kind: 'form'; opts: FormOpts; resolve: (v: Record<string, string> | null) => void };

class Dialogs {
  current = $state<Pending | null>(null);

  confirm(opts: ConfirmOpts): Promise<boolean> {
    return new Promise((resolve) => (this.current = { kind: 'confirm', opts, resolve }));
  }
  passphrase(opts: PassOpts): Promise<string | null> {
    return new Promise((resolve) => (this.current = { kind: 'passphrase', opts, resolve }));
  }
  form(opts: FormOpts): Promise<Record<string, string> | null> {
    return new Promise((resolve) => (this.current = { kind: 'form', opts, resolve }));
  }
  close() {
    this.current = null;
  }
}

export const dialogs = new Dialogs();
