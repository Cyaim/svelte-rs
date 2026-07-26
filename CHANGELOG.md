# 更新日志 / Changelog

格式沿用 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/),
版本号遵循下述 **0.x 语义化政策**。

## 版本政策(0.x 期)

尚未 1.0,API 会变。本仓库对 0.x 采用 Cargo 的 0.x 兼容规则并额外承诺:

- **minor 号(0.X.0)= 破坏性变更**;**patch 号(0.0.X)= 向后兼容**。
- 破坏性变更必须在本文件 `Changed` / `Removed` 段落写明**迁移方式**。
- 每次发版前跑 `cargo semver-checks`,漏报的破坏性变更按 bug 处理。
- 三类**已排期**的破坏性变更——双前端内核合并、`on:` 事件语法收敛、
  帧调度语义(ADR-6)——**已于 2026-07-22/23 全部落地**(迁移方式见下方
  [未发布] 的变更/移除段);谈 1.0 还差 crates.io 首发与稳定期。

首发 crate(同版本号、依赖序推送):sv-reactive → sv-ui → sv-compiler →
sv-macro → **sv-lottie / sv-pag**(sv-shell 的可选依赖,即便默认关也须在
registry 就位——crates.io 要求 optional 依赖同样已发布)→ sv-shell →
伞 crate svelte-rs,共 **8 crate**。**不随首发的 crate 均已标 `publish = false`
作为误发护栏**(都不在这 8 个的依赖闭包里):`sv-lsp`(LSP MVP)、`sv-vap`
(VAP,需应用侧 H.264 解码)、以及组件库轨道的 `sv-arco` / `sv-arco-tokens`
(随 D 单独排期)。`examples/` 不发布。

## [未发布]

### 新增

- **`examples/arco-pro`:Arco Pro 风格中后台(sv-arco 组合实证,2026-07-26)**:
  登录页 → 顶栏 + 侧栏菜单 + 五页面(工作台/数据分析/数据列表/表单页/
  个人中心),登录态与页面切换全走 `if_block` 响应式重建,**32 个 arco 组件
  全量上场**组合成真实应用形态(指标卡 Grid/手排柱状图/筛选表格/分步表单/
  权限树/Skeleton 加载位;受控单枚 Radio 的互斥由 if_block 重建表达)。
  离屏验证面:`--png` 逐页出图;`--flow` **真点登录钮**走通登录页→主布局
  的端到端交互链(30→217 节点断言 + 点击后出图)。橱窗证"各自能用",
  这里证"组合成立"。

- **`:disabled` 伪类样式 + Message 顶部锚(2026-07-25)**:`:disabled`
  按 open-issues Phase 2 预记方案落地——元素级镜像信号 `__dis` 随
  `disabled={表达式}` 的 effect 同步,样式重算尾追垫最后(盖过 hover/
  active/focus,浏览器直觉),规则头与嵌套 `&:disabled` 两形态;
  Input.svelte 迁伪类作首个真组件验收。overlay 新增 `Anchor::WindowTop`
  (顶部居中距顶 24)+ 模板 `anchor="top"`,Message 迁顶部(A5 锚点降级
  清账)。arco 降级清单仅存字重(fontique,R3)与动效(transition,C2)
  两项框架路线项。
- **SVG 图标管线(A3 后半场,2026-07-25)——D 轨道 A0–A6 全完结**:
  sv-ui 新增 `parse_svg_path`(SVG path `d` 全集:M/L/H/V/C/S/Q/T/A/Z、
  隐式重复、负号/双小数点分隔、弧标志粘连;**弧按 SVG 1.1 F.6 端点→中心
  参数化拆 ≤90° 段转三次贝塞尔**,arco 真实图标全集 + 圆包围盒契约测试
  钉住)+ `ElementKind::Icon` 内容节点(fg 继承上色、1em 固有尺寸、
  dump 印段数);sv-shell 渲染臂走既有 fill_path/stroke_path(线性系圆帽
  圆角描边,填充系 evenodd),无 usvg 依赖、不预光栅(HiDPI 无损);
  a11y Role::Image。`sv_arco::icons` 八枚(check/close/down/loading +
  四枚状态实心圆,vendored 2.66.16);**Alert 状态图标、Modal ✕ 已回填**,
  gallery 图标展区。像素落墨/树上图标/✕ 关闭真点守卫。ViewNode 400→408
  (kind 门控内容载荷;下个载荷前先合并 payload enum,注释记账)。
