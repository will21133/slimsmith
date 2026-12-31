// What AI tools keep on the disk: chats that can be made slim, session folders to look through, and the rest.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Check, ChevronRight, Copy, FolderOpen, FolderGit2, GitBranch, Languages, Plug, RotateCcw, Square, Trash2 } from 'lucide-react';
import { call, connect, show, tested, type Chat, type Copy as Tree, type Extra, type Job, type Problem, type Settings, type State, type Work } from './api.ts';
import { errText, getLang, L, setLang, t, useLang } from './i18n.ts';
import { Confirm, Modal, NumberInput, Segmented, toast, Toasts } from './ui.tsx';

export const size = (n: number) => (n < 500 ? '0 KB' : n >= 9.95e8 ? `${(n / 1e9).toFixed(n >= 9.95e9 ? 0 : 1)} GB` : n >= 9.95e5 ? `${Math.round(n / 1e6)} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`);
const ago = (s: number) => { const d = Math.floor((Date.now() / 1000 - s) / 86400); return d < 1 ? L('today', '今天') : d < 2 ? L('yesterday', '昨天') : d < 60 ? L(`${d} days ago`, `${d} 天前`) : d < 700 ? L(`${Math.round(d / 30)} months ago`, `${Math.round(d / 30)} 个月前`) : L(`${Math.round(d / 365)} years ago`, `${Math.round(d / 365)} 年前`); };
const last = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
/** A chat without a request of a person: started by another agent */
const unnamed = (c: Chat) => { const d = last(c.path).match(/^rollout-\d{4}-(\d\d)-(\d\d)T(\d\d)-(\d\d)/); return d ? L(`Started by an agent, ${d[1]}-${d[2]} ${d[3]}:${d[4]}`, `由代理启动，${d[1]}-${d[2]} ${d[3]}:${d[4]}`) : /subagents/.test(c.path) ? L('Subagent', '子代理') : last(c.path); };
/** Windows does not mind the kind of slash or large and small letters */
const plain = (p: string) => (/^[a-z]:[\\/]/i.test(p) ? p.replace(/\\/g, '/').toLowerCase() : p);
/** The two folders above */
const up = (p: string) => { const l = p.split(/[\\/]/).filter(Boolean).slice(0, -1); return `${l.length > 2 ? '…/' : ''}${l.slice(-2).join('/')}`; };
const sum = (l: number[]) => l.reduce((a, b) => a + b, 0);
/** Expected gain; a chat nobody has looked into yet counts as nothing */
const gain = (c: Chat) => (c.slim || c.guess === null ? 0 : Math.max(0, c.disk - c.guess));
const fail = (e: unknown) => toast(errText(e), 'error');
type Page = 'chats' | 'copies' | 'works' | 'others';

export function Logo() {
  return (
    <span className="logo">
      <svg width="22" height="22" viewBox="0 0 32 32" aria-hidden><rect x="1" y="1" width="30" height="30" rx="7" fill="#2c6b4f" /><rect x="8" y="14.4" width="16" height="3.2" rx="1.6" fill="#f3c65b" /><path d="M16 5v6m-3.2-2.6L16 11.4l3.2-3M16 27v-6m-3.2 2.6L16 20.6l3.2 3" stroke="#f2f7f4" strokeWidth="2.2" fill="none" strokeLinecap="round" strokeLinejoin="round" /></svg>
      <span className="logo-text">Slimsmith</span>
    </span>
  );
}

