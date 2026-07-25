# 29 · 距离 Electron 还差哪些 + JS/DOM 事件覆盖核对

> 方法:Electron 模块面与 DOM 事件全集**联网核实**(electronjs.org/docs、MDN
> Element 事件参考,2026-07);svelte-rs 现状以**仓库代码实证**为准(main =
> 事件 12 个模板属性 + 多窗体 run_multi + disabled + 右键/指针移动派发,即本轮
> #62–#68 合入后的状态)。判定依据随行给出代码位置。

---

## TL;DR

**两个问题分别回答:**

1. **距离 Electron 还差哪些** —— 要先分清**两层**,否则会把"路线选择"误当"缺口":
   - **架构层(不是缺口,是另一条路)**:svelte-rs 是**原生场景树 UI**(编译期细粒度
     更新,winit + taffy + Parley + CPU/vello),**不是 Chromium/webview 壳**。所以它
     永远不会"追平"Electron 的 web 面——无 HTML/JS/CSS 网页内容、无 V8/Node、无
     DevTools、无 npm 前端生态、无 Web API。它的**同类**是 Tauri(去掉 webview)/
     egui / Slint / Dioxus-native,不是 Electron 的渲染器。**代价**:不能复用 Web
     前端资产;**收益**:内存/启动/包体一个量级优势(百万控件 28MB vs Electron 每窗
     数百 MB)、真原生渲染。**IPC** 在 svelte-rs 不存在也不需要(单进程共享运行时,
     跨窗联动免费),不是能力缺口而是架构红利。
   - **桌面外壳集成层(真缺口、可补)**:这才是"距离 Electron"里该谈的部分。多窗体
     本轮已补(`run_multi`);但**窗口属性控制、应用菜单、系统托盘、原生对话框、系统
     通知、全局快捷键、OS 文件拖入、深链/协议、自动更新、签名安装器——目前基本全空**。
     好消息:这些多数与渲染路线正交,引 Rust 生态成熟 crate(muda/tray-icon/rfd/
     notify-rust/global-hotkey/opener)+ 转发 winit 既有事件即可,不动内核。

2. **JS 上有的事件是否全覆盖** —— **否,但"桌面有意义的高频交互事件已覆盖大半**"。
   模板层 12 个 `on*` 属性(onclick/onkeydown/onkeyup/onfocus/onblur/onpointerenter/
   onpointerleave/oninput/onsubmit/onscroll/oncontextmenu/onpointermove)+ 内部完整的
   IME/剪贴板/文本编辑/五段键盘路由。**缺口**集中在:`dblclick`/`auxclick`(中键)、
   `pointerover/out/cancel/capture`、`change`/`beforeinput`/`select`(作为事件)、
   **拖放(drag-and-drop)**、**触屏(touch)**、`onwheel` 原始滚轮、
   `mouseover/mouseout`(vs 已有 enter/leave)。Web 独有的 `animation*`/`transition*`/
   `fullscreenchange`/`scrollsnap*` 在编译期 CSS + 原生动画模型下**无 1:1 对应也不需要**。

**一句话**:事件面对"手写桌面控件"已够用,缺的是拖放/触屏/中键这类次高频项;距 Electron
最大的一块是**原生桌面集成(菜单/托盘/对话框/通知/全局快捷键/OS 拖入)**,而非渲染或事件。

---

## §0 坐标系:svelte-rs 不是 Electron 的同类

对比前先摆正坐标,否则整份对照会失真。

| 维度 | Electron | svelte-rs |
|---|---|---|
| UI 渲染 | Chromium(HTML/CSS/JS,完整浏览器引擎) | **原生场景树**:模板编译成对 retained 树的定点更新,winit + taffy 布局 + Parley 文本 + CPU(tiny-skia)/GPU(vello)双后端。**无 VDOM/diff**(CLAUDE.md「架构速记」) |
| 逻辑运行时 | Node.js(V8)+ 渲染进程 V8 | 编译后的 **Rust**;响应式是线程内 runtime(句柄 `Copy + !Send`) |
| 进程模型 | 多进程(main ↔ N renderer),靠 **IPC** 通信 | **单进程**;多窗共享同一运行时,跨窗联动免序列化免总线(`shared_signal_drives_multiple_docs` 测试证:一个 signal 同时驱动多个 Doc) |
| "CSS" | 真浏览器 CSS 引擎 | 真实 CSS 语法的**封闭子集**在**编译期**求解成原生样式,零运行时选择器引擎(docs/CSS-SUPPORT、research/12) |
| DevTools / Web API | 有(F12、fetch、localStorage、WebGL…) | 无(不是浏览器) |
| 生态 | npm(海量前端) | Cargo(Rust);无前端包复用 |
| 内存 / 启动 / 包体 | 每窗数百 MB,启动数百 ms,包体 ~100MB+ | 百万控件 28MB 工作集(CPU 后端实测,research/16-18);原生启动;包体一个量级小 |

**结论**:凡是"能不能跑网页/复用 React 组件/用 npm"这类问题,答案是**架构性地不能**,
且**这是设计目标**(编译到原生换性能),不列为"缺口"。下面 §1 只谈**桌面外壳集成**
这个正交面——那才是 Electron 应用真正依赖、而 svelte-rs 目前欠缺的。

---

## §1 距离 Electron:桌面外壳能力对照

逐 Electron 模块核对。状态:✅ 已实现 / 🚧 部分 / ❌ 无 / 🟦 架构性不适用。

### 1.1 窗口(BrowserWindow / BaseWindow）

| 能力 | Electron | svelte-rs | 依据 / 补法 |
|---|---|---|---|
| 多窗口 | `new BrowserWindow()` ×N | ✅ **本轮已补**:`run_multi(vec![(标题, build), …])` 启动即开 N 窗;`App` 拆循环级 + 每窗 `Pane`,`windows: HashMap<WindowId, Pane>` 路由;共享运行时跨窗联动零样板 | sv-shell `run_multi`、`struct Pane`、`examples/multi-window` |
| 运行期动态开窗 | 随时 `new` | ✅ **2026-07-25 落地**:`open_window(options, build)`——按 open-issues 预记的方案(thread_local BuildFn 队列 + 无载荷 Wake 唤醒,`!Send` 约束下批末兑现);新窗共享线程内响应式运行时 | sv-shell window.rs;examples/window-ctl「开新窗」 |
| 窗口标题 | `setTitle` | ✅ **2026-07-25 落地**(推进本报告 §3):创建时 `WindowOptions.title`,运行期 `WindowCtl::set_title` | sv-shell window.rs;`window_of(doc)` 取控制柄 |
| 尺寸 / 位置 | `setBounds/setPosition/setSize` | ✅ 同上:`WindowOptions.inner_size/position` + `WindowCtl::set_inner_size/set_outer_position/inner_size/outer_position`(逻辑坐标) | examples/window-ctl |
| 最小/最大尺寸约束 | `setMinimumSize` | ✅ 同上:`min_inner_size`/`max_inner_size`(创建时 + 运行期) | 同上 |
| 可调整大小 | `resizable` | ✅ 同上:`WindowOptions.resizable` + `WindowCtl::set_resizable` | 同上 |
| 无边框 / 透明 / 置顶 | `frame:false`/`transparent`/`alwaysOnTop` | ✅ 同上:`decorations:false`/`transparent`(CPU 后端画不透明底,完整透明合成待 vello)/`always_on_top` + 运行期 `set_decorations/set_always_on_top` | 同上 |
| 全屏 / 最小化 / 最大化(程序控制) | `setFullScreen`/`minimize`/`maximize` | ✅ 同上:`set_fullscreen(无边框全屏)/set_maximized/set_minimized` + `is_fullscreen/is_maximized`;`WindowCtl::close/set_visible/focus/request_user_attention` 一并有 | 同上 |
| 窗口图标 | `icon` | ✅ 同上:`icon_rgba`(RGBA8;畸形忽略并 warn)+ 运行期 `set_icon_rgba` | 同上 |
| 模态子窗 | `modal:true, parent` | 🚧 只有**自绘**模态弹层(overlay `Anchor::WindowCenter`),非独立 OS 窗 | overlay.rs;真原生模态需 winit 子窗 + OS modal |
| 关最后一窗才退 | 手动管 | ✅ 本轮 `windows.is_empty() → exit`(多窗语义) | sv-shell window_event CloseRequested |

**小结**:多窗体本轮补齐了"能不能开多个窗"这个门槛;**窗口属性控制面已于
2026-07-25 整面落地**(sv-shell window.rs:创建时 `WindowOptions` + 运行期
`window_of(doc) → WindowCtl`,纯 winit 转发不动内核;映射有单测、注册表有单测、
examples/window-ctl 演示)。本表剩下的 ❌ 只有**运行期动态开窗**与**真原生模态子窗**。

### 1.2 原生菜单

| 能力 | Electron | svelte-rs | 依据 / 补法 |
|---|---|---|---|
| 应用菜单栏 | `Menu.setApplicationMenu` | ✅ **2026-07-25 落地**(feature `menu`,muda):`menu::set_app_menu(doc, MenuEntry 声明树, 回调)`——win 挂窗(HWND)/ mac 应用级;加速键显示支持、按键触发 v0 未接(需 TranslateAccelerator,应用内快捷键层可承接)。**linux 不支持**(muda 需 gtk 窗,warn+false,用自绘 overlay) | sv-shell menu.rs;examples/window-ctl `--features native` |
| 系统托盘 | `new Tray()` | ✅ **2026-07-25 落地**(feature `tray`,tray-icon):`tray::set_tray(TrayOptions{图标/tooltip/菜单}, 回调)` + `remove_tray`;linux v0 不支持(需 gtk 线程) | sv-shell tray.rs |
| 右键上下文菜单 | `Menu.popup()`(原生) | ✅ 事件(`oncontextmenu`)+ **原生弹出**都有了:`menu::show_context_menu(doc, 项表, 回调, Some((x,y)))`(win;mac 需 NSView 接线暂 warn);自绘 overlay 菜单仍在(统一视觉用) | sv-shell menu.rs + overlay.rs |

**小结**:菜单三件套(菜单栏/托盘/原生右键)已在 win 上齐,mac 菜单栏可用
(右键原生弹出待 NSView 接线),linux 走自绘 overlay(muda 的 gtk 依赖是生态
现实,Electron 在 linux 上的菜单栏也常被桌面环境无视)。

### 1.3 对话框 / 通知

| 能力 | Electron | svelte-rs | 补法 |
|---|---|---|---|
| 文件打开/保存对话框 | `dialog.showOpenDialog` | ✅ **2026-07-25 落地**(feature `dialogs`):`native::pick_file/pick_files/pick_folder/save_file`(`FileDialogOptions`:标题/起始目录/预填名/扩展过滤);win/mac 系统原生,linux gtk3 | sv-shell native.rs |
| 消息框 / 错误框 | `dialog.showMessageBox` | ✅ 同上:`native::message`(Info/Warning/Error)+ `native::confirm`(OK/Cancel);自绘 `Dialog.svelte` 弹层仍在(应用内模态用) | 同上 |
| 系统通知 | `new Notification()` | ✅ **2026-07-25 落地**(feature `notifications`):`native::notify(summary, body)`;服务缺失返回 false + warn 不 panic | 同上 |

### 1.4 系统集成

| 能力 | Electron | svelte-rs | 依据 / 补法 |
|---|---|---|---|
| 剪贴板 | `clipboard`(文本+图片+HTML) | ✅ **文本**(arboard,已接 Ctrl+C/X/V 编辑内核)+ **图片**(**2026-07-25 落地**,feature `clipboard-image`:`native::clipboard_image()`/`set_clipboard_image(rgba, w, h)`,RGBA8 直通)。HTML 剪贴板无(arboard 不提供) | sv-shell `ShellClipboard` + native.rs |
| 打开外部链接/文件 | `shell.openExternal/openPath` | ✅ **2026-07-25 落地**(feature `opener`):`native::open_external`(URL/路径)+ `native::reveal_in_folder`(文件管理器定位,= `showItemInFolder`) | sv-shell native.rs |
| 全局快捷键(无焦点也触发) | `globalShortcut.register` | ✅ **2026-07-25 落地**(feature `global-hotkey`):`hotkey::register_global_hotkey("Ctrl+Shift+K", …)`/`unregister`;win/mac/x11(wayland 平台不支持,false+warn);应用内 `shortcuts` 层照旧并存 | sv-shell hotkey.rs |
| 多显示器 / 屏幕信息 | `screen.getAllDisplays` | ✅ **2026-07-25 落地**:`WindowCtl::monitors/current_monitor/primary_monitor` → `MonitorInfo`(名/物理尺寸/位置/scale/刷新率) | sv-shell window.rs |
| OS 文件拖入 | HTML5 drag/drop + `webContents` | ✅ **2026-07-25 落地**:`set_on_file_drop(doc, …)` → `FileDropEvent::{Hovered,Dropped,HoveredCancelled}`(**窗口级**,winit 不给光标坐标——§3 的订正落实为 API 形态) | examples/window-ctl(拖放区高亮 + 落下记录) |
| 系统主题(暗色) | `nativeTheme` | ✅ **2026-07-25 落地**:`WindowCtl::theme()` 当前值 + `set_on_theme_change(doc, …)` 变化回调 | 同上 |
| 电源事件 | `powerMonitor` | ❌ 无 | 平台 API / crate |
| 无障碍 | Chromium a11y | ✅ **AccessKit** 已接(语义树增量推送、动作派发,research/24) | sv-shell a11y.rs |

### 1.5 分发 / 更新 / 协议

| 能力 | Electron | svelte-rs | 依据 |
|---|---|---|---|
| 打包安装器 | electron-builder/forge(nsis/dmg/deb) | 🚧 `examples/showcase` 有 cargo-packager 配置产 nsis/dmg/appimage **未签名**(手动工作流,DESIGN R4) | 无代码签名/公证 |
| 自动更新 | `autoUpdater` | ❌ 无 | 引 tauri-updater 类方案(需更新服务器,外部前置) |
| 深链 / 自定义协议 | `protocol`/`setAsDefaultProtocolClient` | ✅ **2026-07-25 落地(Windows)**:`app::set_as_default_protocol_client(scheme)` 运行时写 HKCU(与 Electron 同层);接收经**单实例转发**——`ensure_single_instance` + `set_on_second_instance`(= Electron `requestSingleInstanceLock` + `'second-instance'`,std-only TCP 会合,无新依赖)。mac/linux 是安装期产物(warn+false) | sv-shell app.rs;真 TCP 回环测试 |
| 崩溃上报 | `crashReporter` | ✅ **本地最小面 2026-07-25**:`app::install_panic_hook(dir)`——panic 载荷/位置/回溯落盘 `crash-{ts}.log`,链式不吞原输出;**无上传**(上传需服务端,外部前置) | sv-shell app.rs |

---

## §2 JS/DOM 事件覆盖核对

完整 DOM 事件全集(MDN Element,2026-07 核实)× svelte-rs 现状。列:
**✅ 有模板属性** / **🟨 内部有(功能覆盖但无 `onX` 属性)** / **❌ 未做** / **🟦 Web 独有·原生无对应也不需要**。

事件流三层:**codegen**(`sv-compiler` 把 `on*` 翻成 sv-ui setter)→ **ui**(`ViewNode`/
`InputState` 存回调)→ **shell**(winit `WindowEvent` 派发)。

### 2.1 鼠标 Mouse

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `click` | ✅ `onclick` | 命中 + `set_on_click`;键盘 Enter/Space 也走激活段触发 |
| `contextmenu` | ✅ `oncontextmenu` | **本轮**:shell `MouseButton::Right` 命中派发,回调带逻辑 `(x,y)` |
| `mousedown`/`mouseup` | ✅ 经 `onpointerdown`/`onpointerup` | **2026-07-25 落地**(推进本报告 §3 事件面 #2):`on_pointer_down/up`(sv-ui)原只内部接 `:active`,此轮 codegen 暴露为模板属性,与 `:active` **合成一次设入**;无 `onmousedown/up` 别名(Pointer Events 取代 Mouse Events) |
| `mouseenter`/`mouseleave` | ✅ 经 `onpointerenter`/`onpointerleave` | shell `update_hover` 派发;Pointer Events 取代 Mouse Events(现代做法) |
| `mousemove` | ✅ 经 `onpointermove` | **本轮**:shell `CursorMoved` 命中派发,逻辑坐标 |
| `mouseover`/`mouseout` | ❌ | 与 enter/leave 的区别是冒泡+子元素进出重触发;桌面场景通常 enter/leave 已够 |
| `dblclick` | ✅ `ondblclick` | **2026-07-25 落地**:`click_streak()` 连击计数上提到每次按下(文本选词共用),第二击命中派发,签名 `\|x, y\|` 逻辑坐标、DOM 序在 click 后;禁用门同点击 |
| `auxclick`(中键) | ✅ `onauxclick` | **2026-07-25 落地**:`MouseButton::Middle` 命中派发,签名/门与 contextmenu 同构 |
| `wheel` | ✅ `onwheel` | **2026-07-25 落地**:签名 `\|dx, dy\| -> bool`(逻辑像素、DOM deltaY 口径);**返回 true = 消费**(取消默认滚动,preventDefault 心智,Ctrl+滚轮缩放用),false 时滚动链照走、与 `onscroll` 共存 |

### 2.2 指针 Pointer

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `pointerenter`/`pointerleave` | ✅ `onpointerenter`/`onpointerleave` | 见上 |
| `pointermove` | ✅ `onpointermove` | 本轮 |
| `pointerdown`/`pointerup` | ✅ `onpointerdown`/`onpointerup` | **2026-07-25 落地**:见 §2.1 mousedown/up;与 `:active` 合成,禁用门同点击。`onpointerup` 挂 shell `self.pressed`(按下目标),需与按下成对 |
| `pointerover`/`pointerout` | ❌ | 同 mouseover/out |
| `pointercancel` | ❌ | 无触屏/笔,暂无来源 |
| `gotpointercapture`/`lostpointercapture` | ❌ | 无显式指针捕获 API(拖动靠 shell `drag_input`/`drag_scroll` 内部状态实现"跟手",不暴露捕获事件) |
| `pointerrawupdate` | ❌ | 高频原始更新,未做 |

### 2.3 键盘 Keyboard

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `keydown` | ✅ `onkeydown` | 自动 `set_focusable`;`KeyEvent` 带 DOM 心智 `stop_propagation()`/`prevent_default()` |
| `keyup` | ✅ `onkeyup` | 与 keydown 共用 `on_key` 槽,按 `released` 相位分派(只走捕获/冒泡段) |
| `keypress`(弃) | 🟦 | Web 已废弃;字符输入走 IME/`text` 路径 |
| — 五段路由 | ✅ 超出 DOM 单一模型 | `dispatch_key`:捕获 → 冒泡 → Tab 导航 → Enter/Space 激活 → 快捷键(research/20) |

### 2.4 焦点 Focus

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `focus`/`blur` | ✅ `onfocus`/`onblur` | 合成进单一 `set_on_focus_change(bool)`,与 `:focus` 伪类共线 |
| `focusin`/`focusout`(冒泡版) | ❌ | 焦点变化回调不冒泡;桌面单焦点模型,通常不需要 |

### 2.5 表单 / 输入 Form

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `input` | ✅ `oninput`(`<input>`,签名 `\|&str\|`) | 挂在 `InputState`;`bind:value` 内部也用它 |
| `submit` | ✅ `onsubmit`(单行 Enter) | 文本输入回车触发 |
| `change` | 🟨 由 `bind:value`/`bind:checked` 覆盖语义 | 无独立 `onchange` 事件,但双向绑定达成同效 |
| `beforeinput` | ❌ | 未做(可用于输入拦截/改写) |
| `select`(选区变化) | 🟨 内部 | 文本选区(双击选词/三击全选/拖选)在 `InputState`,不作 `onselect` 事件暴露 |
| `reset` | 🟦 | 无 `<form>` 宿主概念 |

### 2.6 剪贴板 / IME

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `copy`/`cut`/`paste` | 🟨 内部(Ctrl+C/X/V) | 编辑内核直接处理,**无 `oncopy/oncut/onpaste` 事件属性**(不能拦截/改写剪贴板内容) |
| `compositionstart`/`update`/`end` | 🟨 内部(winit `Ime` → `handle_ime`) | IME 预编辑 over-the-spot、候选窗跟随光标(research/21);功能完整,但**无 `oncompositionX` 事件属性** |

### 2.7 滚动 / 滚轮 Scroll·Wheel

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `scroll` | ✅ `onscroll`(`Fn(f32,f32)` 新 (x,y)) | + `bind:scrolly` 双向桥、虚拟化(research/22) |
| `wheel` | ✅ `onwheel` | 见 §2.1(2026-07-25) |
| `scrollend`/`scrollsnapchange` | ❌ / 🟦 | scroll-snap 是 CSS 特性,未做 |

### 2.8 拖放 Drag & Drop

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `dragstart`/`drag`/`dragend`/`dragenter`/`dragover`/`dragleave`/`drop` | ❌ **全无** | HTML5 拖放协议未做。**注意区分**:①元素间拖放(reorder/拖拽上传)——`onpointermove` + 手写状态可搭出，但无 dataTransfer 协议;② **OS 文件拖入**——winit 有 `DroppedFile/HoveredFile`,shell 未转发（§1.4）。**这是与 Electron 差距较明显的一类** |

### 2.9 触屏 Touch

| DOM 事件 | svelte-rs | 说明 |
|---|---|---|
| `touchstart`/`move`/`end`/`cancel` | ❌ 全无 | winit 有 `Touch` 事件，shell 落 `_ => {}`；桌面优先，触屏（含鸿蒙）是后续 |

### 2.10 Web 独有 · 原生无对应也不需要(🟦)

| DOM 事件 | 为何不需要 |
|---|---|
| `animationstart/iteration/end/cancel`、`transitionrun/start/end/cancel` | svelte-rs 动画是**原生模型**(`in:fade` 编译期 + anim 载荷 + 帧调度 ADR-6),非 CSS 动画的 DOM 事件回调 |
| `fullscreenchange/error` | 全屏是窗口 API（§1.1）非文档事件 |
| `scrollsnapchange/changing` | CSS scroll-snap 未做 |
| `securitypolicyviolation`、`beforematch`、`contentvisibility*`、`beforexrselect`、`DOMActivate`(弃) | 浏览器/CSP/WebXR 语境，无对应物 |

### 2.11 事件系统语义差异(非缺口，刻意)

- **事件修饰符 `|once`/`|preventDefault` 等**:❌ 与 Svelte 5 同步不做（5 已删）；键盘侧
  给了 `KeyEvent::stop_propagation()`/`prevent_default()` 方法（DOM 心智）。
- **`on:` 遗留指令**:硬错误 + 指路属性形态（对齐 Svelte 5）。
- **冒泡**:键盘有真冒泡（沿焦点父链）；指针/点击是**命中最上层单点派发**，不做 DOM 式
  指针冒泡（桌面惯例，避免全树冒泡开销）。

---

## §3 结论与优先级建议

### 事件面:够手写控件,缺次高频与拖放/触屏

**已覆盖**(模板属性 12 + 内部完整 IME/剪贴板/编辑/五段键盘):足以手写按钮、表单、
可点击/悬停/获焦/滚动的交互控件，右键与自定义拖拽（pointermove）本轮补上。

**建议补的顺序**(按"手写桌面应用"痛感):
1. ✅ **~~OS 文件拖入~~**(2026-07-25 落地):按"窗口级 drop 回调"方案——
   `set_on_file_drop(doc, …)` → `FileDropEvent::{Hovered,Dropped,HoveredCancelled}`
   (winit 不带光标坐标的约束落实为 API 形态,不做假坐标)。
2. ✅ **~~`onpointerdown`/`onpointerup` 模板属性~~**(2026-07-25 落地)——内部回调本已有,此轮 codegen 暴露 + 与 `:active` 合成一次设入;手写拖拽/长按的按下-抬起对。守卫见 open-issues。
3. ✅ **~~`onwheel` 原始滚轮 + `ondblclick`~~**(2026-07-25 落地:onwheel 带
   消费语义 `-> bool`,ondblclick 复用连击计数)。**事件面 1-3 全落**。
4. 元素间拖放协议（dataTransfer）、触屏——有前置（拖放设计 / 触屏设备），排后。

### Electron 面:最大缺口是原生桌面集成

**架构层不追**（web 内容/npm/DevTools 是路线选择）。**该补的桌面外壳集成**，按性价比:
1. ✅ **~~窗口属性暴露~~**(2026-07-25 落地,连带 OS 文件拖入/系统主题/多显示器/
   `close/focus/flash`——sv-shell window.rs,`WindowOptions` + `WindowCtl`,
   examples/window-ctl)。
2. ✅ **~~原生文件/消息对话框~~**(2026-07-25 落地,feature `dialogs`:pick/save/
   folder/message/confirm,`sv_shell::native`)。
3. ✅ **~~系统托盘 + 应用菜单 + 原生右键菜单~~**(2026-07-25 落地,features
   `menu`/`tray`:`set_app_menu`/`show_context_menu`/`set_tray`,win 全通、
   mac 菜单栏通,linux 走自绘 overlay)。
4. ✅ **~~系统通知、打开外部链接~~**(2026-07-25 落地,features `notifications`/
   `opener`:notify/open_external/reveal_in_folder)。
5. ✅ **~~全局快捷键、多显示器信息~~**(全局快捷键 2026-07-25 落地,feature
   `global-hotkey`;多显示器已随 1)。
6. ~~运行期动态开窗~~(✅)~~、深链/协议~~(✅ win 运行时注册 + 单实例转发,
   2026-07-25)、自动更新、代码签名——**清单只剩自动更新与签名两项**
   (外部前置:更新服务器/证书)。图片剪贴板、崩溃落盘(本地)、单实例
   同日一并落地(`clipboard-image` feature / `app` 模块)。

**判断**:svelte-rs 距"能替代 Electron 写一个典型桌面工具应用"，**渲染和事件已不是主要
障碍**（本轮补完多窗体 + 右键 + 指针移动后尤其如此）；**主要障碍是原生桌面集成层的
广度**——而这层多数是"引 crate + 转发 winit 事件"的工程活，不涉及内核重构。Rust 桌面
生态（tao/tauri 沉淀的 muda/tray-icon/rfd/notify-rust/global-hotkey）已把这些 crate 备好。

---

## 附录 A · Electron 主进程模块全集(联网核实 2026-07)

窗口/视图:app、BaseWindow、BrowserWindow、View、WebContentsView、ImageView、
webContents、webFrameMain ·
原生 UI:Menu、MenuItem、Tray、TouchBar、ShareMenu ·
对话/通知:dialog、Notification、pushNotifications ·
系统:globalShortcut、shell、clipboard、nativeImage、nativeTheme、screen、
powerMonitor、powerSaveBlocker、systemPreferences、desktopCapturer、safeStorage ·
进程/IPC:ipcMain、MessageChannelMain、MessagePortMain、utilityProcess、crashReporter ·
网络:net、session、protocol、inAppPurchase ·
分发:autoUpdater。

## 附录 B · DOM 事件全集(MDN Element,联网核实 2026-07)

Mouse:click、dblclick、mousedown/up/move/enter/leave/over/out、contextmenu、auxclick ·
Pointer:pointerdown/up/move/enter/leave/over/out/cancel/rawupdate、got/lostpointercapture ·
Keyboard:keydown、keyup ·
Focus:focus、blur、focusin、focusout ·
Form:input、beforeinput、change、select、submit、reset ·
Drag:dragstart、drag、dragend、dragenter、dragover、dragleave、drop ·
Touch:touchstart/move/end/cancel ·
Wheel:wheel · Scroll:scroll、scrollend、scrollsnapchange/changing ·
Clipboard:copy、cut、paste · Composition:compositionstart/update/end ·
Animation:animationstart/iteration/end/cancel · Transition:transitionrun/start/end/cancel ·
Fullscreen:fullscreenchange/error。

## 数据来源

- Electron API 模块:<https://www.electronjs.org/docs/latest/api/app>(sidebar 全模块)
- DOM 事件参考:<https://developer.mozilla.org/en-US/docs/Web/API/Element>、
  <https://developer.mozilla.org/en-US/docs/Web/Events>、<https://www.w3.org/TR/uievents/>
- Rust 桌面生态 crate:tray-icon / muda / rfd / notify-rust / global-hotkey / opener
  (tao·tauri 生态,见 <https://crates.io/crates/tray-icon>、<https://lib.rs/gui>)
- svelte-rs 现状:仓库代码实证(sv-compiler/codegen.rs 事件白名单、sv-ui/lib.rs
  ViewNode·InputState·RareHandlers、sv-shell/lib.rs window_event·run_multi、
  docs/SVELTE-SUPPORT.md、docs/plans/open-issues.md)
