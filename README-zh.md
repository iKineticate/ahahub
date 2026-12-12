# ahahub

[English](README.md) | **中文**

一个 视觉效果 Windows HUD，实现窗口管理等功能

![界面效果](screenshots/overlay-glow-idle.png)

## 环境要求

- Windows 10 或 11
- Rust 1.85+（项目使用 edition 2024）
- 如果想让 HUD 压住全屏游戏，需要**以管理员身份**运行：启动时程序会尝试带着 UIAccess 令牌重新启动自己。拿不到令牌也能用，只是全屏应用可能把 HUD 盖住。

## 构建与运行

```powershell
cargo run              # 调试版：带控制台日志，窗口可以被截图
cargo build --release  # 优化版
```

调试版故意保持"可截屏"，方便边改 UI 边看效果；发布版才会把自己从录屏里隐藏。

## 按钮

屏幕上的顺序按实测宽度排列，所以下表不是视觉顺序。

| 行 | 徽章 | 作用 |
| --- | --- | --- |
| Window | Top | 对焦点窗口切换置顶 |
| Window | Focus | *占位* |
| Window | Minimize | *占位* |
| Window | Maximize | *占位* |
| Window | Transparent | *占位* |
| Window | Overlay | *占位* |
| Terminal | — | *占位* |
| Alacritty | — | *占位* |
| Gradient | — | 切换渐变配色 |
| Keycast | — | *占位 —— 屏幕按键显示* |
| Hide | — | *占位* |
| Settings | — | *占位* |
| Exit | — | 退出程序 |

占位按钮只会打一条 `[action]` 日志，不做其它事情。


## 目录结构

```
src/
├─ main.rs              组装：建 UI、起定时器、分发点击
├─ single_instance.rs   单实例（全局互斥体）
├─ uiaccess.rs          提权重启，拿到"超级置顶"
├─ view/                Slint 侧
│  ├─ buttons.rs        按钮目录与动作分发
│  ├─ glow.rs           每行的光晕遮罩
│  └─ mod.rs            MainWindow → HWND 的桥、行数据转换
└─ window/              所有与 Windows 窗口打交道的代码
   ├─ overlay.rs        我们自己的窗口：样式、停靠、保持置顶
   ├─ target.rs         谁持有焦点
   ├─ size.rs           Normal / Maximized / Fullscreen 分类
   └─ topmost.rs        置顶状态

ui/                     Slint 界面源码
├─ main.slint           窗口布局、定时器、宽度测量
├─ button.slint         单行：光晕、文字、徽章、悬停
└─ theme.slint          OKLCH 渐变引擎与五套配色
```

## 说明

- 窗口动作永远作用在**点击那一刻持有焦点的窗口**上。HUD 从不夺取焦点，所以点完一行之后桌面状态（包括焦点）保持原样。
- "全屏"是靠几何尺寸判断的（可见边框等于显示器矩形，用 `DwmGetWindowAttribute` 取），因为无边框全屏窗口并没有被标记为"最大化"。
- 配色在 Slint 内部用 OKLCH 计算，避免渐变中途经过灰色。

## 许可证

MIT — see [LICENSE](LICENSE).. UI built with [Slint](https://slint.dev) under the Slint Royalty-free License.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)