export function App() {
  useLang();
  const [s, set] = useState<State | null>(null), [error, setError] = useState<Problem | null>(null), [page, go] = useState<Page>('chats'), [ai, setAi] = useState(false), was = useRef(false), auto = useRef(false);
  const [trees, setTrees] = useState<Tree[] | null>(null), [works, setWorks] = useState<Work[] | null>(null), [extras, setExtras] = useState<Extra[] | null>(null);
  const loadTrees = useCallback(() => call<Tree[]>('copies').then(setTrees, fail), []), loadWorks = useCallback(() => call<Work[]>('works').then(setWorks, fail), []), loadExtras = useCallback(() => call<Extra[]>('extras').then(setExtras, fail), []);
  // All folders are measured once at the start, so that the tabs can say what is worth a look
  useEffect(() => { void loadTrees().then(loadWorks).then(loadExtras); }, []);
  const load = useCallback(() => call<State>('state').then((x) => { set(x); return x; }), []);
  const job = s?.job;
  useEffect(() => { load().then((x) => { if (!x.job.running && x.chats.some((c) => !c.slim && c.guess === null)) call('look').then(load, fail); }, setError); }, [load]);
  // While something is done its state is asked for; when it ends everything is read anew
  useEffect(() => {
    if (!job?.running) return;
    const i = setInterval(() => call<Job>('job').then((j) => set((x) => x && { ...x, job: j }), () => {}), 250);
    return () => clearInterval(i);
  }, [job?.running]);
  useEffect(() => {
    if (was.current && job && !job.running) {
      if (job.error) toast(errText(job.error), 'error');
      else if (job.what === 'shrink' && job.of) toast(L(`${job.files} chats are slim now: ${size(Math.max(0, job.before - job.after - job.added))} saved.`, `${job.files} 个聊天已瘦身，省出 ${size(Math.max(0, job.before - job.after - job.added))}。`));
      else if (job.what === 'copies') { toast(L(`${job.files} copies are in the bin. Empty the bin to free ${size(job.before)}.`, `${job.files} 个副本已移到废纸篓。清空废纸篓后腾出 ${size(job.before)}。`)); void loadTrees(); }
      else if (job.what === 'restore') toast(L(`${job.files} chats are back to the original.`, `${job.files} 个聊天已还原。`));
      load().then((x) => { if (auto.current) return; auto.current = true; if (x.settings.auto && job.what === 'look') { const l = due(x); if (l.length) call('shrink', { files: l.map((c) => c.path) }).then(load, fail); } }, fail);
    }
    was.current = !!job?.running;
  }, [job?.running]);
  // The installed program tries itself out on a made-up folder (only when started for that)
  useEffect(() => {
    if (!(window as { __selftest?: boolean }).__selftest) return;
    void (async () => {
      const end = async () => { for (;;) { await new Promise((r) => setTimeout(r, 200)); const j = await call<Job>('job'); if (!j.running) return j; } };
      const out: Record<string, unknown> = {};
      try {
        // The first count starts by itself; wait until every chat has been looked at
        for (;;) { await end(); if ((await call<State>('state')).chats.every((c) => c.slim || c.guess !== null)) break; }
        const files = (await call<State>('state')).chats.map((c) => c.path);
        await call('shrink', { files }); const a = await end();
        await call('restore', { files }); const b = await end();
        Object.assign(out, { chats: files.length, shrunk: a.files, before: a.before, after: a.after, restored: b.files, failed: [...a.failed, ...b.failed], ok: files.length > 0 && a.files === files.length && b.files === files.length });
      } catch (e) { Object.assign(out, { ok: false, error: errText(e) }); }
      await tested(out);
    })();
  }, []);
  if (error) return <div className="center-msg"><p className="error">{errText(error)}</p></div>;
  return (
    <div className="app">
      <header className="topbar">
        <Logo />
        <nav className="tabs" role="tablist">{([['chats', L('Chats', '聊天记录'), s && sum(s.chats.map((c) => c.disk)) + s.pictures.size], ['copies', L('Project copies', '项目副本'), trees && sum(trees.map((c) => c.disk))], ['works', L('Session folders', '会话文件夹'), works && sum(works.map((w) => w.disk))], ['others', L('Also large', '其他占用'), extras && sum(extras.map((e) => e.disk))]] as const).map(([k, n, d]) => <button key={k} type="button" role="tab" aria-selected={page === k} className={`tab${page === k ? ' on' : ''}`} onClick={() => go(k)}>{n}<small>{d === null ? '…' : size(d)}</small></button>)}</nav>
        <span className="spacer" />
        <button type="button" className="btn ghost" onClick={() => setAi(true)}><Plug size={14} /> {L('Connect AI', '连接 AI')}</button>
        <button type="button" className="btn ghost" onClick={() => setLang(getLang() === 'zh' ? 'en' : 'zh')}><Languages size={14} /> {getLang() === 'zh' ? 'English' : '中文'}</button>
      </header>
      {!s ? <div className="center-msg muted"><span className="spinner" />{L('Looking at your chats…', '正在查看聊天记录…')}</div> : page === 'chats' ? <Chats s={s} load={load} /> : page === 'copies' ? <Trees l={trees} s={s} load={load} /> : page === 'works' ? <Works l={works} load={loadWorks} path={s.works_path} chats={s.chats} /> : <Others l={extras} load={loadExtras} reload={() => void load()} s={s} />}
      {ai && <Connect onClose={() => setAi(false)} />}
      <Toasts />
    </div>
  );
}
const old = (s: State, c: Chat) => Date.now() / 1000 - c.modified >= s.settings.days * 86400;
const due = (s: State) => s.chats.filter((c) => !c.slim && old(s, c) && (c.guess === null || gain(c) > c.disk / 20));

// ---------- Chats ----------

