# Slimsmith：把被 AI 编程工具占掉的硬盘要回来

Claude Code 和 Codex 会把每次聊天连同截图完整存下来，还会为每个任务复制一份完整的项目，做完就留在那里。用上几个月，可能占掉上百 GB。Slimsmith 告诉你空间花在哪里，并用两种办法腾出来。支持 Mac 和 Windows。

- **旧聊天只瘦身，内容一点不删**，随时可以一字不差地还原。
- **项目副本、残留、没有聊天用到的图片会移到废纸篓**，由你选了才动。清空废纸篓后空间才真正腾出来，在那之前都能放回去。

[**下载**](https://github.com/will21133/slimsmith/releases/latest) · [English](README.md)

![Slimsmith 显示 AI 聊天占了多少、能省多少](docs/images/screenshot-zh.jpg)

## 为什么聊天这么大

聊天文件里大多是截图。在写这个软件的电脑上，扫描了 57 GB 聊天记录：85% 是图片，而且是用文字形式存的，Claude Code 还把很多图存了两遍。

Slimsmith 让每张图只留一份，存成普通图片文件；聊天里原来的位置放一张小图，说明原图去了哪里。其余内容交给系统压缩（Mac 用 APFS 压缩，Windows 用自带的 `compact`），别的程序照常读取。拿 3.1 GB 真实聊天的副本试，剩 1.6 GB，省了一半。能省多少看你的聊天：像 Codex 那样重复截图少的，省得也少。

## 你的聊天会怎样

- 仍在原来的位置，照样能打开、能搜索。
- 随时可以**还原**，一字不差，单个或全部都行。
- 替换之前，会先把新文件还原一遍，和原文件比对；有任何不同就保留原文件。
- 最近 7 天用过的（天数可改）和正打开着的，不会动。

两件事要知道：

- **不要删除图片文件夹。** 里面是图片唯一的一份，位置在程序里能看到。
- **AI 接着聊瘦过身的聊天时，看不到旧截图**，只看得到那张说明。旧截图还重要的话，请先还原。

## 项目副本

AI 工具做任务时常会把项目复制一份（git 工作树），做完就留在那里。写这个软件的电脑上有 50 个，共 61 GB。

![项目副本，以及只存在于其中的内容](docs/images/copies-zh.jpg)

其中很多 `git status` 显示是干净的，但这不等于可以删：它不会告诉你被 git 忽略的文件（笔记、测试数据、`.env.local`），也不会告诉你有没有不在任何分支上的提交。Slimsmith 会查这些，还查没做完的合并、锁定和正在运行的程序，并把查到的东西列出来。没有独有内容的可以一起移到废纸篓，移走前逐个再查一遍；其余的由你逐个决定。分支和提交都留在原项目里，从废纸篓放回原处就能继续用。

## 另外还有

- **会话文件夹**：在 Claude 应用里没选项目就开始的会话会产生。里面可能有真正的作品，所以不会自动移除：你能看到大小、时间、内容和有没有代码历史，再决定要不要移到废纸篓。
- **没有聊天用到的图片**：Claude Code 默认 30 天后会自己删除聊天。点“检查”就能找出已经没用的图片。
- **残留**：Claude 应用只会变大的沙盒磁盘、旧版 Claude Code、下载好的更新包、Codex 浏览器缓存、旧日志。都进废纸篓，有的要先退出对应的应用。沙盒磁盘我没法亲自试，因为我的电脑上没有；[有用户反馈](https://github.com/anthropics/claude-code/issues/65577)应用会自动重建。
- **其他大东西**：本地模型、Codex 存在项目里的快照等，只展示，并说明为什么不动。

## 安装

在[下载页](https://github.com/will21133/slimsmith/releases/latest)选文件：M 系列芯片的 Mac 用 `arm64.dmg`，Intel 的 Mac 用 `x86_64.dmg`，Windows 10 / 11 用 `x64-setup.exe`。

第一次打开时系统会警告，因为我没有买开发者证书。Mac 请到“系统设置 → 隐私与安全性”点“仍要打开”；Windows 点“更多信息 → 仍要运行”。Slimsmith 从不联网。Mac 可能会问是否允许它访问“桌面”或“文稿”文件夹，那是为了检查放在里面的项目。

## 配合 AI 助手

Slimsmith 自带 MCP 服务器，窗口里的“连接 AI”会告诉你怎么接到 Claude Code 或 Claude Desktop。之后 AI 能说出空间花在哪里、按你的要求给旧聊天瘦身、翻看移出的旧截图。项目副本和文件夹它只能查看，不能移除。

## 做不了的

- Linux：大多数 Linux 硬盘没有“程序察觉不到”的压缩。
- Claude Code（含 Claude 应用里的）和 Codex 以外的工具。
- Codex 自己已经打包的聊天（`.jsonl.zst`），以及 Codex 的历史数据库。

我测过：改过的文件格式有效，Claude 能接收占位小图，所有内容都能还原。但没有在每个版本里测过每种“接着聊”的方式；如果遇到问题，还原它，并请提一个 issue。

想法相同的 Mac 命令行工具有 [agent-compress](https://github.com/CryogenicPlanet/agent-compress)，它每晚自动运行，还支持 Pi 和 Antigravity。只清理工作树的有 [worktree_cleaner](https://github.com/varnholt/worktree_cleaner)（Windows）和 [botmop](https://github.com/czekaj/botmop)（命令行，Mac 和 Linux）。

## 从源码运行

需要 Node.js 22 和 Rust。

```bash
git clone https://github.com/will21133/slimsmith.git
cd slimsmith && npm install
npx tauri dev
npm test
```

## 怎么做出来的

我是学生，这个软件在 AI 编程工具的大量帮助下写成，正是它们的聊天塞满了我的硬盘。Mac 上的压缩用的是 [applesauce](https://github.com/Dr-Emann/applesauce)。

## 许可

GPL-3.0-or-later。
