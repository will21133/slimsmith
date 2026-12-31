# Slimsmith: make old AI chats small again

Claude Code and Codex keep every chat in full, with every screenshot they looked at. After a few months that can be tens of gigabytes. Slimsmith shows where the space went and shrinks old chats **without deleting anything**. For Mac and Windows.

[**Download**](https://github.com/will21133/slimsmith/releases/latest) · [中文](README.zh-CN.md)

![Slimsmith showing how much space AI chats take and how much can be saved](docs/images/screenshot.jpg)

## Why chats are so large

Most of a chat file is screenshots. On the computer this was written on, 57 GB of chats were scanned: 85% were pictures, written as text, and Claude Code stores many of them twice.

Slimsmith keeps every picture once, as a normal picture file. In the chat, a tiny picture takes its place that says where the original went. The rest is compressed by the system itself (APFS compression on the Mac, `compact` on Windows), so other programs read the file as before. On copies of 3.1 GB of real chats this left 1.6 GB: half. How much you gain depends on your chats. Few repeated screenshots, as in Codex, gain less.

## What happens to your chats

- They stay where they are and can be opened and searched.
- **Restore** brings a chat back to the last byte, at any time, one or all.
- Before a chat is exchanged, Slimsmith restores the new file once and compares it with the original. If anything differs, the original stays.
- Chats you used in the last 7 days (your choice) or that are open are left alone.

Two things to know:

- **Do not delete the picture folder.** It holds the only copy of the pictures. Its place is shown in the program.
- **An assistant that continues a slim chat no longer sees the old screenshots,** only the note in their place. Restore the chat first if they matter.

## Also in the window

- **Session folders** that the Claude app makes when you start without a project. They can hold real work, so nothing is removed by itself: you see size, age, contents and code history, and can move a folder to the bin.
- **Other large things** AI tools keep, such as local models. Only shown, never changed.

## Install

[Download](https://github.com/will21133/slimsmith/releases/latest) `arm64.dmg` for a Mac with an M-series chip, `x86_64.dmg` for a Mac with Intel, or `x64-setup.exe` for Windows 10 or 11.

The first start brings a warning, because I have not bought a developer certificate. Mac: **System Settings → Privacy & Security → Open Anyway**. Windows: **More info → Run anyway**. Slimsmith never goes online.

## With an AI assistant

Slimsmith has an MCP server. *Connect AI* in the window shows how to add it to Claude Code or Claude Desktop. The assistant can then say what takes the space, shrink old chats when you ask for it, and look up the old screenshots of a slim chat. It cannot remove folders.

## What it cannot do

- Linux: most Linux disks have no compression that programs do not notice.
- Other tools than Claude Code (also in the Claude app) and Codex.
- Chats that Codex has already packed itself (`.jsonl.zst`), and Codex's history database.
- When a tool deletes an old chat, its pictures stay in the picture folder.

I tested that the changed files are valid, that Claude accepts the pictures that stand in, and that everything can be restored. I have not tested every way of continuing a slim chat in every version of the tools; if one gives trouble, restore it and please open an issue.

A Mac program for the command line with the same idea is [agent-compress](https://github.com/CryogenicPlanet/agent-compress). It runs every night by itself and also knows Pi and Antigravity.

## Running from source

Node.js 22 and Rust.

```bash
git clone https://github.com/will21133/slimsmith.git
cd slimsmith && npm install
npx tauri dev
npm test
```

## How it was made

I am a student and wrote this with a lot of help from AI coding tools, whose chats filled my disk. Mac compression uses [applesauce](https://github.com/Dr-Emann/applesauce).

## Licence

GPL-3.0-or-later.