function Chats({ s, load }: { s: State; load: () => Promise<State> }) {
  const [tool, setTool] = useState<'all' | 'claude' | 'codex'>('all'), [open, setOpen] = useState<string | null>(null), [ask, setAsk] = useState<Chat[] | null>(null), [failed, showFailed] = useState(false);
  const { job } = s, l = useMemo(() => s.chats.filter((c) => tool === 'all' || c.tool === tool), [s.chats, tool]), todo = useMemo(() => due({ ...s, chats: l }), [l, s.settings]);
  const start = (what: 'shrink' | 'restore', c: Chat[]) => call(what, { files: c.map((x) => x.path) }).then(load, fail);
  const put = (o: Partial<Settings>) => call<Settings>('settings', { settings: { ...s.settings, ...o } }).then(load, fail);
  const total = sum(l.map((c) => c.disk)), slim = l.filter((c) => c.slim), done = sum(slim.map((c) => c.was - c.disk)) - (tool === 'all' ? s.pictures.size : 0), can = sum(todo.map(gain)), looked = l.every((c) => c.slim || c.guess !== null), recent = l.filter((c) => !c.slim && !old(s, c));
  const groups = useMemo(() => { const m = new Map<string, Chat[]>(); for (const c of l) m.set(c.project, [...(m.get(c.project) ?? []), c]); return [...m].map(([k, c]) => ({ k, c, disk: sum(c.map((x) => x.disk)) })).sort((a, b) => b.disk - a.disk); }, [l]);
  const most = groups[0]?.disk ?? 1, all = total + (tool === 'all' ? s.pictures.size : 0), part = (n: number) => `${(n / Math.max(1, all)) * 100}%`;
  if (!s.chats.length) return <div className="center"><h2>{L('No chats found', '没有找到聊天记录')}</h2><p>{L('Slimsmith looks for the chats of Claude Code (also in the Claude app) and Codex in your user folder.', 'Slimsmith 会在你的用户文件夹里查找 Claude Code（包括 Claude 应用里的）和 Codex 的聊天记录。')}</p></div>;
  return (
    <main className="page">
      <section className="hero">
        <div className="big">
          <p><strong>{size(all)}</strong><span>{L('taken by AI chats', 'AI 聊天记录占用')}</span></p>
          <p className="can"><strong>{looked || can ? size(can) : '…'}</strong><span>{looked ? L('can be saved', '还能省出') : L('can be saved, still counting', '还能省出，正在统计')}</span></p>
          {done > 0 && slim.length > 0 && <p><strong>{size(done)}</strong><span>{L('saved already', '已经省出')}</span></p>}
          {s.free !== null && <p><strong>{size(s.free)}</strong><span>{L('free on the disk', '硬盘剩余')}</span></p>}
        </div>
        <div className="share" role="img" aria-label={L('Shares of the space', '空间构成')}>
          <i className="gain" style={{ width: part(can) }} /><i className="keep" style={{ width: part(sum(todo.map((c) => c.disk)) - can) }} /><i className="recent" style={{ width: part(sum(recent.map((c) => c.disk))) }} /><i className="slim" style={{ width: part(sum(slim.map((c) => c.disk)) + (tool === 'all' ? s.pictures.size : 0)) }} />
        </div>
        <p className="legend"><span><i className="gain" />{L('can be saved', '能省出的')}</span><span><i className="keep" />{L('old chats, what stays', '旧聊天瘦身后仍需要的')}</span><span><i className="recent" />{L(`used in the last ${s.settings.days} days`, `最近 ${s.settings.days} 天用过的`)}</span><span><i className="slim" />{L('slim already, with pictures', '已瘦身（含图片）')}</span></p>
        {job.running ? (
          <div className="job">
            <div className="line"><i style={{ width: `${(job.done / Math.max(1, job.of)) * 100}%` }} /></div>
            <span>{job.what === 'look' ? L('Counting what can be saved', '正在统计能省多少') : job.what === 'shrink' ? L('Making chats slim', '正在瘦身') : job.what === 'copies' ? L('Moving project copies to the bin', '正在把项目副本移到废纸篓') : L('Restoring', '正在还原')} {job.done}/{job.of}{job.what === 'shrink' && job.before > 0 && ` · ${L('saved', '已省')} ${size(Math.max(0, job.before - job.after - job.added))}`}</span>
            <button type="button" className="btn small" disabled={job.stopping} onClick={() => call('stop').then(load, fail)}><Square size={11} /> {job.stopping ? L('Stopping…', '正在停止…') : L('Stop', '停止')}</button>
          </div>
        ) : (
          <div className="act">
            <button type="button" className="btn primary large" disabled={!todo.length} onClick={() => setAsk(todo)}>{todo.length ? L(`Make ${todo.length} old chats slim`, `给 ${todo.length} 个旧聊天瘦身`) : L('Nothing to do', '没有需要瘦身的')}</button>
            <label className="days">{L('Leave alone what was used in the last', '不动最近')} <NumberInput value={s.settings.days} min={1} max={3650} step={1} onChange={(v) => v !== null && put({ days: v })} /> {L('days', '天用过的')}</label>
            <label className="check"><input type="checkbox" checked={s.settings.auto} onChange={(e) => put({ auto: e.target.checked })} /><span>{L('Do this whenever Slimsmith starts', '每次打开 Slimsmith 时自动瘦身')}</span></label>
          </div>
        )}
        {!job.running && job.what !== 'copies' && job.failed.length > 0 && <p className="warnline">{L(`${job.failed.length} chats could not be done and were left as they were.`, `有 ${job.failed.length} 个聊天没能处理，保持原样。`)} <button type="button" className="link" onClick={() => showFailed(true)}>{L('Why?', '查看原因')}</button></p>}
      </section>
      <div className="listhead">
        <h2>{L('By project', '按项目')}</h2>
        <span className="pick"><Segmented value={tool} onChange={setTool} options={[{ value: 'all', label: L('All', '全部') }, { value: 'claude', label: 'Claude' }, { value: 'codex', label: 'Codex' }]} /></span>
        <span className="spacer" />
        {slim.length > 0 && <button type="button" className="btn small" disabled={job.running} onClick={() => start('restore', slim)}><RotateCcw size={12} /> {L(`Restore all ${slim.length}`, `全部还原（${slim.length}）`)}</button>}
      </div>
      <ul className="projects">
        {groups.map((g) => { const on = open === g.k, n = g.c.filter((c) => c.slim).length, save = sum(due({ ...s, chats: g.c }).map(gain)); return (
          <li key={g.k} className={on ? 'on' : ''}>
            <button type="button" className="row" aria-expanded={on} onClick={() => setOpen(on ? null : g.k)}>
              <ChevronRight size={13} className={`caret${on ? ' open' : ''}`} />
              <span className="name" title={g.k}>{last(g.k) || L('Without a folder', '没有文件夹')}</span>
              <span className="count">{L(g.c.length === 1 ? '1 chat' : `${g.c.length} chats`, `${g.c.length} 个聊天`)}{n > 0 && <b>{L(` · ${n} slim`, ` · ${n} 个已瘦身`)}</b>}</span>
              <span className="when">{ago(Math.max(...g.c.map((c) => c.modified)))}</span>
              <span className="meter"><i style={{ width: `${(g.disk / most) * 100}%` }}><b style={{ width: `${(save / Math.max(1, g.disk)) * 100}%` }} /></i></span>
              <span className="n">{size(g.disk)}</span>
            </button>
            {on && <Inside l={g.c} s={s} busy={job.running} start={start} ask={setAsk} />}
          </li>
        ); })}
      </ul>
      {ask && <Ask l={ask} s={s} onClose={() => setAsk(null)} go={() => { setAsk(null); void start('shrink', ask); }} />}
      {failed && <Modal title={L('Left as they were', '保持原样的聊天')} onClose={() => showFailed(false)} width={640}><ul className="failed">{job.failed.slice(0, 200).map(([p, w]) => <li key={p}><b>{errText(w)}</b><span>{p}</span></li>)}</ul></Modal>}
    </main>
  );
}
function Inside({ l, s, busy, start, ask }: { l: Chat[]; s: State; busy: boolean; start: (w: 'shrink' | 'restore', c: Chat[]) => void; ask: (c: Chat[]) => void }) {
  const [all, setAll] = useState(false), d = due({ ...s, chats: l }), n = l.filter((c) => c.slim);
  return (
    <div className="inside">
      <div className="tools">
        {d.length > 0 && <button type="button" className="btn small" disabled={busy} onClick={() => ask(d)}>{L(`Make ${d.length} slim`, `给其中 ${d.length} 个瘦身`)}</button>}
        {n.length > 0 && <button type="button" className="btn small" disabled={busy} onClick={() => start('restore', n)}><RotateCcw size={12} /> {L(`Restore ${n.length}`, `还原 ${n.length} 个`)}</button>}
        <span className="muted small path">{l[0].project}</span>
      </div>
      <table>
        <tbody>{(all ? l : l.slice(0, 12)).map((c) => (
          <tr key={c.path}>
            <td className="what" title={c.path}>{c.title || <span className="muted">{unnamed(c)}</span>}</td>
            <td><span className="tag">{c.tool === 'claude' ? 'Claude' : 'Codex'}</span></td>
            <td className="muted when">{ago(c.modified)}</td>
            <td className="num">{size(c.disk)}{c.slim && <span className="muted"> / {size(c.was)}</span>}</td>
            <td className="state">{c.slim ? <span className="ok"><Check size={12} /> {L('slim', '已瘦身')}</span> : old(s, c) ? gain(c) > c.disk / 20 ? <span>−{size(gain(c))}</span> : null : <span className="muted">{L('recent', '最近用过')}</span>}</td>
            <td className="do">{c.slim && <button type="button" className="icon-btn" disabled={busy} title={L('Restore', '还原')} aria-label={L('Restore', '还原')} onClick={() => start('restore', [c])}><RotateCcw size={13} /></button>}<button type="button" className="icon-btn" title={t('showInFolder')} aria-label={t('showInFolder')} onClick={() => show(c.path).catch(fail)}><FolderOpen size={13} /></button></td>
          </tr>
        ))}</tbody>
      </table>
      {!all && l.length > 12 && <button type="button" className="link small" onClick={() => setAll(true)}>{L(`Show all ${l.length}`, `显示全部 ${l.length} 个`)}</button>}
    </div>
  );
}
function Ask({ l, s, onClose, go }: { l: Chat[]; s: State; onClose: () => void; go: () => void }) {
  const g = sum(l.map(gain));
  return (
    <Modal title={L(`Make ${l.length} chats slim?`, `给 ${l.length} 个聊天瘦身？`)} onClose={onClose} width={520} footer={<><button type="button" className="btn" onClick={onClose}>{t('cancel')}</button><button type="button" className="btn primary" autoFocus onClick={go}>{L('Make them slim', '开始瘦身')}</button></>}>
      <p>{L(`${size(sum(l.map((c) => c.disk)))} now, about ${size(g)} less afterwards.`, `现在占 ${size(sum(l.map((c) => c.disk)))}，之后大约少 ${size(g)}。`)}</p>
      <ul className="facts">
        <li>{L('Nothing is deleted. Every screenshot is kept once, in a picture folder; a note stands in its place in the chat.', '什么都不会删除。每张截图只保留一份，放进图片文件夹；聊天里原来的位置会留一张说明小图。')}</li>
        <li>{L('The chats stay where they are, can be opened and searched, and can be restored to the last byte at any time.', '聊天仍在原处，照样能打开、能搜索，随时可以一字不差地还原。')}</li>
        <li>{L('Each chat is exchanged only after restoring it has been tried.', '每个聊天都要先试着还原成功，才会替换。')}</li>
      </ul>
      <p className="muted small">{L('An assistant that continues such a chat no longer sees the old screenshots, only the note. Restore the chat first if they matter.', 'AI 接着聊这样的聊天时，看不到旧截图，只看得到说明。如果旧截图还重要，请先还原。')}</p>
      <p className="muted small path">{L('Do not delete this folder: ', '请不要删除这个文件夹：')}{s.pictures.path}</p>
    </Modal>
  );
}

