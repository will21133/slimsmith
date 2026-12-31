# Slimsmith: get your disk back from AI coding tools

Claude Code and Codex keep every chat in full, with every screenshot, and leave a copy of the whole project behind for every task. After a few months that can be a hundred gigabytes. Slimsmith shows where the space went and helps in two ways. For Mac and Windows.

- **Old chats are made smaller, and nothing in them is deleted.** Every one can be restored to the last byte.
- **Project copies, leftovers and pictures no chat uses are moved to the bin**, after you choose them. The space is free once you empty the bin, and until then you can put them back.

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

## Project copies

For a task, AI tools often copy the project (a git worktree) and leave the copy there. On the computer this was written on there were 50 of them, 61 GB.

![Copies of projects with what exists only in them](docs/images/copies.jpg)

`git status` calls many of them clean, but that does not make them safe to delete: it says nothing about files git ignores, such as notes, test data or `.env.local`, or about commits that are on no branch. Slimsmith checks for these and for unfinished merges, locks and running programs, and names what it finds. Copies with nothing of their own can go to the bin together; each is checked again right before. The others you decide about one by one. Branches and commits stay in the project, and a copy put back from the bin works again.

## Also in the window

- **Session folders** that the Claude app makes when you start without a project. They can hold real work, so nothing is removed by itself: you see size, age, contents and code history, and can move a folder to the bin.
- **Pictures without a chat**: Claude Code deletes chats after 30 days unless you change that. *Check* finds the pictures no chat needs any more.
- **Leftovers**: the sandbox disk of the Claude app that only ever grows, old versions of Claude Code, downloaded updates, the Codex browser cache, old logs. They go to the bin, some only after the app is closed. I could not try removing the sandbox disk myself, because my computer has none; [users report](https://github.com/anthropics/claude-code/issues/65577) that the app makes it anew.
- **Other large things**, such as local models or the snapshots Codex keeps inside projects. Only shown, with the reason why Slimsmith leaves them alone.

## Install

[Download](https://github.com/will21133/slimsmith/releases/latest) `arm64.dmg` for a Mac with an M-series chip, `x86_64.dmg` for a Mac with Intel, or `x64-setup.exe` for Windows 10 or 11.

The first start brings a warning, because I have not bought a developer certificate. Mac: **System Settings → Privacy & Security → Open Anyway**. Windows: **More info → Run anyway**. Slimsmith never goes online. On a Mac the system may ask whether it may look into your Desktop or Documents folder: that is for projects that lie there.

## With an AI assistant

Slimsmith has an MCP server. *Connect AI* in the window shows how to add it to Claude Code or Claude Desktop. The assistant can then say what takes the space, shrink old chats when you ask for it, and look up the old screenshots of a slim chat. It can look at project copies and folders, but not remove them.

## What it cannot do

- Linux: most Linux disks have no compression that programs do not notice.
- Other tools than Claude Code (also in the Claude app) and Codex.
- Chats that Codex has already packed itself (`.jsonl.zst`), and Codex's history database.

I tested that the changed files are valid, that Claude accepts the pictures that stand in, and that everything can be restored. I have not tested every way of continuing a slim chat in every version of the tools; if one gives trouble, restore it and please open an issue.

A Mac program for the command line with the same idea is [agent-compress](https://github.com/CryogenicPlanet/agent-compress). It runs every night by itself and also knows Pi and Antigravity. For worktrees alone there are [worktree_cleaner](https://github.com/varnholt/worktree_cleaner) (Windows) and [botmop](https://github.com/czekaj/botmop) (command line, Mac and Linux).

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
