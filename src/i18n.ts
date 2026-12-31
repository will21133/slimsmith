// Interface strings. English and Simplified Chinese.
import { useSyncExternalStore } from 'react';

export type Lang = 'en' | 'zh';

const en = {
  cancel: 'Cancel',
  close: 'Close',
  confirm: 'Confirm',
  copied: 'Copied',
  copy: 'Copy',
  copyFailed: 'Could not copy; select the text and copy it instead.',
  delete: 'Move to bin',
  showInFolder: 'Show in folder',
};

type Dict = typeof en;
export type Key = keyof Dict;

const zh: Dict = {
  cancel: '取消',
  close: '关闭',
  confirm: '确定',
  copied: '已复制',
  copy: '复制',
  copyFailed: '复制失败，请选中文字后手动复制。',
  delete: '移到废纸篓',
  showInFolder: '在文件夹中显示',
};

const dicts: Record<Lang, Dict> = { en, zh };

function initial(): Lang {
  try {
    const saved = localStorage.getItem('slimsmith.lang');
    if (saved === 'en' || saved === 'zh') return saved;
  } catch {
    /* storage may be unavailable */
  }
  return typeof navigator !== 'undefined' && /^zh/i.test(navigator.language) ? 'zh' : 'en';
}

let current: Lang = initial();
const listeners = new Set<() => void>();

export function setLang(l: Lang) {
  current = l;
  try {
    localStorage.setItem('slimsmith.lang', l);
  } catch {
    /* ignore */
  }
  document.documentElement.lang = l === 'zh' ? 'zh-CN' : 'en';
  listeners.forEach((f) => f());
}

export function getLang(): Lang {
  return current;
}

export function useLang(): Lang {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => current,
  );
}

export function t(key: Key, vars?: Record<string, string | number>): string {
  let s = dicts[current][key] ?? en[key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
  return s;
}

/** Message of an error from the service or core, in the current language. */
export function errText(e: unknown): string {
  // The engine says it in both languages; other errors have a message, some are plain text
  const x = e as { en?: string; zh?: string; message?: string } | null | undefined;
  return (current === 'zh' ? x?.zh : x?.en) || x?.en || x?.message || (typeof e === 'string' ? e : L('Something went wrong.', '出错了。'));
}

/** A {en, zh} message in the current language. */
export function loc(m: { en: string; zh: string }): string {
  return current === 'zh' ? m.zh : m.en;
}

/** Text written next to where it is used, in both languages. */
export const L = (en: string, zh: string): string => (current === 'zh' ? zh : en);

/** Dates follow the language of the interface, not of the computer. */
export const fmtDate = (d: string | number, time = false): string => new Date(d).toLocaleString(current === 'zh' ? 'zh-CN' : 'en-GB', time ? { dateStyle: 'medium', timeStyle: 'short' } : { dateStyle: 'medium' });