// ---------- Session folders ----------

function Works({ l, load, path, chats }: { l: Work[] | null; load: () => Promise<void>; path: string[]; chats: Chat[] }) {
  const [ask, setAsk] = useState<{ path: string; disk: number; again?: boolean; git?: boolean } | null>(null);
  const talk = (w: Work) => chats.filter((c) => (plain(c.project) + '/').startsWith(plain(w.path) + '/')).sort((a, b) => a.modified - b.modified).find((c) => c.title)?.title;
  if (!l) return <div className="center-msg muted"><span className="spinner" />{L('Measuring the folders…', '正在测量文件夹…')}</div>;
  if (!l.length) return <div className="center"><h2>{L('No session folders', '没有会话文件夹')}</h2><p>{L('The Claude app makes them for sessions that were started without a project folder.', '在 Claude 应用里没选项目文件夹就开始的会话，会产生这种文件夹。')}</p></div>;
  const again = sum(l.flatMap((w) => w.again.map((a) => a[1])));
  return (
    <main className="page">
      <h1 className="title">{size(sum(l.map((w) => w.disk)))} <span>{L(`in ${l.length} session folders`, `在 ${l.length} 个会话文件夹里`)}</span></h1>
      <p className="hint">{L('The Claude app made these for sessions without a project folder. They can hold real work, so look before you remove one. Removed folders go to the bin.', '这些是 Claude 应用为“没有选文件夹”的会话建的。里面可能有你真正的作品，移除前请先看一眼。移除的会进废纸篓。')}{again > 1e7 && ` ${L(`${size(again)} of it can be made again by a program at any time.`, `其中 ${size(again)} 随时可以由程序重新生成。`)}`}</p>
      <ul className="works">
        {l.map((w) => (
          <li key={w.path}>
            <div className="head"><b title={w.path}>{talk(w) || last(w.path)}</b><span className="n">{size(w.disk)}</span></div>
            <p className="muted small">{last(w.path)} · {L(`${w.files} files`, `${w.files} 个文件`)} · {ago(w.modified)}{w.git && <span className="git"><GitBranch size={11} /> {L('has code history', '有代码历史')}</span>}</p>
            <p className="holds">{w.holds.map(([n, d]) => <span key={n}>{n} <i>{size(d)}</i></span>)}</p>
            <div className="tools">
              <button type="button" className="btn small" onClick={() => show(w.path).catch(fail)}><FolderOpen size={12} /> {t('showInFolder')}</button>
              {w.again.map(([p, d]) => <button key={p} type="button" className="btn small" title={p} onClick={() => setAsk({ path: p, disk: d, again: true })}>{L(`Remove ${last(p)}`, `移除 ${last(p)}`)} ({size(d)})</button>)}
              <button type="button" className="btn small danger-text" onClick={() => setAsk({ path: w.path, disk: w.disk, git: w.git })}><Trash2 size={12} /> {t('delete')}</button>
            </div>
          </li>
        ))}
      </ul>
      {path.filter((x) => l.some((w) => w.path.startsWith(x))).map((x) => <p key={x} className="muted small path">{x}</p>)}
      {ask && <Confirm danger title={L(`Move “${last(ask.path)}” to the bin?`, `把“${last(ask.path)}”移到废纸篓？`)} body={ask.again ? L('A program can make this folder again, for example when packages are installed or the project is built.', '这个文件夹可以由程序重新生成，例如重新安装依赖或重新编译。') : `${ask.git ? L('It holds code history, so it is probably a project. ', '里面有代码历史，很可能是一个项目。') : ''}${L('The session can no longer work with these files. You can put the folder back from the bin.', '对应的会话将无法再使用这些文件。可以从废纸篓放回原处。')}`} onClose={() => setAsk(null)} onConfirm={() => call('bin', { path: ask.path }).then(() => { toast(L(`Moved to the bin. The space is free once the bin is emptied.`, `已移到废纸篓。清空废纸篓后才会腾出空间。`)); return load(); }, fail)} />}
    </main>
  );
}