- **sv-arco A6 数据重件三组件——组件波次 A1–A6 全完结,共 32 组件
  (D 轨道,2026-07-25)**:Table(等分列 flex-grow、表头 gray-2、行分隔
  + hover)、Tree(两级降级版:u64 位掩码展开、叶选中 + (组,叶) 回调)、
  DatePicker(内联月面板:蔡勒历法纯算术、月导航跨年进位、选日回调;
  测试钉 2026-07=31 天周三起、6 月 30 天、连翻 7 月跨年)。
  **框架级修复(日历撞出)**:块容器镜像补 `flex_wrap` + Row 情形
  `flex_shrink=1`(本仓 Style 缺省 shrink=0,内容超宽的镜像容器压不回父
  约束 → wrap 父里的 {#each} 永不折行)。
- **sv-arco A5 弹层件六组件——计划内组件波次 A0–A5 完结,共 29 组件
  (D 轨道,2026-07-25)**:Tooltip(sv_ui::tooltip 原语代付 400ms 延时/
  防抖/a11y)、Dropdown(点击下拉,on_select(i))、Select(单选 selected
  双向,弹开白底 primary 描边与 Input 聚焦同构)、Modal(居中模态:焦点
  陷阱/Esc LIFO/点外关闭全由 overlay 原语代付;children 插槽 + 确定/取消)、
  Message + `show_message`(await_block 计时、完成回调主线程写信号自动
  消失——线程内响应式约束下的合规定时;锚点降级:overlay 无窗口顶部锚,
  居中显示已记 README)、Popconfirm(确认气泡 OK/Cancel)。6 项行为测试
  (真开合/选择回流/回调/定时消失真泵)+ gallery 可交互展区。
- **sv-arco A4 容器布局件十组件(D 轨道,2026-07-25)**:Card(标题/extra/
  children 插槽 + 46px 头 + 分隔线)、GridRow/GridCol(span 比例列——无
  百分比宽度以 flex-grow 降级,@attach 写入)、List(头 + 行分隔 + hover
  fill-1)、Menu(vertical 平铺,选中 fill-2 底 primary-6 文)、Tabs(line
  形态墨条 2px,占位恒在切换不跳)、Progress(line 四状态,条宽 @attach
  按 percent 算)、Pagination(全量页码,active primary-1 底、越界钳)、
  Steps(circle 三态 finish/process/wait + 连线变色)、Skeleton(行占位,
  末行 60%)。11 项行为测试 + gallery 展区。
  **框架级修复(Grid 撞出)**:块容器「镜像父 flex 上下文」从 each 扩展到
  **if/key/await/mount 全部块原语**——`{@render}` 编译为 key_block,其容器
  竖排把 Grid 列隔断;镜像 direction 为 Row 时容器 flex-grow=1 填主轴
  (否则子列的比例 grow 无余量可分)。virtual_list 刻意不镜像(虚拟化
  偏移按竖排算)。
- **sv-arco A2 表单件六组件(D 轨道,2026-07-25)**:Checkbox(bind:checked,
  行/框皆可点、单点派发不双触发)、Radio(受控)+ RadioGroup(互斥,
  selected 双向 i32)、Switch(两尺寸,padding+justify 两态滑,无动效版)、
  Input(fill-2→hover fill-3→**聚焦白底 + primary 描边**,error/warning
  三态 × 四尺寸,:focus 接线验收)、InputNumber(button 形态步进钳制 +
  手输解析、非法输入 danger-6 红字、光标不跳的单向回显策略)。全部 vendored
  上游 token(2.66.16)+ 17 项离屏行为测试 + gallery 展区。
  顺带两处框架增强:**`{#each}` 容器镜像父 flex 上下文**(sv-ui:direction/
  gap/align/justify 创建时快照——横排父里的列表此前恒竖排且样式够不着容器,
  Radio.Group 横排组撞出;keyed 变体同修,守卫
  `each_container_mirrors_parent_flex_context`);**`.svelte` 的
  `placeholder={表达式}`**(建树时求值一次,组件 String prop 透传用)。
- **应用级服务 `sv_shell::app` + 图片剪贴板(Electron 对标 R7–R9,2026-07-25)**:
  `ensure_single_instance(app_id)` + `set_on_second_instance`(Electron
  `requestSingleInstanceLock` + `'second-instance'`;std-only TCP 会合,魔数
  握手防端口误占,占用降级无锁运行);`set_as_default_protocol_client(scheme)`
  (深链,Windows 运行时写 HKCU 经系统 reg.exe,零新依赖;二启 argv 含深链
  URL 自动转发主实例);`install_panic_hook(dir)`(崩溃载荷/位置/回溯落盘,
  链式不吞;crashReporter 本地最小面,无上传);feature `clipboard-image`
  (`native::clipboard_image`/`set_clipboard_image`,RGBA8 直通,Electron
  `clipboard.readImage/writeImage`)。守卫:真 TCP 回环(合法转发/无关连接
  拒绝)+ panic 落盘 + 端口哈希 + 非法 scheme/坏图长度拒绝。
- **`ondblclick` + `onwheel` 模板事件(Electron 对标 R5 事件面,2026-07-25)**:
  `ondblclick={|x, y| …}`(双击,逻辑坐标;shell 连击计数上提到每次按下与
  文本选词共用,DOM 序在 click 后;禁用门同点击)、`onwheel={|dx, dy| -> bool}`
  (原始滚轮,逻辑像素、DOM deltaY 口径;**返回 true = 消费**取消默认滚动
  ——preventDefault 心智,Ctrl+滚轮缩放类手势;false 与 `onscroll` 共存)。
  另 `onauxclick={|x, y| …}`(中键,与 contextmenu 同构)。模板事件属性
  14 → **17 个**,报告 29 §3 事件面前三项全落,鼠标事件族仅剩 over/out。
- **全局快捷键 + 运行期动态开窗(Electron 对标 R4,2026-07-25)**:feature
  `global-hotkey`——`hotkey::register_global_hotkey(加速键, 回调)`/
  `unregister_global_hotkey`(窗口无焦点也触发;win/mac/x11,wayland 平台
  不支持 false+warn;与应用内 shortcuts 层并存);**`open_window(options,
  build)`**(无 feature,核心能力)——事件回调/菜单/托盘/热键里随时开新窗,
  thread_local BuildFn 队列 + Wake 唤醒批末兑现(`!Send` 约束下的 open-issues
  预记方案),新窗共享线程内响应式运行时(跨窗联动照旧零样板)。
- **原生菜单 + 系统托盘(Electron 对标 R3,2026-07-25)**:feature `menu`
  (muda)——`menu::set_app_menu`(win 窗口菜单栏 / mac 应用菜单)、
  `menu::show_context_menu`(原生右键弹出,配 `oncontextmenu` 逻辑坐标;win)、
  声明式 `MenuEntry`(Action/Separator/Submenu,muda 加速键语法,坏串降级
  warn);feature `tray`(tray-icon)——`tray::set_tray`(RGBA 图标/tooltip/
  托盘菜单)+ `remove_tray`。菜单栏/右键/托盘共用一条 muda 事件通道,
  `about_to_wait` 统一泵出、按 **id 归属**路由到各注册回调(回调中写 signal
  照常帧对齐)。**linux 不支持**(muda/tray-icon 需 gtk,warn+false 优雅降级,
  用自绘 overlay 菜单);菜单注册与窗口同生命周期(关窗自动摘)。
- **原生桌面集成门面 `sv_shell::native`(Electron 对标 R2,2026-07-25)**:
  三个独立 feature(默认全关,依赖卫生同 lottie/pag)——`dialogs`(rfd:
  `pick_file/pick_files/pick_folder/save_file` + `message/confirm`,win/mac
  系统原生、linux gtk3,避开 xdg-portal 的 async-std 拖带)、`notifications`
  (notify-rust,上限 <4.12 守 MSRV 1.88)、`opener`(`open_external` +
  `reveal_in_folder`)。同步阻塞薄门面、失败不 panic(false/None + warn);
  稳定类型不漏后端 crate。演示:`cargo run -p window-ctl --features native`。
- **窗口属性控制面 + OS 文件拖入 + 系统主题 + 多显示器(sv-shell,Electron
  对标 R1,2026-07-25)**:创建时 [`WindowOptions`](标题/尺寸/最小最大约束/
  位置/无边框/透明/置顶/全屏/最大化/RGBA 图标),`run_app_with`/`run_multi_with`
  新入口(旧 `run_app`/`run_multi` 语义不变);运行期 `window_of(doc) → WindowCtl`
  (set_title/set_inner_size/约束/位置/resizable/decorations/置顶/全屏/最大最小化/
  显隐/图标/focus/flash/close,逻辑坐标口径);OS 文件拖入
  `set_on_file_drop`(窗口级,`Hovered/Dropped/HoveredCancelled`);系统亮暗
  `WindowCtl::theme()` + `set_on_theme_change`;显示器枚举
  `monitors/current_monitor/primary_monitor → MonitorInfo`。全部是 winit 薄转发,
  不动内核;离屏路径 `window_of` 恒 None,窗口代码自然短路。sv-ui 新增
  `Doc::key()`(线程内身份键,注册表用)。演示:examples/window-ctl。

- **sv-arco-tokens:Arco Design 令牌层(调研 26 A0 波次)**:色板算法自
  `@arco-design/color` 0.4.0 逐式移植(HSL 色相路由/构造钳制/JS 舍入/暗色板
  hex 量化四个数值细节全对齐),金样 = 上游仓库自带 jest 断言原文机械提取
  (13 色板 × 亮暗 × 10 档逐字符一致);`global.less`(web-react 2.66.16,
  commit 已 pin)经入库生成器转译为 Rust 常量 + `:root` CSS 亮暗双出口,
  `tests/sync.rs` 防漂移。合规:LICENSE-ARCO + 非官方声明。
- **sv-arco:Arco 风格组件库 A1 静态件七件(调研 26 A1 波次)+
  examples/arco-gallery**:**Button** 全矩阵(4 变体 × 4 状态 × 4 尺寸 ×
  disabled)、**Tag**(14 色板 × 4 档,arco 预设缺的 yellow 按通式补齐)、
  **Badge**(standalone:count 胶囊/99+/dot,红绿蓝灰接线含 gray-4 怪癖)、
  **Divider**(纯线/线-字-线/纵向)、**Alert**(info/success/warning/error ×
  有/无标题,1px 透明边框并入 padding 保几何)、**Typography** 子集(字号
  阶梯 + 色档;secondary 按 token 原文取 text-2)、**Link**(四状态 + 禁用,
  warning 禁用色照抄 arco 的 light-2 怪癖)。取值全部就近抄 vendored
  `*-token.less`(7 份入库),行为测试 36 项(含 Button/Link 的 hover/active
  离屏状态迁移);build.rs 把令牌 `:root` 块注入各组件 `<style>` 后走
  sv-compiler(`:root` 作用域是每文件独立的)。A1 降级口径(无图标/无阴影/
  单字重/无过渡,disabled 走条件类)见 crate README。**对外是 Rust 函数
  API**(组件注册表单构建目录,跨 crate 无 `<Button>` 标签)。两 crate 均
  `publish = false`,不入首发清单。经 4 视角对抗评审(18 确认/1 驳回),
  顺带登记编译器层缺口(open-issues):if 块包装节点挡拉伸、plain 变量多
  同级闭包 move 冲突、arco 1px 透明边框未补偿几何(亚感知级)。
- **scroll-blit + 脏矩形(CPU 呈现路径)**:滚动帧把上一帧像素按位移复制、
  只重画新露出的条与滚动条列;打字/勾选/换色/焦点/光标闪烁只重画对应矩形
  (`DirtyItem::Paint` 带上了 `id`)。损伤重画走同尺寸 scratch(白底完整
  DFS + shaping 前节点剔除,坐标不平移),按矩形拷回——与全量渲染**逐字节
  相同**由差分测试守着(两种 DPI、混合操作流)。blit 入场券是整数物理位移:
  平滑滚动/滚轮/拖动的偏移全部吸附到物理像素网格(`anim::set_scroll_quantum`,
  离屏与测试不受影响)。守卫齐全:弹层/矢量动画/结构变更/小数位移/视口内
  外来绘制(隔离扫描)一律降级为多画。实测(release)3000 控件滚动场景
  离屏 12.9 → **2.2ms/帧**(5.9×,p99 3.4ms),开窗 55 → ~100fps;
  `SV_DAMAGE=0` 一键关闭。membench 新增 `--blit` 模式与 `blit_frames=`
  等尾部字段。

- **描边与路径的 Mask 裁剪(修可见渲染 bug)**:`stroke_rounded_rect` 从
  "允许出血"改为懒建矩形 Mask 遮罩——被滚动视口裁一半的输入框不再把边框
  画到滚动区外;`fill_path`/`stroke_path` 的"路径不吃裁剪"已知缺口一并补上
  (无裁剪场景零成本)。

- **增量布局(变更分级 + 持久布局树)**:每次 `bump` 分 Paint / Position / 重建
  三级(分级是 `bump` 的必传参数);渲染壳侧保留一棵**只读**布局树,滚动/打字/
  换色只走 Position 或 Paint,不再触发全树重布局(约 6000 节点滚动列表:全量
  29ms → 滚动帧 0.66ms)。C 类(结构)变更仍整棵重建。差分 fuzz 对拍全量重算。

- **`sv check`**:`cargo check --message-format=json` → 源码映射 → rustc 风格输出,
  把 `.svelte` 编译错误的行列指回 `.svelte` 源(而非生成的 `.rs`);附 `.vscode/tasks.json`
  的 problemMatcher。映射覆盖率实测 80.5%(胶水/runes 改写产物退到行级近似)。

- **三种动画格式(解析 + 像素,独立 crate)**:
  - `sv-vap`(腾讯 VAP):MP4 里抠 `vapc` 配置 + alpha/RGB 并排合成,
    `examples/vap-gift` 端到端;与 Python 参考在真实素材上逐字节对拍。
  - `sv-pag`(PAG):零依赖纯 Rust 解析位图序列帧容器档(WebP 解码与真实素材
    验证未做,见 `docs/plans/open-issues.md`)。
  - `sv-lottie`(Lottie):基于 velato(`default-features=false`,依赖树无
    vello/wgpu),自发路径命令走 tiny-skia 像素;**`AnimSource::Vector` 已接入
    场景树**——壳侧 `register_vector` 注册 + 绘制路径 `render_vector` 每帧现算
    路径直发 `Painter`(不落位图,缩放无损),裁剪栈成对平衡。
- **`Painter::draw_image`**:CPU(tiny-skia)/ vello / Recording 三后端统一图像绘制,
  是三种动画格式的共同地基;`ElementKind::Animation` 单一 kind 装所有格式,
  `set_anim_frame` 定级 Paint(一秒 60 次换帧零布局)。

- **`.svelte` 的 `<animation>` 叶子标签**:`<animation src="..." loop autoplay
  label="..." />`,建 `ElementKind::Animation` 节点(标签名描述用途、不绑格式)。
  素材经壳侧 `register_vector`/`register_frames` 接入。`view!` 宏按 ADR-2 冻结策略不加。

- **`sv-lsp`——`.svelte` 语言服务器(LSP MVP)**:打开/改动 `.svelte` 即把编译前端诊断
  (未知标签、非法属性、runes 改写失败、样式语法)实时变成编辑器波浪线
  (`textDocument/publishDiagnostics`,Full 同步)。零外部依赖(手写 `Content-Length`
  分帧 + JSON-RPC)。与 `sv check` 分工:LSP 管编辑期高频的前端错,`sv check` 管
  rustc 类型错。仍未做:补全/跳转/hover。

- **PAG 差分帧重放 + WebP 解码**:`sv_pag::replay_frame` 把位图序列(关键帧 + 脏矩形
  差分)从最近关键帧逐帧覆盖还原成整帧 RGBA,**sv-pag 仍零依赖**(解码器由调用方注入);
  `sv_shell::register_pag_webp` 用内置 `image-webp`(纯 Rust)解码后进帧注册表 → 场景树。
  仍缺:真实 `.pag` 素材验证(仓库无真文件)。

- **增量 Measure(布局)**:一帧里只有 `Measure` 变更(结构没动)时复用布局树,
  只让 taffy 重算脏子树,不整棵重建(计划步骤 3 的安全子集,不碰结构性 taffy 操作)。

- **平滑滚动**(R2 档 B S6):鼠标滚轮走 140ms ease-out 逼近目标;
  触摸板 PixelDelta 保持直通。

- **无障碍滚动与弹层语义**:可滚容器报 `ScrollView` + 偏移与 `ScrollUp/Down/
  SetScrollOffset` 动作;裁剪容器报 `clips_children`;多行输入报
  `MultilineTextInput`;弹层根按层与 modal 位报 `Dialog`/`Menu`/`Tooltip`。

- **`overflow-x` / `overflow-y` 按轴拆分**(R2 档 B):`overflow` 简写写两轴;
  分轴支持"横向裁掉、纵向滚"。

- **keyup 与捕获段**(R1 档 B):`KeyEvent.phase`、`onkeyup` / `on_key_up`、
  `Doc::set_on_key_capture`(root→焦点,先于冒泡)。抬起不触发默认段。

- **`:focus` 伪类**(`.btn:focus` / `&:focus`):接焦点链,与 `onfocus`/`onblur`
  合成一次设入;写了 `:focus` 的元素自动可获焦。
- **滚动条 thumb 拖拽**(调研 22 S4):命中带容差、记住抓点、按比例反算偏移。

- **多行 `<textarea rows="N">`**:与 `<input>` 共用编辑内核与全部属性;
  Enter 换行、粘贴保留换行、按内容宽折行、↑/↓ 按视觉行移动。

- **`#[derive(Store)]`(sv-macro)**:结构体 → 字段级信号 store
  (ADR-1 里 Proxy 深层响应的替代品);改一个字段不再叫醒只读别的字段的 effect。

- **无障碍增量推送(调研 24 P6)**:语义树只推内容变动的节点,不再每次全量。

- **R3 弹层体系**:离散层(Base→Popup→Tooltip)+ `overlay_block` 原语 +
  `.svelte` 的 `<overlay>` 内建元素;锚定四侧 + 越界翻转、关闭策略三值 + Esc LIFO、
  模态区间阻断与焦点陷阱、tooltip 悬停延时、Popup 内方向键导航。
- **R3 无障碍**:AccessKit 接入(`build_tree_update` 纯函数树映射 +
  accesskit_winit 懒激活适配器 + 动作回派)。
- **R3 文本栈**:Parley 0.11 接管 shaping/折行/光标几何,fontique 系统字体
  发现与 script fallback(CJK/Latin 混排不再出方框)。
- **文本输入编辑手势**:词跳与删词(Ctrl/⌥+←/→、Ctrl+Backspace/Delete)、
  拖拽选择、双击选词、三击全选、撤销重做(Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z)。
- **性能基准 CI 化**:membench 两场景(3k 全量 / 100k 虚拟化)p99 帧预算护栏。
- **发布工程**:`ShellError` 类型化错误、cargo-deny 依赖审计、MSRV 1.88 构建道、
  clippy `-D warnings` 阻塞门禁、发布演练(依赖序 `cargo package`)。

### 修复

- **原生集成合入后的 CI 门禁五道红(2026-07-26)**:① sv-arco/sv-compiler
  十余文件欠 rustfmt 账,补平;② `examples/window-ctl` 漏 `license.workspace`,
  cargo-deny 按 unlicensed 拦下;③ GTK3 绑定家族(gdk/atk/gtk/-sys/gtk3-macros
  + 构建期 proc-macro-error)的 unmaintained 通告在 deny.toml 登记放行——
  **不是漏洞**,tauri 生态(muda/tray-icon/rfd)整体钉在 GTK3,复查期 2026-10-25;
  ④ ubuntu-24.04 runner 镜像**不再预装 libgtk-3-dev**,msrv/docs/lint 三道
  `--all-features` 与 features 原生道全数在 glib-sys 构建期红掉——四道补装
  gtk/xdo/appindicator 的 -dev 包(features 道按矩阵行条件装,另两行不多花 apt);
  ⑤ features 道的 rust-cache key 直接用特性串,而 actions/cache 的 key **不准
  含逗号**,`lottie,pag` 与原生道的缓存自始静默失效——矩阵改 flags/key 双字段。
  另:muda 的 NSMenu 主线程断言使 `build_menu_tolerates_bad_accelerator` 在
  macOS 测试线程必炸,且崩溃会串进 app::tests 崩溃钩子测试的目录连坐一片,
  该测试 cfg 掉 macOS(运行期构建菜单都在主线程,生产路径不受影响)。
- **`disabled` 交互门的焦点面两处漏**(2026-07-25 逐行复核查获):① Tab 环
  (`focus_next`/`focus_prev`)会落在禁用节点上——内部 `focusables()` 遍历读的
  是裸 `focusable` 字段,没过公开 getter 的禁用门;② 获焦期间被禁用不清焦点,
  焦点环留在禁用控件上、IME 会话不关、键盘事件继续派发(可向禁用输入框打字)。
  现 Tab 环过滤禁用节点、禁用即自动 `blur()`(失焦回调照发),并对齐浏览器语义:
  `focus(禁用节点)` 为 no-op。守卫:
  `disabled_focus_surface_tab_skip_blur_and_focus_noop`(sv-ui)。
- **条件类上的 `:active`/`:focus` 被 codegen 静默丢弃**(sv-arco A1 对抗评审
  查获):`class:x={cond}` 形态的伪类变体里,此前只有 `:hover` 被收集,
  `:active`/`:focus` 整块无声丢——用条件类承载全部变体态的组件(如 arco
  Button/Link)按压/聚焦态从不生效,且无编译错误无警告。修法:codegen 加
  `active_conds`/`focus_conds` 与 `hover_conds` 对称收集,在 active/focus
  block 里加条件门控臂。静态类路径本就正确不受影响;`.svelte` golden 逐字节
  不变(无 fixture 组合条件类与这两个伪类)。契约测试
  `conditional_class_active_and_focus_variants_emit`(产物字符串 + 变异探针)
  守着。
- **弹层不进语义树**:弹层是游离子树(不挂任何父),此前对屏幕阅读器**整个
  不存在** —— 对话框/菜单读不出来。现在接到 root 的 children 名下。

### 变更

- **`Doc::bump` 现在必传变更分级参数(API breaking)**:签名从 `bump()` 改为
  `bump(item: dirty::DirtyItem)`,漏定级是编译错误。迁移:调用点按语义选
  `Paint`(仅重绘)/ `Position`(重走坐标)/ `Structure` 等分级;绑定原语的
  改写产物已随之更新。这是"没有分级就没有增量布局"的地基,故列为破坏性变更。

- **keyed `{#each}` 行内容原地更新(ADR-7)**:行改持 `Signal<T>`,同 key 换内容
  不再显示旧数据(顺带修掉"列表一变就把所有行作用域悄悄销毁"的 bug);顺序未变
  时零树改动。迁移:项类型需 `Clone + PartialEq`;keyed 绑定名须为单个标识符
  (解构改用 `{@const}`);`sv_ui::each_block_keyed` 的 row 回调签名改为
  `Fn(&Doc, ViewId, Signal<T>)`。
- 新增 `sv_reactive::with_owner`:在指定作用域下建节点(effect 内建"活过重跑"的
  子作用域,同时保住 context 沿 owner 链可达)。

- **双前端共享 codegen 内核(ADR-2 无悔三步 ①)**:新增 `sv_compiler::emit`
  作为两个前端对 sv-ui 的唯一发射口;`sv-macro` 现依赖 `sv-compiler`。
  对用户无行为变化(两条路线生成的代码形状不变)。

- **双前端内核合并完成(ADR-2 ①,2026-07-23)**:公共模板 IR 转正为
  `sv_compiler::template`(表达式载荷双态:`.svelte` 源码串+字节偏移 /
  `view!` 带真 span 的 token 直通),codegen 只剩一份(宏侧入口
  `sv_compiler::generate_template`),两个前端只剩各自 parser。
  **两条路线的表面语法与生成代码语义都不变**(`.svelte` 产物逐字节不变、
  `view!` 行为测试零改动);对库使用者的可见变化是 `sv_compiler` 新增
  pub 模块 `template` 与函数 `generate_template`。
  唯一的宏表面收紧:`placeholder`/`bind_value`/`on_input`/`on_submit`
  用在 `<input>` 以外的标签上,从"编译通过、运行时静默无效"改为**解析期
  编译错误**(指到属性名;对齐 `.svelte` 前端的标签守卫)。迁移:删掉
  这些本来就无效的属性即可。

- **标识符改名(ADR-10 收尾,API breaking)**:`sv_compiler::compile_sv` /
  `compile_sv_with` / `compile_sv_mapped` → **`compile` / `compile_with` /
  `compile_mapped`**(`.sv` 后缀已废,名字随之;伞 crate 路径
  `svelte_rs::compiler::*` 同步变化)。迁移:改函数名即可,签名不变。
  二进制 `sv-check` → **`cargo-sv` + `check` 子命令**(即 `cargo sv check`;
  避开与 Linux runit `/usr/bin/sv` 的撞名):
  `cargo run -q -p sv-compiler --bin cargo-sv -- check [cargo check 参数]`;
  诊断尾注 `[sv-check: …]` → `[sv check: …]`,LSP/problemMatcher 的
  diagnostic source 同步为 `sv check`。`.svmap` 磁盘格式与 `__sv_*`
  内部占位符不变。

- **帧调度(ADR-6,语义 breaking)**:开窗应用的 signal 写入不再当场跑 effect,
  改为攒到帧边界由渲染壳统一冲刷(一次事件连写 N 次 = 一帧一轮)。迁移:
  需要立刻看到结果的地方调 `sv_reactive::tick()`。离屏渲染与测试路径不受影响。

- `sv_shell::caret_x` / `caret_index_at` 迁至 `text` 模块并改签名:不再收
  `&FontRef` 参数(几何由 Parley 提供)。迁移:去掉第一个参数即可。
- `sv_shell::run_app` 的错误路径改为返回 [`ShellError`],窗口/呈现层不再 panic;
  帧内 present/resize 失败降级为丢帧。
- 长文本溢出时输入框的点击定位改为与绘制同源(此前忽略横向滚移,点击会偏)。

- **动画依赖 feature 化(sv-shell,API breaking + 首发前置,2026-07-24)**:
  `sv-lottie`(Lottie 矢量)与 `sv-pag`+`image-webp`(PAG 位图序列)从硬依赖
  改为**可选**,分别置于 feature `lottie`、`pag` 之后,**默认关**。动机:velato
  系依赖重且有导入期 panic 面,多数应用不播矢量/PAG 动画,不该被强塞进默认
  依赖树;顺带解开"六 crate 首发清单与 sv-shell 硬依赖矛盾"的死结
  (optional 依赖仍须发布,故首发清单据实改为 8 crate,但默认构建不拉它们)。
  受影响的 API:`register_vector`/`unregister_vector`/`Lottie`/`LottieError`
  归 `lottie`;`register_pag`/`register_pag_webp`/`BitmapSequence`/`DecodedImage`/
  `PagFile` 归 `pag`。迁移:用到矢量/PAG 动画的应用在依赖里加
  `features = ["lottie"]` / `["pag"]`。位图帧路径(`register_frames`/`frame` /
  `AnimSource::Frames`)与 VAP 不受影响(vap-gift 示例走 `register_frames`,无需 feature)。

### 移除

- **遗留 `on:click` 事件指令(语法 breaking,2026-07-23)**:`.svelte` 事件
  只保 Svelte 5 属性形态。迁移:`on:click={h}` → `onclick={h}`(机械替换);
  写任何 `on:*` 都会得到指路属性形态的编译错误。`view!` 宏的
  `on_click(闭包)` 方法形态不受影响(本就不是 `on:` 指令)。

- `sv_shell::ui_font_handle` 与内置字体探测(`font.rs`):字体一律经 fontique
  发现。`FontHandle` 现由 `sv_shell::text` 导出,保留键 0 的语义随之消失。

<!-- 首个公开版本发布后,这里开始出现 [0.1.0] - YYYY-MM-DD 等条目 -->

---

**EN** — This project keeps a Chinese-first changelog; entries follow
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). During 0.x, **a minor
bump means breaking changes** and a patch bump is backwards compatible; every
breaking change documents its migration path above.
