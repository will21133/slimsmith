// The engine answers to a name and what is wanted: in the program through Tauri, in development over HTTP.
import { invoke, isTauri } from '@tauri-apps/api/core';

export interface Problem { en: string; zh: string }
export interface Chat { path: string; tool: 'claude' | 'codex'; project: string; title: string; size: number; disk: number; modified: number; slim: boolean; was: number; guess: number | null }
export interface Job { what: '' | 'look' | 'shrink' | 'restore' | 'copies'; running: boolean; stopping: boolean; done: number; of: number; files: number; before: number; after: number; added: number; left: number; failed: [string, Problem][]; error: Problem | null }
export interface Settings { days: number; auto: boolean }
export interface State { chats: Chat[]; pictures: { count: number; size: number; path: string }; free: number | null; settings: Settings; version: string; job: Job; works_path: string[] }
export interface Work { path: string; disk: number; files: number; modified: number; git: boolean; again: [string, number][]; holds: [string, number][] }
export interface Copy { path: string; main: string; branch: string | null; by: '' | 'claude' | 'codex'; disk: number; files: number; modified: number; changed: string[]; changed_count: number; ignored: [string, number][]; ignored_count: number; loose: number; locked: boolean; unfinished: boolean; busy: boolean; holds: boolean; known: boolean; spare: boolean }
export interface Extra { key: string; path: string; disk: number; items: string[]; close: string | null; count: number }

export async function call<T = null>(name: string, args: object = {}): Promise<T> {
  if (isTauri()) return invoke<T>('call', { name, args });
  const r = await fetch('/call', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name, args }) }), d = await r.json();
  if (!r.ok) throw d;
  return d as T;
}
export const show = (path: string) => (isTauri() ? invoke('show', { path }) : Promise.resolve());
export const connect = () => (isTauri() ? invoke<string>('program') : Promise.resolve('/Applications/Slimsmith.app/Contents/MacOS/slimsmith'));
export const tested = (result: object) => invoke('tested', { result });
