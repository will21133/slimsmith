// Tries out a built or installed program: node scripts/try.mjs <program>
// Makes chats in a folder of its own, lets the program shrink and restore them, and compares every byte.
import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const program = process.argv[2], home = mkdtempSync(join(tmpdir(), 'slimsmith-')), out = join(home, 'result.json'), sums = new Map(), old = new Date(Date.now() - 30 * 864e5);
const sha = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');
for (let k = 0; k < 6; k++) {
  const dir = k < 3 ? join(home, '.claude/projects/-work-app') : join(home, '.codex/sessions/2026/12/01'), p = join(dir, `chat ${k} 聊天.jsonl`), lines = [{ type: 'user', cwd: '/work/app', message: { role: 'user', content: 'Fix the menu' } }];
  for (let i = 0; i < 12; i++) { const b = Buffer.concat([Buffer.from('89504e470d0a1a0a0000000d49484452', 'hex'), randomBytes(200_000)]).toString('base64'); lines.push({ message: { content: [{ type: 'image', source: { type: 'base64', data: b } }] }, toolUseResult: { file: { base64: b } } }, { text: '看这张图 look at this '.repeat(900) }); }
  mkdirSync(dir, { recursive: true });
  writeFileSync(p, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
  utimesSync(p, old, old);
  sums.set(p, sha(p));
}
const env = { ...process.env, SLIMSMITH_HOME: home, SLIMSMITH_SELFTEST: out }, child = spawn(program, [], { env, stdio: 'inherit' });
for (let i = 0; i < 120 && !existsSync(out); i++) await new Promise((r) => setTimeout(r, 500));
await new Promise((r) => setTimeout(r, 700));
child.kill();
const r = existsSync(out) ? JSON.parse(readFileSync(out, 'utf8')) : { ok: false, error: 'no answer' };
console.log(JSON.stringify(r));
let ok = r.ok && r.after < r.before / 5;
for (const [p, s] of sums) if (sha(p) !== s) { ok = false; console.log('not the same again:', p); }
// The assistant's door of the same program
const mcp = spawn(program, ['mcp'], { env: { ...process.env, SLIMSMITH_HOME: home }, stdio: ['pipe', 'pipe', 'inherit'] });
let said = '';
mcp.stdout.on('data', (d) => (said += d));
mcp.stdin.end('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"disk_usage","arguments":{}}}\n');
await new Promise((r) => mcp.on('close', r));
if (!said.includes('"slimsmith"') || !said.includes('largest_projects')) { ok = false; console.log('assistant:', said.slice(0, 300)); }
rmSync(home, { recursive: true, force: true });
console.log(ok ? 'All the same, byte for byte.' : 'FAILED');
process.exit(ok ? 0 : 1);
