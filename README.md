# Restic Browser

macOS 本地文件夹备份工具，使用 Tauri 2、Vue 3 和系统安装的 Restic。支持本机和外接磁盘，提供浅色、深色与跟随系统三种外观。

## 安装 Restic

应用启动时检测系统中的 Restic。若未找到，请先安装 Restic。使用 Homebrew 时，在终端运行 `brew install restic`，再回到应用点击「重新检测」。

应用检查 PATH、Homebrew、MacPorts 及常用的用户级安装目录。可在终端运行 `restic version` 验证安装。

## 第一次备份

1. 选择「新建仓库」，在本机或外接硬盘上选一个空文件夹。也可以用「打开已有仓库」选择包含 `config` 的 Restic 仓库。
2. 设置并妥善保管密码。应用不会保存密码。锁定、切换仓库或退出后，需要重新输入密码。
3. 勾选来源文件夹，或用「添加文件夹」选择更多目录。仓库和来源不能互相包含。要防范磁盘损坏，请将仓库放到另一块物理磁盘上。
4. 点击「立即备份」，核对路径后开始。每次备份都会生成一个快照。若 macOS 提示访问文件夹，请确认请求的范围。

## 浏览与恢复

在「快照浏览」中搜索日期、主机、路径或快照 ID。点击「恢复」可以恢复整个快照，也可进入「浏览」逐层选择目录或单个文件。

应用会在所选位置下新建以 `Restic-` 开头的文件夹，保留快照内的完整目录层级，默认验证恢复结果。中断恢复可能留下已写入的文件。概览中的「检查仓库」检查索引和快照结构，不会逐块读取全部备份数据。

应用在本机记录仓库路径、备份来源、外观设置和最近 100 条操作记录。从列表移除仓库不会删除仓库文件。当前版本按需手动备份文件夹，不创建可启动的系统镜像。

## 从源码运行

在 macOS 上准备 Xcode 命令行工具、Rust、Node.js 和 pnpm。执行以下命令。

```sh
pnpm install
pnpm tauri dev
```

构建过程中不会下载或打包 Restic。运行 `pnpm tauri build` 生成本机签名的应用，默认位于 `~/Library/Caches/ResticBrowser/cargo-target/release/bundle/macos/`。

## 验证

```sh
pnpm build
pnpm test
CARGO_TARGET_DIR="$HOME/Library/Caches/ResticBrowser/cargo-target" cargo test --manifest-path src-tauri/Cargo.toml
```

界面测试使用本机 Chrome，离线加载构建产物并模拟桌面接口。安装 Restic 后，给上面的 `cargo test` 命令追加 `-- --include-ignored`，即可在临时目录中验证真实备份和恢复。