// ---------- The rest ----------

/** Pictures whose chats were deleted, by the tool or by the person */
function Unused({ days, done }: { days: number; done: () => void }) {
  const [f, set] = useState<{ count: number; disk: number } | null>(null), [busy, setBusy] = useState(false), [ask, setAsk] = useState(false);
  const go = (clear: boolean) => { setBusy(true); call<{ count: number; disk: number }>('unused', { clear }).then((x) => { if (!clear) return set(x); set(null); toast(L(`${x.count} pictures are in the bin. Empty the bin to free ${size(x.disk)}.`, `${x.count} 张图片已移到废纸篓。清空废纸篓后腾出 ${size(x.disk)}。`)); done(); }, fail).finally(() => setBusy(false)); };
  return (
    <li><span className="n">{f ? size(f.disk) : ''}</span><div><b>{L('Pictures no chat needs any more', '已经没有聊天用到的图片')}</b><p className="muted">{f ? f.count ? L(`${f.count} pictures belong to chats that were deleted.`, `有 ${f.count} 张图片，对应的聊天已经被删除。`) : L('None. Every picture belongs to a chat.', '没有。每张图片都还有聊天在用。') : L(`Claude Code deletes chats by itself after 30 days unless you change that. Their pictures would stay here. Pictures put away in the last ${days} days are left out.`, `Claude Code 默认会自己删除 30 天前的聊天，移出来的图片却会留在这里。最近 ${days} 天放进来的不算。`)}</p></div>
      <span className="tools">{f?.count ? <button type="button" className="btn small danger-text" disabled={busy} onClick={() => setAsk(true)}><Trash2 size={12} /> {t('delete')}</button> : <button type="button" className="btn small" disabled={busy} onClick={() => go(false)}>{busy ? L('Checking all chats…', '正在检查全部聊天…') : L('Check', '检查')}</button>}</span>
      {ask && f && <Confirm danger title={L(`Move ${f.count} pictures to the bin?`, `把 ${f.count} 张图片移到废纸篓？`)} body={L('No chat of Claude Code or Codex on this computer needs them. If you keep copies of slim chats elsewhere, for example in a backup, those need their pictures: then leave them here.', '这台电脑上没有 Claude Code 或 Codex 的聊天用到它们。如果你把瘦过身的聊天另外备份过，那些备份还需要这些图片，就不要移走。')} onClose={() => setAsk(false)} onConfirm={() => go(true)} />}</li>
  );
}
function Others({ l, load, reload, s }: { l: Extra[] | null; load: () => Promise<void>; reload: () => void; s: State }) {
  const [ask, setAsk] = useState<Extra | null>(null), [busy, setBusy] = useState(false);
  // What it is, and what happens when it goes (or why it is only shown)
  const word: Record<string, [string, string]> = {
    vm: [L('Disk of the sandbox in the Claude app', 'Claude 应用的沙盒磁盘'), L('It only ever grows. The app makes it anew from the packed copy beside it; programs that were installed inside the sandbox are gone then. Users report that projects and chats stay. I could not try this myself.', '它只会变大，不会自己缩小。移除后，应用会用旁边的压缩包重建；在沙盒里装过的程序会没有。有用户反馈项目和聊天不受影响，我没有条件亲自验证。')],
    codex_cache: [L('Cache of the Codex browser', 'Codex 浏览器的缓存'), L('Loaded again when needed.', '需要时会重新加载。')],
    updates: [L('Downloaded updates', '下载好的更新包'), L('Left over from updating, or an update that waits. It is downloaded again if needed.', '更新后留下的，或还没安装的更新。需要时会重新下载。')],
    versions: [L('Older versions of Claude Code in the Claude app', 'Claude 应用里的旧版 Claude Code'), L('The newest version and those in use stay.', '最新的和正在使用的版本会保留。')],
    debug: [L('Debug logs of Claude Code', 'Claude Code 的调试日志'), L(`Older than ${s.settings.days} days. Of use only for reporting an error.`, `${s.settings.days} 天以前的。只有报告故障时才用得上。`)],
    logs: [L('Logs', '日志'), L(`Older than ${s.settings.days} days. Of use only for reporting an error.`, `${s.settings.days} 天以前的。只有报告故障时才用得上。`)],
    snapshots: [L('Snapshots Codex keeps inside a project', 'Codex 存在项目里的快照'), L('Copies of all files for every step, in the history folder of the project. Removing them can also remove other things git still holds for you, so Slimsmith leaves them alone.', '每一步都把全部文件存一份，放在项目的历史文件夹里。清理时可能连带删掉 git 替你留着的其他东西，所以 Slimsmith 不动它。')],
    codex_images: [L('Pictures made by Codex', 'Codex 生成的图片'), L('Your pictures. Keep the ones you want elsewhere, then delete the rest.', '是你的作品。把想留的挪走后，其余可以自己删。')],
    codex_history: [L('History database of Codex', 'Codex 的历史数据库'), L('In use by Codex. Do not touch it by hand.', 'Codex 正在使用，不要手动改动。')],
    codex_logs: [L('Log database of Codex', 'Codex 的日志数据库'), L('In use by Codex. Do not touch it by hand.', 'Codex 正在使用，不要手动改动。')],
    claude_files: [L('Older versions of files Claude Code edited', 'Claude Code 改过的文件的旧版本'), L('Needed to undo changes in a chat.', '用来在聊天里撤销修改。')],
    cursor: ['Cursor', L('Chats, extensions and settings.', '聊天、扩展和设置。')], gemini: ['Gemini CLI', L('Chats and settings.', '聊天和设置。')],
    ollama: ['Ollama', L('Language models. Remove one with “ollama rm”.', '本地模型。可以用 ollama rm 删除。')], lmstudio: ['LM Studio', L('Language models. Remove them inside the app.', '本地模型。请在应用里删除。')], huggingface: ['Hugging Face', L('Downloaded models and data; downloaded again when needed.', '下载的模型和数据，需要时会重新下载。')],
  };
  const row = (e: Extra) => { const w = word[e.key] ?? [last(e.path), '']; return (
    <li key={e.key + e.path}><span className="n">{size(e.disk)}</span><div><b>{w[0]}</b><p className="muted">{w[1]}</p><p className="muted small path">{e.path}</p></div>
      <span className="tools"><button type="button" className="btn small" onClick={() => show(e.path).catch(fail)}><FolderOpen size={12} /> {t('showInFolder')}</button>{e.items.length > 0 && (e.close ? <span className="muted small">{L(`Quit ${e.close} first`, `请先退出 ${e.close}`)}</span> : <button type="button" className="btn small danger-text" disabled={busy} onClick={() => setAsk(e)}><Trash2 size={12} /> {t('delete')}</button>)}</span></li>
  ); };
  const can = l?.filter((e) => e.items.length) ?? [], only = l?.filter((e) => !e.items.length) ?? [];
  return (
    <main className="page">
      {!l ? <div className="center-msg muted"><span className="spinner" />{L('Measuring…', '正在测量…')}</div> : <>
        <div className="listhead first"><h2>{L('Can go', '可以清理')}</h2><span className="muted">{size(sum(can.map((e) => e.disk)))}</span><span className="spacer" /><button type="button" className="btn small" onClick={() => void load()}>{L('Look again', '重新检查')}</button></div>
        {can.length || s.pictures.size > 0 ? <ul className="others">{can.map(row)}{s.pictures.size > 0 && <Unused days={s.settings.days} done={reload} />}</ul> : <p className="muted">{L('Nothing over 5 MB.', '没有超过 5 MB 的。')}</p>}
        <div className="listhead"><h2>{L('Only shown', '只展示，不改动')}</h2></div>
        <ul className="others">{s.pictures.size > 0 && <li><span className="n">{size(s.pictures.size)}</span><div><b>{L('Pictures from your slim chats', '瘦身聊天里移出的截图')}</b><p className="muted">{L(`${s.pictures.count} pictures, each kept once. The only copy: do not delete.`, `${s.pictures.count} 张，每张一份。这是唯一的一份，不要删除。`)}</p><p className="muted small path">{s.pictures.path}</p></div><button type="button" className="btn small" onClick={() => show(s.pictures.path).catch(fail)}><FolderOpen size={12} /> {t('showInFolder')}</button></li>}{only.map(row)}</ul>
        {!only.length && !s.pictures.size && <p className="muted">{L('Nothing over 10 MB.', '没有超过 10 MB 的。')}</p>}
      </>}
      <p className="muted small foot">Slimsmith {s.version}</p>
      {ask && <Confirm danger title={L(`Move this to the bin: ${word[ask.key]?.[0]}?`, `把“${word[ask.key]?.[0]}”移到废纸篓？`)} body={`${word[ask.key]?.[1]} (${size(ask.disk)})`} onClose={() => setAsk(null)} onConfirm={() => { setBusy(true); call<number>('clear_extra', { key: ask.key, path: ask.path }).then((n) => toast(L(`In the bin. Empty the bin to free ${size(n)}.`, `已移到废纸篓。清空废纸篓后腾出 ${size(n)}。`)), fail).then(load).finally(() => setBusy(false)); }} />}
    </main>
  );
}

