# Looknest

Looknest 是一个轻量、Finder 风格的文件浏览器。第 1 阶段先在 macOS 上完成目录浏览、打开文件，以及同一路径复用已有标签。

![在 Looknest 中浏览仓库目录](assets/screenshots/browse.png)

![设置面板：主题和默认文件浏览器](assets/screenshots/settings.png)

## 下载

macOS 安装包在 [Releases](https://github.com/duhaifeng/Looknest/releases)。下载对应架构的 zip，解压后把 `Looknest.app` 放到「应用程序」。

从浏览器下载的应用会被标上隔离属性。如果系统提示应用已损坏或无法打开，执行下面的命令去掉隔离属性，然后再打开：

```bash
xattr -dr com.apple.quarantine /Applications/Looknest.app
```

如果 `Looknest.app` 不在「应用程序」里，把路径换成它的实际位置。

## 第 1 阶段能做什么

- 启动后进入家目录，也可指定路径：`looknest` 或 `looknest ~/Downloads`。在设置里打开「启动时恢复上次打开的标签页」后，未指定路径时会恢复上次的标签和目录
- Finder 风格界面：系统文件图标、SF Symbols 按钮、原生菜单栏，跟随系统深浅色
- 侧栏进入家目录、应用程序、桌面、文稿、下载；可把文件夹拖入个人收藏并放到指定位置，也可拖出或右键移除。把文件或文件夹拖到已收藏的文件夹上会移进去（跨磁盘时拷贝，所以从 DMG 把 `.app` 拖到「应用程序」就是安装）；遇到同名项目会询问停止、保留两者还是替换
- 界面跟随系统语言，中文和英文；可用 `LOOKNEST_LANG=zh` 或 `LOOKNEST_LANG=en` 覆盖
- 设置面板可选主题（跟随系统、浅色、深色），可在启动时恢复上次打开的标签页和目录，也可把 Looknest 设为默认文件浏览器：其他应用选择打开所在文件夹时，以及在终端用 `open` 打开文件夹时，都会用 Looknest 打开。启动时如果指定了路径，仍按该路径打开。macOS 上请从 `.app` 启动；可用工具栏齿轮、`⌘,` 或应用菜单里的「设置…」打开
- 文件菜单和右键菜单可用「在新标签页中打开」
- 列表显示名称、修改日期、大小，文件夹排在前面
- 双击进入文件夹，双击文件用系统默认应用打开
- 前进、后退、上级；底部路径栏可点击跳转，`⌘L` 直接输入路径
- 按名称、大小、时间排序，可显示或隐藏点文件
- 工具栏搜索框或 `⌘F` 按文件名搜索，默认范围是当前文件夹及其子文件夹
- 单击、Cmd 多选、Shift 连选
- 右键：打开、在终端打开、显示简介、拷贝、剪切、粘贴、移到废纸篓、复制路径
- `⌘C` 拷贝、`⌘X` 剪切、`⌘V` 粘贴，`⌘I` 打开 Finder 的显示简介窗口，`⌘⌫` 或删除键移到废纸篓；路径输入框里这些键仍用于编辑文字
- 再次打开同一路径时，前置已有标签
- 外部增删文件后，当前目录列表会自动刷新

第 1 阶段暂不做：Quick Look、图标视图。

## 构建与运行

需要 Rust 1.80 或更新版本。

```bash
cargo test --workspace
cargo run -p looknest-app
cargo run -p looknest-app -- ~/Downloads
```

仓库根目录也可以直接：

```bash
cargo run -- ~/Downloads
```

在 macOS 和 Linux 上，`./restart.sh` 会重新编译并启动。它会先停掉本仓库之前编译出来的进程，这样新的可执行文件才能覆盖旧文件。在 macOS 上它会把程序放进 `LooknestDev.app` 再启动，这样默认文件浏览器设置才能生效。

```bash
./restart.sh                  # 调试构建，打开家目录
./restart.sh --release        # 发布构建
./restart.sh -- ~/Downloads
```

## 打包

仓库里带了打包脚本。从源码编译时不必使用它们。

| 脚本 | 产物 |
| --- | --- |
| `./package-mac.sh` | 在 macOS 上生成 `dist/Looknest.app` 和对应的 zip |
| `./package-deb.sh` | 生成 `dist/looknest_<版本>_amd64.deb`。在 Linux x86_64 上本地编译；在其他系统上通过 Docker 编译 `linux/amd64` |

在 macOS 上，从浏览器下载的应用会被标上隔离属性。如果系统提示应用已损坏或无法打开，执行下面的命令去掉隔离属性，然后再打开：

```bash
xattr -dr com.apple.quarantine /Applications/Looknest.app
```

如果 `Looknest.app` 不在「应用程序」里，把路径换成它的实际位置。

## 仓库结构

- `crates/looknest-fs`：读目录、按名称搜索、取元数据、监视变化、用系统打开文件或终端
- `crates/looknest-core`：路径、排序、选择、历史、标签复用
- `crates/looknest-app`：窗口、侧栏、列表、路径栏、菜单和快捷键

## 许可证

MIT
