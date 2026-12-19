# PathKeep Lite

一个独立的、轻量的 Windows 本地浏览器历史搜索工具。使用 Tauri 2 + React + 本地 SQLite 构建，不包含原项目的 AI、加密归档、后台 worker、Tantivy 全文索引、备份恢复或 Agent 历史等功能。

## 功能

- 读取本机 Chrome、Edge、Brave、Chromium、Vivaldi 与 Firefox 的浏览器历史
- 将历史记录导入本地 SQLite 索引（`pathkeep_lite.db`）
- 按关键词搜索标题与网址（SQLite `LIKE`，支持 `%`、`_` 转义）
- 按浏览器、时间范围（今天 / 近 7 天 / 近 30 天 / 近 90 天 / 自定义日期）筛选
- 查看单条记录的标题、完整网址、访问时间、浏览器配置和数据源路径
- 在系统默认浏览器中打开记录，或复制完整网址
- 分页加载历史结果
- 清空本地索引（不会删除浏览器原始历史）

所有数据只保存在本机，不联网、不依赖原 PathKeep 数据库格式。

## 开发

要求：Windows、Node.js（或 Bun）、Rust 稳定版工具链、WebView2。

```powershell
npm install
npm run tauri dev
```

## 构建

```powershell
npm run tauri build
```

Windows 安装包使用 NSIS / MSI 目标（见 `src-tauri/tauri.conf.json`）。

## Release 与便携版

GitHub Actions 在推送 `v*` 标签时自动构建并发布正式版 Release，包含：

- NSIS 安装包：`PathKeep.Lite_<版本>_x64-setup.exe`
- MSI 安装包：`PathKeep.Lite_<版本>_x64_en-US.msi`
- 便携版：`PathKeep.Lite_<版本>_x64-portable.zip`

便携版无需安装，解压后直接运行 `PathKeep.Lite.exe` 即可；需要系统已安装 Microsoft Edge WebView2 Runtime（Windows 11 自带）。便携版的数据仍保存在 `%LOCALAPPDATA%\com.yi-ting.pathkeeplite`，不会写入压缩包解压目录。

## 本地数据位置

应用通过 Tauri 的 `app_local_data_dir()` 保存数据，Windows 下通常位于：

```text
%LOCALAPPDATA%\com.yi-ting.pathkeeplite\pathkeep_lite.db
```

浏览器历史读取采用只读快照：每次导入时将浏览器数据库（及 `-wal` / `-journal` 文件）复制到 `import-tmp` 临时目录后读取，结束后删除副本。因此不会修改浏览器原始历史，也尽量避免浏览器运行时的数据库锁问题。

## 目录

```text
PathKeep_Lite/
├─ src/                         React 前端
│  ├─ App.tsx                   主界面（搜索、筛选、列表、详情）
│  ├─ api.ts                    Tauri invoke 封装
│  ├─ types.ts                  前后端数据结构
│  ├─ index.css                 原版设计 tokens 与 Tailwind 样式
│  ├─ components/               应用外壳与 UI 基础组件
│  ├─ features/                 历史记录、筛选、详情与来源页面
│  └─ lib/                      主题、图标、运行时与 class 合并工具
└─ src-tauri/                   Tauri / Rust 后端
   ├─ src/discovery.rs          发现 Windows 浏览器历史数据库
   ├─ src/import.rs             只读快照导入与时间格式转换
   ├─ src/store.rs              本地 SQLite 索引与查询
   ├─ src/models.rs             后端数据结构
   └─ src/lib.rs / main.rs      Tauri 命令注册与入口
```

## 说明

- Lite 版使用独立 SQLite 数据库，不兼容原 PathKeep 的加密归档或旧数据目录。
- 本项目只保留 Windows 使用场景；原项目目录中的代码仅作为参考，不参与本应用构建。
- 历史记录中的 Chromium 时间以 1601-01-01 UTC 为起点（微秒），Firefox 时间以 Unix epoch 为起点（微秒），导入时统一转换为 Unix 毫秒保存。
