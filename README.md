# Quick Clip Shot

Quick Clip Shot 是一个用 Rust + Tauri 2 开发的 Windows 便捷截屏工具。启动后可通过全局快捷键 `Ctrl + D` 进入截屏模式，拖拽选择屏幕区域后按 `Enter` 或点击「确定」，截图会直接写入 Windows 剪切板，方便粘贴到聊天、文档或图片编辑器中。

## 功能

- `Ctrl + D` 全局快捷键唤起截屏模式
- 支持鼠标拖拽框选截图区域
- 支持 `Enter` 确认、`Esc` 取消
- 确认后将所选区域以 Windows 位图格式写入剪切板
- 基于 Tauri 2，前端为轻量静态 HTML/CSS/JS

## 环境要求

- Windows 10/11
- Rust 1.77.2 或更高版本
- Node.js 18 或更高版本
- WebView2 Runtime（现代 Windows 通常已自带）

## 开发运行

```bash
npm install
npm run dev
```

启动后点击主窗口的「立即截屏」，或在任意位置按 `Ctrl + D` 进入截屏模式。

## 构建

```bash
npm run build
```

调试构建与安装包验证：

```bash
npm run check
```

构建产物位于：

- `src-tauri/target/release/quick-clip-shot.exe`
- `src-tauri/target/release/bundle/`

调试构建产物位于：

- `src-tauri/target/debug/quick-clip-shot.exe`
- `src-tauri/target/debug/bundle/`

## 项目结构

```text
.
├── index.html                 # Tauri 前端入口
├── src/
│   ├── main.js                # 框选交互与 Tauri invoke 调用
│   └── styles.css             # 主界面与截屏覆盖层样式
├── scripts/build-frontend.mjs # 静态前端构建脚本
└── src-tauri/
    ├── src/lib.rs             # Tauri 命令、快捷键和窗口协调
    ├── src/screenshot.rs      # Windows GDI 截屏与剪切板写入
    └── tauri.conf.json        # Tauri 2 配置
```

## 使用说明

1. 启动应用。
2. 按 `Ctrl + D` 或点击「立即截屏」。
3. 拖拽选择要截图的区域。
4. 按 `Enter` 或点击「确定」。
5. 在目标应用中使用 `Ctrl + V` 粘贴截图。

> 多显示器环境下会按 Windows 虚拟屏幕坐标捕获区域；混合 DPI 的复杂显示器组合建议优先在主显示器上使用。 