// ---------- Copies of projects ----------

/** What would be lost with a copy, in words; empty when nothing would */
function reasons(c: Tree): string[] {
  const r: string[] = [];
  if (!c.known) r.push(L('git could not tell what is in it', 'git 没能读出里面的情况'));
  if (c.changed_count) r.push(L(`${c.changed_count} changed or new files, not committed`, `${c.changed_count} 个改动或新文件没有提交`));
  if (c.ignored_count) r.push(L(`${c.ignored_count} files or folders that git ignores`, `${c.ignored_count} 个 git 不管的文件或文件夹`));
  if (c.loose) r.push(L(`${c.loose} commits on no branch`, `${c.loose} 次提交不在任何分支上`));
  if (c.unfinished) r.push(L('a merge or rebase is not finished', '合并或变基没有做完'));
  if (c.locked) r.push(L('locked', '已锁定')); if (c.busy) r.push(L('in use now', '正在使用')); if (c.holds) r.push(L('holds another copy', '里面还有另一个副本'));
  if (!c.by) r.push(L('not in a folder of an AI tool, perhaps made by you', '不在 AI 工具的文件夹里，可能是你自己建的'));
  return r;
}
function Trees({ l, s, load }: { l: Tree[] | null; s: State; load: () => Promise<State> }) {
  const [open, setOpen] = useState<string | null>(null), [ask, setAsk] = useState<{ l: Tree[]; sure: boolean } | null>(null), { job } = s;
  if (!l) return <div className="center-msg muted"><span className="spinner" />{L('Looking into the copies of your projects…', '正在检查各个项目副本…')}</div>;
  if (!l.length) return <div className="center"><h2>{L('No project copies', '没有项目副本')}</h2><p>{L('Claude Code and Codex can make a copy of a project (a git worktree) for every task. You have none.', 'Claude Code 和 Codex 会为每个任务复制一份项目（git 工作树）。你这里没有。')}</p></div>;
  const recent = (c: Tree) => Date.now() / 1000 - c.modified < s.settings.days * 86400, spare = l.filter((c) => c.spare && !recent(c)), wait = l.filter((c) => c.spare && recent(c)), own = l.filter((c) => !c.spare), d = (x: Tree[]) => sum(x.map((c) => c.disk)), all = Math.max(1, d(l)), go = (x: Tree[], sure: boolean) => call('clear_copies', { paths: x.map((c) => c.path), sure }).then(load, fail);
  const talk = (c: Tree) => s.chats.filter((x) => (plain(x.project) + '/').startsWith(plain(c.path) + '/')).sort((a, b) => a.modified - b.modified).find((x) => x.title)?.title, groups = [...new Set(l.map((c) => c.main))].map((m) => ({ m, l: l.filter((c) => c.main === m) }));
  return (
    <main className="page">
      <section className="hero">
        <div className="big">
          <p><strong>{size(d(l))}</strong><span>{L(`in ${l.length} copies of projects`, `在 ${l.length} 个项目副本里`)}</span></p>
          <p className="can"><strong>{size(d(spare))}</strong><span>{L(`in ${spare.length} old ones with nothing of their own`, `在 ${spare.length} 个没有独有内容的旧副本里`)}</span></p>
        </div>
        <div className="share" role="img" aria-label={L('Shares of the space', '空间构成')}><i className="gain" style={{ width: `${(d(spare) / all) * 100}%` }} /><i className="keep" style={{ width: `${(d(wait) / all) * 100}%` }} /><i className="recent" style={{ width: `${(d(own) / all) * 100}%` }} /></div>
        <p className="legend"><span><i className="gain" />{L('nothing of its own', '没有独有内容')}</span><span><i className="keep" />{L(`the same, but used in the last ${s.settings.days} days`, `同上，但最近 ${s.settings.days} 天用过`)}</span><span><i className="recent" />{L('holds something that is nowhere else', '里面有别处没有的东西')}</span></p>
        <p className="hint under">{L('AI tools copy the whole project for a task and leave the copy behind. What was committed stays in the project; Slimsmith checks each copy for files and commits that exist only there.', 'AI 工具做任务时会把整个项目复制一份，做完就留在那里。提交过的内容都在原项目里；Slimsmith 会逐个检查，看有没有只存在于副本里的文件和提交。')}</p>
        {job.running && job.what === 'copies' ? <div className="job"><div className="line"><i style={{ width: `${(job.done / Math.max(1, job.of)) * 100}%` }} /></div><span>{L('Checking and moving to the bin', '正在检查并移到废纸篓')} {job.done}/{job.of}</span><button type="button" className="btn small" disabled={job.stopping} onClick={() => call('stop').then(load, fail)}><Square size={11} /> {job.stopping ? L('Stopping…', '正在停止…') : L('Stop', '停止')}</button></div>
          : <div className="act"><button type="button" className="btn primary large" disabled={!spare.length || job.running} onClick={() => setAsk({ l: spare, sure: false })}>{spare.length ? L(`Move ${spare.length} to the bin`, `把这 ${spare.length} 个移到废纸篓`) : L('Nothing to do', '没有可以清理的')}</button></div>}
        {!job.running && job.what === 'copies' && job.failed.length > 0 && <div className="warnline">{L(`${job.failed.length} stayed:`, `有 ${job.failed.length} 个保留：`)}<ul>{job.failed.slice(0, 8).map(([p, w]) => <li key={p}>{last(p)}: {errText(w)}</li>)}</ul></div>}
      </section>
      {groups.map((g) => (
        <section key={g.m}>
          <div className="listhead"><h2><FolderGit2 size={15} /> {last(g.m)}</h2><span className="muted small" title={g.m}>{up(g.m)}</span><span className="spacer" /><span className="n">{size(d(g.l))}</span></div>
          <ul className="projects trees">
            {g.l.map((c) => { const on = open === c.path, r = reasons(c); return (
              <li key={c.path} className={on ? 'on' : ''}>
                <button type="button" className="row" aria-expanded={on} onClick={() => setOpen(on ? null : c.path)}>
                  <ChevronRight size={13} className={`caret${on ? ' open' : ''}`} />
                  <span className="name" title={c.path}>{last(c.path)}</span>
                  <span className={`why${r.length ? '' : ' ok'}`}>{r.length ? r.join(L('; ', '；')) : <><Check size={12} /> {L('nothing of its own', '没有独有内容')}</>}</span>
                  <span className="when">{ago(c.modified)}</span>
                  <span className="n">{size(c.disk)}</span>
                </button>
                {on && <div className="inside">
                  <p className="small">{talk(c) && <>{L('Task: ', '任务：')}{talk(c)}<br /></>}<span className="muted">{c.branch ? L(`Branch ${c.branch}`, `分支 ${c.branch}`) : L('On no branch', '不在分支上')} · {L(`${c.files} files`, `${c.files} 个文件`)}</span></p>
                  {c.changed_count > 0 && <Names title={L('Changed or new, in no commit', '改动或新增，没有提交')} l={c.changed} n={c.changed_count} />}
                  {c.ignored_count > 0 && <Names title={L('Ignored by git, only here', 'git 不管，只有这里有')} l={c.ignored.map(([n, k]) => `${n} (${size(k)})`)} n={c.ignored_count} />}
                  <div className="tools"><button type="button" className="btn small" onClick={() => show(c.path).catch(fail)}><FolderOpen size={12} /> {t('showInFolder')}</button>{!c.locked && !c.busy && !c.holds && <button type="button" className="btn small danger-text" disabled={job.running} onClick={() => setAsk({ l: [c], sure: true })}><Trash2 size={12} /> {t('delete')}</button>}</div>
                  <p className="muted small path">{c.path}</p>
                </div>}
              </li>
            ); })}
          </ul>
        </section>
      ))}
      {ask && <Confirm danger title={ask.l.length > 1 ? L(`Move ${ask.l.length} copies to the bin?`, `把 ${ask.l.length} 个副本移到废纸篓？`) : L(`Move “${last(ask.l[0].path)}” to the bin?`, `把“${last(ask.l[0].path)}”移到废纸篓？`)}
        body={(ask.sure && reasons(ask.l[0]).length ? L(`Something in it exists nowhere else: ${reasons(ask.l[0]).join('; ')}. `, `里面有别处没有的东西：${reasons(ask.l[0]).join('；')}。`) : L('Nothing in it would be missed. Each one is checked again right before. ', '里面没有别处找不到的东西，移走前还会逐个再检查一遍。')) + L('Branches and commits stay in the project. As long as the bin is not emptied, a copy can be put back and works again.', '分支和提交都留在原项目里。只要没清空废纸篓，放回原处就能继续用。')}
        onClose={() => setAsk(null)} onConfirm={() => void go(ask.l, ask.sure)} />}
    </main>
  );
}
const Names = ({ title, l, n }: { title: string; l: string[]; n: number }) => <div className="names"><b>{title}</b><ul>{l.slice(0, 12).map((x) => <li key={x}>{x}</li>)}{n > 12 && <li className="muted">{L(`and ${n - 12} more`, `还有 ${n - 12} 个`)}</li>}</ul></div>;

