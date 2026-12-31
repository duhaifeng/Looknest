# Looknest

Looknest 是一个轻量、Finder 风格的文件浏览器。第 1 阶段先在 macOS 上完成目录浏览、打开文件，以及同一路径复用已有标签。

## 第 1 阶段能做什么

- 启动后进入家目录，也可指定路径：`looknest` 或 `looknest ~/Downloads`
- Finder 风格界面：系统文件图标、SF Symbols 按钮、原生菜单栏，跟随系统深浅色
- 侧栏进入家目录、桌面、文稿、下载
- 列表显示名称、修改日期、大小，文件夹排在前面
- 双击进入文件夹，双击文件用系统默认应用打开
- 前进、后退、上级；底部路径栏可点击跳转，`⌘L` 直接输入路径
- 按名称、大小、时间排序，可显示或隐藏点文件
- 单击、Cmd 多选、Shift 连选
- 右键：打开、在终端打开、复制路径
- 再次打开同一路径时，前置已有标签
- 外部增删文件后，当前目录列表会自动刷新

第 1 阶段暂不做：复制移动删除、废纸篓、Quick Look、图标视图、搜索、拖放、注册为默认文件浏览器。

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

## 仓库结构

- `crates/looknest-fs`：读目录、取元数据、监视变化、用系统打开文件或终端
- `crates/looknest-core`：路径、排序、选择、历史、标签复用
- `crates/looknest-app`：窗口、侧栏、列表、路径栏、菜单和快捷键

## 许可证

MIT
