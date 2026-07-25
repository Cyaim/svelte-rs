# 30 · Electron 对标与 arco 组件库完成实录(仓库实证)

> 2026-07-25。方法:**仓库实证复盘**——本篇记录报告 29 发布后同日的两条
> 冲刺线(Electron 对标 #71–#81、D 轨道 arco #82–#91,共 21 个提交)的
> 落地内容、途中收获的框架级修复、以及沉淀的方法论。所有论断以提交号 +
> 测试名为据;数字均为 main 上可复验状态(659 测试、clippy 净)。
> 前情:报告 29(对标差距盘点)、调研 26(arco 波次计划)、调研 28
> (无组件库可用性实证)。

---

## TL;DR

1. **Electron 对标(#71–#81)**:报告 29 §3 两张优先级清单除外部前置项外
   **全部勾销**。新增:窗口属性面(`WindowOptions`/`WindowCtl`)、原生
   对话框/通知/外链(`native`,feature 门控)、菜单栏/托盘/原生右键
   (`menu`/`tray`)、全局快捷键(`hotkey`)、运行期动态开窗
   (`open_window`)、单实例 + 深链 + 崩溃落盘(`app`)、图片剪贴板、
   OS 文件拖入/系统主题/多显示器,以及模板事件 12→**17 个**
   (pointerdown/up、dblclick、auxclick、wheel 带消费语义)。
   余账仅剩**自动更新与代码签名**(需服务器/证书,外部前置)。
2. **arco 组件库(#82–#91)**:调研 26 计划面**清空**——A0 令牌 +
   A1–A6 共 **32 组件** + **A3 双翼**(box-shadow 双轨渲染、SVG 图标
   管线)+ `:disabled` 伪类 + Message 顶部锚。降级口径仅存字重
   (fontique,R3)与过渡动效(transition,C2)两项**既定框架路线项**。
3. **组件当磨刀石**:两条冲刺撞出并修复了 **6 处框架级缺陷**(§3)——
   组件库开发的最大副产品是把框架的"纸面能力"磨成"实证能力"。

---

## §1 Electron 对标落地表(#71–#81)

| 轮 | 提交 | 内容 | 关键设计 |
|---|---|---|---|
| 事件 #2 | #71 | `onpointerdown/up` 模板属性 | 与 `:active` 合成一次设入(`__ud/__uu` 范式);修 `:hover` 合成路径孪生 E0382 |
| 复核 | #72 | disabled 交互门焦点面两漏 | Tab 环裸字段/禁用不失焦——"getter 设门、内部读裸字段"方法论点 |
| R1 | #73 | 窗口属性面 + 文件拖入 + 主题 + 多显示器 | `window_of(doc)→WindowCtl` thread_local 注册表按 `Doc::key()` 挂靠;离屏恒 None 自然短路 |
| R2 | #74 | 对话框/通知/外链(`native`) | feature 门控(依赖卫生同 lottie/pag);失败 warn 不 panic;稳定门面不漏后端 crate |
| R3 | #75 | 菜单栏/托盘/原生右键(`menu`/`tray`) | muda 单通道按 **id 归属**路由;linux 结构性不支持 → 优雅降级 |
| R4 | #76 | 全局快捷键 + `open_window` | 动态开窗 = thread_local BuildFn 队列 + 无载荷 Wake(`!Send` 约束下的预记方案兑现) |
| R5/R6 | #77/#78 | dblclick/wheel(`->bool` 消费)/auxclick | 连击计数上提;wheel 返回 true = preventDefault 心智 |
| 复核 | #79 | 文档门禁三链接 + 菜单路由序 | **新模块本地过 rustdoc 门禁再提交** |
| R7–R9 | #80 | 单实例/深链/崩溃落盘(`app`)+ 图片剪贴板 | std-only TCP 会合 + 魔数握手;深链 = win 运行时 HKCU + 二启 argv 转发闭环 |
| 复核 | #81 | 二启 FIFO/主实例幂等/reg.exe 实证 | **验证行为要用与生产一致的调用语义**(PowerShell 直测会因自身空参丢弃说谎) |

## §2 arco 完成表(#82–#91)

| 轮 | 提交 | 内容 |
|---|---|---|
| A2 | #82 | 表单件 6:Checkbox/Radio/RadioGroup/Switch/Input/InputNumber(:focus 接线验收) |
| A4 | #83 | 容器件 10:Card/Grid(Row+Col)/List/Menu/Tabs/Progress/Pagination/Steps/Skeleton |
| A5 | #84 | 弹层件 6:Tooltip/Dropdown/Select/Modal/Message(+`show_message`)/Popconfirm |
| 复核 | #85 | 键盘可达五处(view→button)、**销毁焦点子树 panic**(→浏览器同款静默清焦)、toast 零残留 |
| A6 | #86 | 数据重件 3:Table/Tree/DatePicker(蔡勒历法纯算术) |
| A3-a | #87 | **box-shadow 双轨**:vello 原生 / CPU 解析式(SDF×高斯 CDF);脏矩形 3σ 出血;CSS 四段解析 |
| A3-b | #88 | **SVG 图标管线**:`parse_svg_path` 全集含**弧转贝塞尔**(SVG 1.1 F.6);`ElementKind::Icon`;八枚 arco 图标回填 Alert/Modal |
| 清账 | #89 | `:disabled` 伪类(镜像信号 `__dis`)+ `Anchor::WindowTop`(Message 顶锚) |
| 复核 | #91 | **path 解析 Z 死循环**(病态输入挂线程)+ 伪类头嵌套防线统一 |

组件取值纪律:npmmirror 拉上游 `token.less`(2.66.16 与令牌层同版本
pin,github raw 本网络不稳)→ vendored `assets/` + 逐行出处注释 →
离屏行为测试(真 Doc/真回调)→ gallery `--png` 视觉验收。

## §3 组件当磨刀石:撞出的框架级修复

组件库开发反向硬化框架——六处缺陷全部由具体组件的具体症状暴露:

1. **块容器不透明**(#82/#83):`{#each}`/if/key/await/mount 的中间容器
   恒竖排且 `.svelte` 够不着——RadioGroup 横排组竖排、`{@render}` 的
   key_block 容器把 Grid 列隔断。修:容器创建时**镜像父 flex 上下文**
   (direction/gap/align/justify/wrap),Row 情形 grow=1 填主轴。
2. **`flex_shrink` 缺省 0 vs CSS 的 1**(#86):内容超宽的容器压不回父
   约束 → wrap 父里的日历格永不折行。镜像容器补 shrink=1;该缺省分歧
   是长期隐患,记入记忆与文档。
3. **销毁焦点子树 panic**(#85):`Doc::remove` 向死作用域的 `__fc` 信号
   发失焦回调。修:对齐浏览器——移除聚焦元素**静默清焦不发 blur**。
   由"选项转 focusable"的键盘改造暴露,点选下拉即崩。
4. **合成闭包捕获份**(#71):`:active`/`:hover` 与用户回调合成路径各缺
   逐侧 `with_captured_plain`——金样 `syn::parse` 全绿、真编译 E0382。
   教训固化:codegen 改动必过 `multiclosure-check` 真编译。
5. **path 解析死循环**(#91):Z 隐式重复零消费 token。病态输入即挂,
   守卫四例钉住。
6. **`placeholder={表达式}`**(#82)与 **`:disabled` 伪类**(#89):组件
   透传 prop / 禁用视觉的真实需求把两个"v0 暂缺"提前变成能力。

## §4 方法论沉淀(复核轮的收获)

- **逐行复核有真产出**:五轮复核(#72/#79/#81/#85/#91)共查获 2 个
  panic 级、1 个 hang 级、多处泄漏/键盘可达缺陷——全部带"修前必红"的
  回归守卫落库。
- **验证语义一致性**:reg.exe 疑点用 PowerShell 直测得出"空参被吞"的
  假缺陷,换真 Rust `Command` 探针即证无恙——差点修坏正确代码。
- **缩略图会说谎**:gallery 下采样把 #165DFF 蓝渲成"红",全分辨率单渲
  探针证伪——视觉验收要在目标分辨率做。
- **门只装一半等于没装**:Tab 环读裸字段绕过 getter 的禁用门;伪类头
  嵌套守卫只装在 hover 上。加门时 grep 全部读取点。

## §5 余账(全部有明界)

- **Electron 面**:自动更新(要更新服务器)、代码签名(要证书)——
  外部决策项;平台残角(mac 右键 NSView、linux 菜单/托盘 gtk、原生模态
  子窗、HTML 剪贴板)与设备/设计前置(触屏、拖放协议)见 open-issues
  「Electron 对标遗留」。
- **arco 面**:字重(fontique 接线,R3)与过渡动效(transition,C2)
  ——既定框架路线项,不是组件库缺口;A6 之外的重件(Table 排序/筛选、
  Tree 递归、DatePicker 范围)按需另加,README 有承诺边界。

## 数据来源

- 提交:main `beab2a6`(#71)…`884f429`(#91);逐提交验收记录在各
  commit message。
- 状态表回填:docs/research/29(全表 ❌→✅ 带日期与代码位置)、
  docs/plans/open-issues.md、crates/sv-arco/README.md、docs/CSS-SUPPORT.md。
- 可复验:`cargo test`(659)、`cargo run -p arco-gallery -- --png …`
  (32 组件全景)、`cargo run -p window-ctl --features native`。