function Connect({ onClose }: { onClose: () => void }) {
  const [p, set] = useState('');
  useEffect(() => { connect().then(set, fail); }, []);
  const json = JSON.stringify({ mcpServers: { slimsmith: { command: p, args: ['mcp'] } } }, null, 2), cli = `claude mcp add slimsmith -- ${/\s/.test(p) ? `"${p}"` : p} mcp`;
  const copy = (x: string) => navigator.clipboard.writeText(x).then(() => toast(t('copied')), () => toast(t('copyFailed'), 'error'));
  const block = (x: string) => <div className="code"><pre>{x}</pre><button type="button" className="icon-btn" title={t('copy')} aria-label={t('copy')} onClick={() => copy(x)}><Copy size={13} /></button></div>;
  return (
    <Modal title={L('Connect an AI assistant', '连接 AI 助手')} onClose={onClose} width={620}>
      <p>{L('An assistant can then tell you what takes the space, shrink old chats when you ask for it, and look up the old screenshots of a slim chat. It can look at project copies and folders, but not remove them.', '连接后，AI 助手能告诉你空间花在哪里，按你的要求给旧聊天瘦身，翻看已移出的旧截图。项目副本和文件夹它只能查看，不能移除。')}</p>
      <h3>Claude Code</h3>{block(cli)}
      <h3>Claude Desktop</h3><p className="muted small">{L('Settings → Developer → Edit Config, add this, then restart Claude.', '设置 → 开发者 → 编辑配置，加入下面内容，然后重启 Claude。')}</p>{block(json)}
    </Modal>
  );
}
