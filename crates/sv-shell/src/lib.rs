//! # sv-shell
//!
//! 桌面渲染壳(原型):winit 窗口 + 纯 CPU 自绘(softbuffer + tiny-skia + swash)。
//!
//! 定位:先用最稳的 CPU 栈跑通「signal → 场景树 → 像素」闭环;
//! 后续按调研结论迁移到 wgpu/vello + parley,并把窗口层抽成窄 trait
//! (桌面 winit 实现 / 鸿蒙 XComponent 实现)。
//!
//! - [`run_app`]:开窗运行,树变更自动 request_redraw,点击自动派发。
//! - [`render_to_png`]:离屏渲染一帧存 PNG(CI / 可视化验证用,不需要窗口)。

mod a11y;
mod animation;
/// 应用级服务:单实例/深链协议/崩溃落盘(Electron `app` 模块对标)
pub mod app;
mod damage;
/// 全局快捷键(feature `global-hotkey`;Electron globalShortcut 对标)
#[cfg(feature = "global-hotkey")]
pub mod hotkey;
/// 原生菜单:窗口菜单栏 + 原生右键菜单(feature `menu`;Electron Menu 对标)
#[cfg(feature = "menu")]
pub mod menu;
/// 原生桌面集成门面(对话框/通知/外链;各自 feature,默认全关)
pub mod native;
mod paint;
mod render;
mod text;
/// 系统托盘(feature `tray`;Electron Tray 对标)
#[cfg(feature = "tray")]
pub mod tray;
#[cfg(feature = "backend-vello")]
mod vello_backend;
mod window;

pub use a11y::{A11yCache, build_tree_update, dispatch_action, incremental_tree_update};
// 窗口属性控制面(报告 29 §1.1;Electron BrowserWindow 对标):创建时
// WindowOptions,运行期 window_of(doc) → WindowCtl;OS 文件拖入 + 系统主题回调
pub use animation::{frame, frame_count, register_frames, unregister};
pub use app::{
    ensure_single_instance, install_panic_hook, set_as_default_protocol_client,
    set_on_second_instance,
};
pub use window::{
    ColorTheme, FileDropEvent, MonitorInfo, WindowCtl, WindowOptions, open_window,
    set_on_file_drop, set_on_theme_change, window_of,
};
// 矢量动画(Lottie):feature `lottie`。资产类型 + 注册 API 随之进出。
// 下游用 `Lottie::from_slice` 解析后交给 `register_vector`
#[cfg(feature = "lottie")]
pub use animation::{register_vector, unregister_vector};
#[cfg(feature = "lottie")]
pub use sv_lottie::{Error as LottieError, Lottie};
// PAG 位图序列:feature `pag`。下游用 `sv_pag::PagFile::parse` 拿 `BitmapSequence`,
// 配一个图片解码器交给 `register_pag`(差分帧重放成逐帧图)
#[cfg(feature = "pag")]
pub use animation::{register_pag, register_pag_webp};
#[cfg(feature = "pag")]
pub use sv_pag::{BitmapSequence, DecodedImage, PagFile};
// `mod paint` 是私有的,所以这里没列出的类型就是**公开但不可命名** ——
// 外部 crate 既写不出类型名也构造不出值。路径那五个类型漏了整整一轮:
// `Painter::fill_path` 明明是 pub trait 的 pub 方法,外面却根本调不动,
// 因为它的参数类型 `&[PathCmd]` 叫不出名字。`tests/public_api.rs` 现在守着这条
pub use damage::{Blit, DamagePlan, FrameSnapshot, PhysRect};
pub use paint::{
    GlyphKey, GlyphPos, LineCap, LineJoin, PaintCmd, Painter, PainterCaps, PathCmd, PathFill,
    PixelImage, RecordingPainter, StrokeStyle, TinySkiaPainter,
};
pub use render::{
    DamageCtx, DamageStats, Layout, OverlayRegion, Placed, Rect, RenderOutcome, ScrollArea,
    hit_click_target, ime_caret_rect, input_caret_at, input_caret_line_move, layout_full_cached,
    layout_full_cached_taking, layout_tree, layout_tree_full, overlay_click_gate, paint_scrollbars,
    paint_tree, render_frame, render_into, render_into_cached, route_wheel, route_wheel_with,
    scrollbar_drag_offset, scrollbar_grab, scrollbar_thumb,
};
pub use text::{
    FontHandle, caret_index_at, caret_index_at_point, caret_rect, caret_x, line_height,
    selection_rects, selection_rects_wrapped,
};
// ShellError 定义在下方(与窗口/呈现代码同处),此处不重复导出
#[cfg(feature = "backend-vello")]
pub use vello_backend::{VelloPainter, VelloWin, render_frame_vello};

use std::num::NonZeroU32;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use sv_reactive::{RootHandle, create_root};
use sv_ui::{Doc, ViewId};

/// 渲染后端(ADR-3b:多后端;默认 CPU,vello 走 feature + 运行时探测)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    Cpu,
    #[cfg(feature = "backend-vello")]
    Vello,
}

/// 选择逻辑:SV_RENDERER=cpu|vello 显式覆盖 → feature 开启时探测 adapter
/// (拿不到静默回退 Cpu)→ 默认 Cpu
fn select_backend() -> Backend {
    match std::env::var("SV_RENDERER").ok().as_deref() {
        Some("cpu") => Backend::Cpu,
        Some("vello") => vello_or_fallback(true),
        _ => vello_or_fallback(false),
    }
}

#[cfg(feature = "backend-vello")]
fn vello_or_fallback(explicit: bool) -> Backend {
    // 显式指定不预探测:开窗时建 surface 失败会再回退一次
    if explicit || vello_backend::probe_adapter() {
        Backend::Vello
    } else {
        log::warn!("sv-shell: 未探测到可用 GPU adapter,回退 CPU 渲染后端");
        Backend::Cpu
    }
}

#[cfg(not(feature = "backend-vello"))]
fn vello_or_fallback(explicit: bool) -> Backend {
    if explicit {
        log::warn!("sv-shell: SV_RENDERER=vello 需要 backend-vello feature,回退 CPU 渲染后端");
    }
    Backend::Cpu
}

// ---------------------------------------------------------------------------
// 错误类型(R4 去 panic 审计,调研 25 §3.4)
//
// 纪律:**窗口/呈现层的失败一律类型化**,事件循环里不 expect 崩——用户 App
// 不该因为一次 present 失败整个进程消失。分两级:
// - 致命(建窗/建 surface/事件循环):`ShellError` 冒泡出 `run_app`;
// - 帧内(resize/取缓冲/present):记一次日志 + 丢该帧,下一帧重试。
// 保留的 panic 只剩"自证不变量"(taffy 自建树取回、字体注册表键),它们
// 不依赖外部环境,崩了是本仓库的 bug 而非运行时状况——`shell_panics_are_
// invariants_only` 测试守住这条线。sv-reactive 里 derived 写保护的 panic 是
// 语义设计(对齐 Svelte state_unsafe_mutation),不在本次范围。
// ---------------------------------------------------------------------------

/// 渲染壳致命错误(能起来就不该发生,起不来必须让调用方知道)
#[derive(Debug)]
pub enum ShellError {
    /// 事件循环创建/运行失败(winit)
    EventLoop(String),
    /// 窗口创建失败
    Window(String),
    /// 绘图上下文 / surface 创建失败(softbuffer)
    Surface(String),
}

impl std::fmt::Display for ShellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EventLoop(e) => write!(f, "sv-shell: 事件循环失败:{e}"),
            Self::Window(e) => write!(f, "sv-shell: 创建窗口失败:{e}"),
            Self::Surface(e) => write!(f, "sv-shell: 创建绘图 surface 失败:{e}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// 窗口呈现器:CPU(softbuffer)或 GPU(vello/wgpu)
enum Presenter {
    Cpu {
        surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
        _context: softbuffer::Context<Arc<Window>>,
    },
    /// **装箱**:`VelloWin` 里挂着 wgpu 的 device/queue/surface/renderer,
    /// 比 CPU 那支大一个数量级,不装箱会让每个 `Presenter` 都按 GPU 的尺寸
    /// 占位(clippy `large_enum_variant`)。每窗口只有一个 Presenter,
    /// 这次分配一辈子就一次
    #[cfg(feature = "backend-vello")]
    Vello(Box<vello_backend::VelloWin>),
}

fn cpu_presenter(window: &Arc<Window>) -> Result<Presenter, ShellError> {
    let context = softbuffer::Context::new(window.clone())
        .map_err(|e| ShellError::Surface(format!("上下文:{e}")))?;
    let surface = softbuffer::Surface::new(&context, window.clone())
        .map_err(|e| ShellError::Surface(e.to_string()))?;
    Ok(Presenter::Cpu {
        surface,
        _context: context,
    })
}

/// 事件循环用户事件:后台任务唤醒 + AccessKit 事件(调研 24 §4.2)+ 全窗重绘。
///
/// `RedrawAll` 是多窗体的 frame_scheduler 出口:响应式冲刷不知道"哪个窗脏"
/// (effect 可改任意 Doc),故广播——保守地请求所有窗重绘,各窗 `last_frame_key`
/// 静止帧短路吸收开销(没变的窗当帧直接跳过绘制)。`Access` 自带 window_id,精确路由。
///
/// (注:携带 `BuildFn` 的"运行期开新窗"不能走 proxy —— `BuildFn` 是 `!Send`
/// (Doc 句柄 `!Send`),proxy 要求 `Send`。故首发的多窗经 `run_multi` 启动即建,
/// 运行期开窗留作后续〔thread_local BuildFn 队列 + 无载荷唤醒〕。)
enum UserEvent {
    Wake,
    Access(accesskit_winit::Event),
    RedrawAll,
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(e: accesskit_winit::Event) -> Self {
        UserEvent::Access(e)
    }
}

/// 首次 resumed 时跑一次的建树闭包(此后一切更新由 signal 驱动)
type BuildFn = Box<dyn FnOnce(&Doc, ViewId)>;

/// **一个窗口的全部状态**(多窗体:App 持有 `HashMap<WindowId, Pane>`,每窗一份)。
///
/// 由旧 `WinState`(window/presenter/access)+ 旧 `App` 的**每窗字段**合并而来:
/// UI 树(doc/_scope)、布局缓存(layout)、指针/焦点/拖选/连击/修饰键交互态、
/// IME、光标闪烁、静止帧键、framebuffer、脏矩形、a11y 缓存、丢帧/FPS 计数。
/// **响应式运行时是线程内共享的**——多个 Pane 的 Doc 各订阅同一批 signal,写一次
/// 全部窗精准更新(见 `shared_signal_drives_multiple_docs` 测试),Pane 之间零同步代码。
struct Pane {
    window: Arc<Window>,
    presenter: Presenter,
    /// AccessKit 平台适配器(懒激活:AT 首次请求前零成本,egui PR#2294 形态)
    access: accesskit_winit::Adapter,
    doc: Doc,
    _scope: Option<RootHandle>,
    layout: std::rc::Rc<Layout>,
    cursor: (f64, f64),
    hovered: Option<ViewId>,
    pressed: Option<ViewId>,
    /// 文本拖选中的输入框(按下时记,松开清;Placed 是 Copy 快照)
    drag_input: Option<(ViewId, Placed)>,
    /// 滚动条拖动中的容器 + 按下时指针在 thumb 内的偏移(S4)。
    /// 桌面没有显式指针捕获:按住期间一直跟指针,松开即止 —— 与拖出控件
    /// 外仍继续滚的原生行为一致
    drag_scroll: Option<(ViewId, f32)>,
    /// 连击串:(上次按下时刻, 物理坐标, 第几击)——双击选词/三击全选。
    /// winit 不给点击计数,阈值自持:500ms + 4 物理 px(平台惯例中值)
    last_click: Option<(std::time::Instant, (f64, f64), u32)>,
    /// 当前修饰键状态(winit 单独派发 ModifiersChanged,每窗自存)
    mods: ModifiersState,
    /// IME 会话开关镜像(焦点落在 accepts_text 节点时开;避免重复系统调用)
    ime_allowed: bool,
    /// 光标闪烁计时的**重置点**:每次编辑活动(打字/移光标/点击)刷新它,让光标
    /// 活动后先"亮"再开始闪(浏览器/系统输入框同款手感)
    caret_blink_reset: std::time::Instant,
    /// 上一帧的 (版本, 宽, 高, scale位, 光标闪烁相):静止帧跳过重绘制。
    /// **闪烁相**只在有文本框获焦时进 key(否则每 530ms 白翻一次 key 触发重绘)
    last_frame_key: Option<(u64, u32, u32, u32, bool)>,
    /// 常驻 framebuffer(CPU 后端):每帧复用,省掉每帧 W×H×4 的分配/释放
    /// (脏矩形地基;尺寸变了才重分配)
    frame_buf: Option<tiny_skia::Pixmap>,
    /// 脏矩形 + scroll-blit 的常驻状态(上一帧快照 / scratch / 待并脏日志)
    damage: render::DamageCtx,
    /// 累计丢帧次数(present/resize 失败;仅用于限流日志)
    frame_drops: u32,
    /// 语义树增量推送的记忆(上次交给平台的节点内容)
    a11y: a11y::A11yCache,
    fps_frames: u32,
    fps_t0: std::time::Instant,
}

/// **事件循环级状态**(全应用一份),持有各窗 `Pane`。
struct App {
    backend: Backend,
    /// 未建的窗口(创建时属性 + 建树闭包):`resumed` 首次触发时逐个兑现成
    /// `Pane`。`run_app` 放一个,`run_multi`/`run_multi_with` 放 N 个。
    pending: Vec<(window::WindowOptions, BuildFn)>,
    windows: std::collections::HashMap<WindowId, Pane>,
    /// 全局单例(frame_scheduler/waker/clipboard)是否已装(建首个窗时装一次)
    globals_wired: bool,
    /// 动画/后台任务时钟原点(全窗共享一个时钟)
    epoch: std::time::Instant,
    /// SV_SHOW_FPS=1:连续重绘 + 每 30 帧打印帧率(基准/诊断用)
    show_fps: bool,
    proxy: winit::event_loop::EventLoopProxy<UserEvent>,
    /// 致命错误:记下并退事件循环,由 [`run_app`] 返给调用方
    fatal: Option<ShellError>,
}

impl App {
    /// 起不来时的体面退出:错误留给 run_app,事件循环立刻收摊
    fn abort(&mut self, event_loop: &ActiveEventLoop, e: ShellError) {
        log::error!("{e}");
        self.fatal = Some(e);
        event_loop.exit();
    }
}

impl Pane {
    /// 一个窗口的一帧。`epoch`/`show_fps` 是事件循环级的(全窗共享),其余全是本窗
    /// 状态。帧前的 `tasks::pump`/`anim::pump`/`reactive::tick` 是**幂等**的(第二次
    /// 调用无新任务/同 now_ms/无脏 → no-op),故多窗各自 paint 时重复调用无害,
    /// 单窗行为与拆分前逐字不变。
    fn paint(&mut self, epoch: std::time::Instant, show_fps: bool) {
        // 帧前流水线(ADR-6):后台任务完成值 → 动画推进 → **响应式统一冲刷**
        // → 布局 → 绘制。上面两步都会写 signal,所以 tick 必须排在它们之后;
        // 冲刷完成前不读版本号,否则会拿到上一帧的 key 而跳过本帧
        sv_ui::tasks::pump();
        let now_ms = epoch.elapsed().as_secs_f64() * 1000.0;
        let animating = sv_ui::anim::pump(now_ms);
        sv_reactive::tick();
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let scale = self.window.scale_factor() as f32;
        // 静止帧短路:版本/尺寸/缩放全没变 → 不重绘制(呈现内容仍在 surface 上)。
        // 细粒度更新模型下"静止"是常态,这一步把静止功耗归零
        // 光标闪烁相:有文本框获焦(ime_allowed 恰是这个)时按 530ms 周期明灭;
        // 无焦点时恒"亮"(不进 key、不额外重绘)。灭相时不画光标(见 render.rs)。
        const CARET_BLINK_MS: u128 = 530;
        let caret_phase = if self.ime_allowed {
            (self.caret_blink_reset.elapsed().as_millis() / CARET_BLINK_MS).is_multiple_of(2)
        } else {
            true
        };
        render::set_caret_visible(caret_phase);
        let frame_key = (
            self.doc.version(),
            size.width,
            size.height,
            scale.to_bits(),
            caret_phase,
        );
        let unchanged = self.last_frame_key == Some(frame_key);
        if unchanged && !animating && !show_fps {
            return;
        }
        // 闪烁相翻转帧的损伤只有光标那一块 —— 在覆盖 key 之前捕获
        let caret_flip = self.last_frame_key.is_some_and(|k| k.4 != caret_phase);
        self.last_frame_key = Some(frame_key);
        // 平滑滚动/滚轮的物理像素网格步长跟着 scale 走(供 anim::pump 与
        // route_wheel 吸附;离屏路径从不设置,行为不变)
        sv_ui::anim::set_scroll_quantum(1.0 / scale);
        match &mut self.presenter {
            Presenter::Cpu { surface, .. } => {
                // 复用常驻 framebuffer(脏矩形地基):尺寸没变就重画进旧缓冲,省掉每帧
                // 一次 W×H×4 的分配/释放(60fps 滚动时的真实 churn);尺寸变了才重分配。
                let need_new = self
                    .frame_buf
                    .as_ref()
                    .is_none_or(|p| p.width() != size.width || p.height() != size.height);
                if need_new {
                    self.frame_buf = tiny_skia::Pixmap::new(size.width.max(1), size.height.max(1));
                    // 新缓冲零填充,上一帧像素没了 —— blit 快照必须一起作废
                    self.damage.invalidate();
                }
                let Some(pixmap) = self.frame_buf.as_mut() else {
                    // 分配失败:丢帧,清帧键让下一帧重试(与 present 失败同款降级)
                    log::warn!(
                        "sv-shell: {}×{} framebuffer 分配失败,丢帧",
                        size.width,
                        size.height
                    );
                    self.last_frame_key = None;
                    return;
                };
                let (layout, outcome) = render::render_into_cached(
                    &self.doc,
                    pixmap,
                    scale,
                    &mut self.damage,
                    caret_flip,
                );
                self.layout = layout;
                if outcome == render::RenderOutcome::Skip {
                    // 一个像素都没变:framebuffer 与 surface 上的内容一致,
                    // 连 present 都省(surface 还显示着同样的帧)
                } else {
                    let (Some(w), Some(h)) =
                        (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                    else {
                        return;
                    };
                    // 帧内失败一律降级为丢帧:窗口最小化/GPU 复位/合成器重启时
                    // 这些调用会短暂失败,崩进程是最坏的处理方式
                    let frame = surface
                        .resize(w, h)
                        .and_then(|()| surface.buffer_mut())
                        .and_then(|mut buffer| {
                            for (dst, src) in buffer.iter_mut().zip(pixmap.pixels()) {
                                let c = src.demultiply();
                                *dst = ((c.red() as u32) << 16)
                                    | ((c.green() as u32) << 8)
                                    | (c.blue() as u32);
                            }
                            buffer.present()
                        });
                    if let Err(e) = frame {
                        // 前三次与之后每 600 次各记一条:偶发不刷屏,持续故障看得见
                        self.frame_drops += 1;
                        // 早先这里写的是 `%`,注释理由是"`is_multiple_of` 1.87 才稳定、
                        // MSRV 是 1.85"。**那条注释后来过期了**:MSRV 已由 let-chains
                        // 定在 1.88(见 Cargo.toml),1.87 的 std API 反而可用了
                        if self.frame_drops <= 3 || self.frame_drops.is_multiple_of(600) {
                            log::warn!("sv-shell: 丢帧({e});累计 {} 次", self.frame_drops);
                        }
                        // 本帧作废:清帧键让下一帧重画(否则静止短路会永久跳过)。
                        // framebuffer 里的像素其实还好,但 surface 没拿到 ——
                        // 一并作废快照,强制下一帧整帧重画 + 重新 present,
                        // 否则"无损伤 → Skip → 不 present"会让窗口停在旧帧
                        self.damage.invalidate();
                        self.last_frame_key = None;
                        self.window.request_redraw();
                        return;
                    }
                }
            }
            #[cfg(feature = "backend-vello")]
            Presenter::Vello(vw) => {
                vw.resize(size.width, size.height);
                // 静止帧(FPS 模式下仍在跑):跳过场景重编码,只重呈现
                let (layout, presented) = vw.render_cached(&self.doc, scale, unchanged);
                self.layout = layout;
                if !presented {
                    // surface 过期/被遮挡等:下一帧重试(与 vello 官方示例一致)
                    self.window.request_redraw();
                }
            }
        }
        // IME 候选窗跟随光标(调研 21:cursor_area 上报是候选窗定位的全部机制;
        // 光标一动 bump → 重绘 → 重报,与版本键控布局缓存天然一致)
        if self.ime_allowed
            && let Some((cx, cy, cw, ch)) = ime_caret_rect(&self.doc, &self.layout.placed, scale)
        {
            self.window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(cx as f64, cy as f64),
                winit::dpi::PhysicalSize::new(cw as f64, ch as f64),
            );
        }
        // 帧率计数(SV_SHOW_FPS=1):连续重绘,每 30 帧打印一次
        if show_fps {
            self.fps_frames += 1;
            if self.fps_frames >= 30 {
                let dt = self.fps_t0.elapsed().as_secs_f64();
                println!("FPS {:.0}", self.fps_frames as f64 / dt);
                self.fps_frames = 0;
                self.fps_t0 = std::time::Instant::now();
            }
            self.window.request_redraw();
        }
        if animating {
            self.window.request_redraw();
        }
        // 语义树跟随版本节拍(静止帧短路已在上方 return;懒激活未开时零成本)
        self.push_access_tree();
    }

    /// 语义树推送(调研 24 §4.2 + P6):按版本节拍触发,**只推变动节点**。
    /// 懒激活未开时 `update_if_active` 里的闭包根本不跑 —— 零成本
    fn push_access_tree(&mut self) {
        let scale = self.window.scale_factor() as f32;
        let doc = self.doc.clone();
        let placed = &self.layout.placed;
        let cache = &mut self.a11y;
        self.access
            .update_if_active(|| a11y::incremental_tree_update(cache, &doc, placed, scale));
    }

    /// 多行输入的 ↑/↓:按视觉行移动光标(Shift 扩选)。
    /// 归渲染壳是因为"上一行的同一 x"只有排版知道;单行输入不消费,
    /// 方向键照旧留给导航段
    fn route_line_move(&mut self, e: &sv_ui::KeyEvent) -> bool {
        let down = match e.key {
            sv_ui::Key::ArrowDown => true,
            sv_ui::Key::ArrowUp => false,
            _ => return false,
        };
        let Some(id) = self.doc.focused() else {
            return false;
        };
        let Some(p) = self.layout.placed.iter().find(|p| p.id == id).copied() else {
            return false;
        };
        match input_caret_line_move(&self.doc, &p, down) {
            Some(byte) => {
                self.doc.set_caret(id, byte, e.mods.shift);
                true
            }
            None => false,
        }
    }

    /// 本次按下是第几击(1/2/3 循环)。窗口 500ms、位移 4 物理 px 内算连击
    fn click_streak(&mut self) -> u32 {
        const WINDOW_MS: u128 = 500;
        const SLOP: f64 = 4.0;
        let now = std::time::Instant::now();
        let n = match self.last_click {
            Some((t, (cx, cy), n))
                if now.duration_since(t).as_millis() < WINDOW_MS
                    && (cx - self.cursor.0).abs() <= SLOP
                    && (cy - self.cursor.1).abs() <= SLOP =>
            {
                if n >= 3 {
                    1
                } else {
                    n + 1
                }
            }
            _ => 1,
        };
        self.last_click = Some((now, self.cursor, n));
        n
    }

    /// 悬停派发:命中最上层带 enter/leave 回调的节点,变化时先 leave 后 enter
    fn update_hover(&mut self) {
        let scale = self.window.scale_factor();
        let (lx, ly) = (
            (self.cursor.0 / scale) as f32,
            (self.cursor.1 / scale) as f32,
        );
        let target = self
            .layout
            .placed
            .iter()
            .enumerate()
            .rev()
            .find(|(i, p)| {
                self.layout.hit_allowed(*i)
                    && p.hit(lx, ly)
                    && (self.doc.pointer_enter_handler(p.id).is_some()
                        || self.doc.pointer_leave_handler(p.id).is_some())
            })
            .map(|(_, p)| p.id);
        if target != self.hovered {
            if let Some(old) = self.hovered
                && let Some(h) = self.doc.pointer_leave_handler(old)
            {
                h();
            }
            if let Some(new) = target
                && let Some(h) = self.doc.pointer_enter_handler(new)
            {
                h();
            }
            self.hovered = target;
        }
        // cursor 属性:最上层设了 cursor 的节点决定光标
        let icon = self
            .layout
            .placed
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, p)| {
                if !self.layout.hit_allowed(i) || !p.hit(lx, ly) {
                    return None;
                }
                self.doc
                    .read(|inner| inner.nodes.get(p.id).and_then(|n| n.style.cursor))
            })
            .map(|c| match c {
                sv_ui::Cursor::Pointer => winit::window::CursorIcon::Pointer,
                sv_ui::Cursor::Text => winit::window::CursorIcon::Text,
                sv_ui::Cursor::Grab => winit::window::CursorIcon::Grab,
                sv_ui::Cursor::NotAllowed => winit::window::CursorIcon::NotAllowed,
                sv_ui::Cursor::Default => winit::window::CursorIcon::Default,
            })
            .unwrap_or(winit::window::CursorIcon::Default);
        self.window.set_cursor(winit::window::Cursor::Icon(icon));
    }

    /// 焦点 ↔ IME 会话同步:焦点在 accepts_text 节点上才开 IME
    /// (Masonry `accepts_text_input` 语义;开关有系统成本,镜像位去重)
    fn sync_ime(&mut self) {
        let want = self.doc.focused().is_some_and(|id| {
            self.doc
                .read(|inner| inner.nodes.get(id).is_some_and(|n| n.accepts_text))
        });
        if want != self.ime_allowed {
            self.window.set_ime_allowed(want);
            self.ime_allowed = want;
        }
    }

    fn click(&mut self) {
        let scale = self.window.scale_factor();
        let (lx, ly) = (
            (self.cursor.0 / scale) as f32,
            (self.cursor.1 / scale) as f32,
        );
        if let Some(id) = self.layout.hit_click(&self.doc, lx, ly)
            && let Some(handler) = self.doc.click_handler(id)
        {
            // 回调里写 signal → effect 改树 → on_mutate → request_redraw
            handler();
        }
    }
}

/// arboard 剪贴板(懒建:首次用到才建实例;失败静默降级为无剪贴板)
#[derive(Default)]
struct ShellClipboard(Option<arboard::Clipboard>);

impl ShellClipboard {
    fn ensure(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }
}

impl sv_ui::Clipboard for ShellClipboard {
    fn get_text(&mut self) -> Option<String> {
        self.ensure()?.get_text().ok()
    }
    fn set_text(&mut self, text: &str) {
        if let Some(c) = self.ensure() {
            let _ = c.set_text(text.to_string());
        }
    }
}

/// 读系统剪贴板文本(业务按钮用;run_app 外调用需先 `sv_ui::set_clipboard`)
pub fn clipboard_text() -> Option<String> {
    sv_ui::clipboard_get()
}

/// 写系统剪贴板文本
pub fn set_clipboard_text(text: &str) {
    sv_ui::clipboard_set(text);
}

/// winit 键盘事件 → sv-ui 自有 [`sv_ui::KeyEvent`](ADR-4:事件类型归 sv-ui,
/// 鸿蒙 XComponent 端喂同一类型)。v0 裁剪面 ~20 具名键 + `Char` 兜底,
/// 漏配键返回 None 静默丢弃
fn map_key(
    logical: &WinitKey,
    text: Option<&str>,
    repeat: bool,
    mods: ModifiersState,
) -> Option<sv_ui::KeyEvent> {
    use sv_ui::Key;
    let key = match logical {
        WinitKey::Named(n) => match n {
            NamedKey::Enter => Key::Enter,
            NamedKey::Tab => Key::Tab,
            NamedKey::Escape => Key::Escape,
            NamedKey::Backspace => Key::Backspace,
            NamedKey::Delete => Key::Delete,
            NamedKey::Space => Key::Space,
            NamedKey::ArrowUp => Key::ArrowUp,
            NamedKey::ArrowDown => Key::ArrowDown,
            NamedKey::ArrowLeft => Key::ArrowLeft,
            NamedKey::ArrowRight => Key::ArrowRight,
            NamedKey::Home => Key::Home,
            NamedKey::End => Key::End,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::F1 => Key::F(1),
            NamedKey::F2 => Key::F(2),
            NamedKey::F3 => Key::F(3),
            NamedKey::F4 => Key::F(4),
            NamedKey::F5 => Key::F(5),
            NamedKey::F6 => Key::F(6),
            NamedKey::F7 => Key::F(7),
            NamedKey::F8 => Key::F(8),
            NamedKey::F9 => Key::F(9),
            NamedKey::F10 => Key::F(10),
            NamedKey::F11 => Key::F(11),
            NamedKey::F12 => Key::F(12),
            _ => return None,
        },
        WinitKey::Character(s) => {
            let mut chars = s.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None; // 多字符 IME 序列走 Ime 事件(R1 第 2 步)
            }
            Key::Char(c)
        }
        _ => return None,
    };
    let mods = sv_ui::Mods {
        ctrl: mods.control_key(),
        shift: mods.shift_key(),
        alt: mods.alt_key(),
        meta: mods.super_key(),
    };
    let mut e = sv_ui::KeyEvent::new(key, mods).with_repeat(repeat);
    if let Some(t) = text {
        e = e.with_text(t);
    }
    Some(e)
}

impl App {
    /// 建一个窗口的 [`Pane`]:窗口 + a11y adapter + presenter + 一棵新 Doc + 一个
    /// root(执行 `build`)。失败则 `abort`(记错误、退循环)并返回 None。
    /// **每窗一棵独立 Doc**;`build` 捕获的 signal 与别窗共享同一线程内运行时,
    /// 天然跨窗联动(见 `shared_signal_drives_multiple_docs`)。
    fn create_pane(
        &mut self,
        event_loop: &ActiveEventLoop,
        options: window::WindowOptions,
        build: BuildFn,
    ) -> Option<(WindowId, Pane)> {
        // AccessKit 要求:adapter 必须在窗口首次可见前创建 → to_attributes
        // 恒 visible:false 先隐身建窗,adapter 建好后再翻开
        let attrs = options.to_attributes();
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.abort(event_loop, ShellError::Window(e.to_string()));
                return None;
            }
        };
        let id = window.id();
        let access = accesskit_winit::Adapter::with_event_loop_proxy(
            event_loop,
            &window,
            self.proxy.clone(),
        );
        window.set_visible(true);
        let presenter = match self.backend {
            #[cfg(feature = "backend-vello")]
            Backend::Vello => {
                let size = window.inner_size();
                match vello_backend::VelloWin::new(window.clone(), size.width, size.height) {
                    Ok(vw) => Ok(Presenter::Vello(Box::new(vw))),
                    Err(e) => {
                        log::warn!("sv-shell: vello 初始化失败({e}),回退 CPU 渲染后端");
                        self.backend = Backend::Cpu;
                        cpu_presenter(&window)
                    }
                }
            }
            Backend::Cpu => cpu_presenter(&window),
        };
        let presenter = match presenter {
            Ok(p) => p,
            Err(e) => {
                self.abort(event_loop, e);
                return None;
            }
        };

        // 每窗一棵 Doc + 一个 root(建树期 effect 首跑同步执行,ADR-1)
        let doc = Doc::new();
        // 窗口控制注册表:**先登记再 build**——build 闭包里就能
        // `window_of(doc)` 拿控制柄(改标题/查显示器等)
        window::register_window(doc.key(), window.clone());
        let scope = {
            let d = doc.clone();
            let (_, scope) = create_root(move || build(&d, d.root()));
            scope
        };
        // 该 Doc 变了 → 精确重绘**本窗**(per-Doc,不牵连别窗)
        {
            let w = window.clone();
            doc.set_on_mutate(move || w.request_redraw());
        }

        Some((
            id,
            Pane {
                window,
                presenter,
                access,
                doc,
                _scope: Some(scope),
                layout: std::rc::Rc::new(Layout::default()),
                cursor: (0.0, 0.0),
                hovered: None,
                pressed: None,
                drag_input: None,
                drag_scroll: None,
                last_click: None,
                mods: ModifiersState::empty(),
                ime_allowed: false,
                caret_blink_reset: std::time::Instant::now(),
                last_frame_key: None,
                frame_buf: None,
                damage: {
                    let mut d = render::DamageCtx::new();
                    // 保险丝:SV_DAMAGE=0 恒走整帧(怀疑脏矩形画错时的一键排除法)
                    d.enabled = !std::env::var("SV_DAMAGE").is_ok_and(|v| v == "0");
                    d
                },
                frame_drops: 0,
                a11y: a11y::A11yCache::default(),
                fps_frames: 0,
                fps_t0: std::time::Instant::now(),
            },
        ))
    }

    /// 装一次全局单例(线程内共享:全窗一份)。frame_scheduler 广播 `RedrawAll`
    /// 而非绑单窗——响应式冲刷不知哪个窗脏(effect 可改任意 Doc),故保守全窗
    /// 请求重绘,各窗 `last_frame_key` 静止帧短路吸收开销。**先于任何 build 装好**
    /// (ADR-6:建树期写入也能攒到帧前统一冲刷)。
    fn wire_globals(&mut self) {
        if self.globals_wired {
            return;
        }
        self.globals_wired = true;
        // 运行期动态开窗 + 二启转发的催醒句柄
        window::set_open_waker(self.proxy.clone());
        app::set_wake_proxy(self.proxy.clone());
        {
            let proxy = self.proxy.clone();
            sv_reactive::set_frame_scheduler(move || {
                let _ = proxy.send_event(UserEvent::RedrawAll);
            });
        }
        {
            let proxy = self.proxy.clone();
            sv_ui::tasks::set_waker(move || {
                let _ = proxy.send_event(UserEvent::Wake);
            });
        }
    }

    /// 请求所有窗重绘(`RedrawAll`/`Wake` 的落地;静止窗当帧短路)
    fn redraw_all(&self) {
        for pane in self.windows.values() {
            pane.window.request_redraw();
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // 已建过就不再建(winit 可能多次 resumed;桌面首发单次即可)
        if !self.windows.is_empty() {
            return;
        }
        self.wire_globals();
        // 兑现 pending 里的每个窗口(run_app 放一个,run_multi 放 N 个)
        for (options, build) in std::mem::take(&mut self.pending) {
            match self.create_pane(event_loop, options, build) {
                Some((id, pane)) => {
                    self.windows.insert(id, pane);
                }
                None => return, // create_pane 内已 abort
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => {
                // 后台任务完成的唤醒:套用并请求全窗重绘(静止窗当帧短路)
                sv_ui::tasks::pump();
                self.redraw_all();
            }
            // 响应式冲刷广播:全窗请求重绘(见 wire_globals)
            UserEvent::RedrawAll => self.redraw_all(),
            UserEvent::Access(ev) => {
                // AccessKit 事件自带 window_id → 精确路由到对应窗
                let Some(pane) = self.windows.get_mut(&ev.window_id) else {
                    return;
                };
                match ev.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => {
                        // 懒激活:AT 首次请求时才建全量语义树
                        pane.push_access_tree();
                    }
                    accesskit_winit::WindowEvent::ActionRequested(req) => {
                        if req.target_tree == accesskit::TreeId::ROOT
                            && a11y::dispatch_action(&pane.doc, req.action, req.target_node)
                        {
                            // 树可能因动作变化(焦点/点击),下一帧节拍推送
                            pane.window.request_redraw();
                        }
                    }
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => {}
                }
            }
        }
    }

    /// 事件处理完、循环即将挂起时:光标闪烁的**功耗感知调度**。
    ///
    /// 只在有文本框获焦(`ime_allowed`)时安排一个到"下一次明灭翻转"的定时唤醒
    /// (约每 530ms 一次,不是 60fps 空转);翻转到了就请求一帧把光标明灭切过来。
    /// 无文本框获焦则恢复默认 `Wait`(零功耗静止,动画另靠 request_redraw 驱动)。
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        use winit::event_loop::ControlFlow;
        const CARET_BLINK_MS: u128 = 530;
        // 多窗:取所有有文本框获焦的窗中**最早**的下一次明灭翻转唤醒;
        // 无任何窗获焦则默认 Wait(零功耗静止,动画另靠 request_redraw 驱动)
        let mut earliest: Option<std::time::Instant> = None;
        for pane in self.windows.values() {
            if !pane.ime_allowed {
                continue;
            }
            let elapsed = pane.caret_blink_reset.elapsed().as_millis();
            let phase_now = (elapsed / CARET_BLINK_MS).is_multiple_of(2);
            // 相位自上帧翻转 → 请求重绘把光标明灭切过来(定时唤醒本身不重绘)
            if pane.last_frame_key.map(|k| k.4) != Some(phase_now) {
                pane.window.request_redraw();
            }
            let next_ms = ((elapsed / CARET_BLINK_MS) + 1) * CARET_BLINK_MS;
            let wake = pane.caret_blink_reset + std::time::Duration::from_millis(next_ms as u64);
            earliest = Some(earliest.map_or(wake, |e| e.min(wake)));
        }
        match earliest {
            Some(wake) => event_loop.set_control_flow(ControlFlow::WaitUntil(wake)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
        // WindowCtl::close 的兑现:回调里不能当场拆正在派发的 Pane(借用),
        // 标记攒到这里(每轮事件批末尾)统一关
        let requested: Vec<WindowId> = window::CLOSE_REQUESTS.with(|c| c.borrow_mut().split_off(0));
        for id in requested {
            self.close_window(event_loop, id);
        }
        // 原生菜单事件泵(菜单栏/右键/托盘共用一条 muda 通道):菜单点击发生在
        // 消息泵里,本轮批末必被排到这里,无需额外唤醒
        #[cfg(feature = "menu")]
        menu::pump_menu_events();
        // 全局快捷键事件泵(OS 热键消息同样会唤醒本循环)
        #[cfg(feature = "global-hotkey")]
        hotkey::pump_hotkey_events();
        // 单实例二启参数泵(深链 URL 经此到达主实例)
        app::pump_second_instance();
        // 运行期动态开窗兑现(open_window 入队 + Wake 催醒 → 这里建 Pane)。
        // 新窗与既有窗共享线程内响应式运行时,跨窗联动照旧
        for (options, build) in window::take_pending_open() {
            if let Some((id, pane)) = self.create_pane(event_loop, options, build) {
                self.windows.insert(id, pane);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // 每个 winit 事件先过**对应窗**的 AccessKit 适配器(官方要求的接线形态)
        if let Some(pane) = self.windows.get_mut(&id) {
            pane.access.process_event(&pane.window, &event);
        }
        // 关窗:移除该 Pane;**最后一个**窗关掉才退事件循环(多窗语义)
        if matches!(event, WindowEvent::CloseRequested) {
            self.close_window(event_loop, id);
            return;
        }
        let (epoch, show_fps) = (self.epoch, self.show_fps);
        if let Some(pane) = self.windows.get_mut(&id) {
            pane.handle_window_event(event, epoch, show_fps);
        }
    }
}

impl App {
    /// 关一个窗(点 ✕ 与 `WindowCtl::close` 共用):移除 Pane、注销窗口/
    /// 回调注册表(防 Doc key 指针复用串台),最后一窗关掉退事件循环
    fn close_window(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        if let Some(pane) = self.windows.remove(&id) {
            window::unregister_window(pane.doc.key());
            // 菜单注册与窗同生命周期(HWND 没了菜单也没了),一并摘
            #[cfg(feature = "menu")]
            menu::remove_app_menu(pane.doc.key());
        }
        if self.windows.is_empty() {
            event_loop.exit();
        }
    }
}

impl Pane {
    /// 一个窗口的 winit 事件处理(关窗/AccessKit 前置那两步在 App 层路由)。
    /// `epoch`/`show_fps` 是事件循环级的,转给 `paint`。
    fn handle_window_event(
        &mut self,
        event: WindowEvent,
        epoch: std::time::Instant,
        show_fps: bool,
    ) {
        match event {
            WindowEvent::RedrawRequested => self.paint(epoch, show_fps),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                // onpointermove:命中最上层带回调的节点,以逻辑坐标派发(自定义拖拽/
                // 滑块/画布跟随)。放在拖动分支之前 → 拖动期间也照常派发(与浏览器一致)
                {
                    let scale = self.window.scale_factor();
                    let (lx, ly) = ((position.x / scale) as f32, (position.y / scale) as f32);
                    let target = self
                        .layout
                        .placed
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(i, p)| {
                            self.layout.hit_allowed(*i)
                                && p.hit(lx, ly)
                                && self.doc.pointer_move_handler(p.id).is_some()
                        })
                        .map(|(_, p)| p.id);
                    if let Some(id) = target
                        && let Some(h) = self.doc.pointer_move_handler(id)
                    {
                        h(lx, ly);
                    }
                }
                // 滚动条拖动优先于文本拖选(两者不会同时进入)
                if let Some((id, grab)) = self.drag_scroll {
                    let ly = (position.y / self.window.scale_factor()) as f32;
                    if let Some(off) =
                        scrollbar_drag_offset(&self.layout.scroll_areas, id, ly, grab)
                    {
                        let (sx, _) = self.doc.scroll_of(id);
                        // 吸附到物理像素网格(与滚轮同款,scroll-blit 的入场券)
                        self.doc.set_scroll(id, sx, sv_ui::anim::snap_scroll(off));
                    }
                    return;
                }
                // 拖选:按住左键在输入框上移动 = 扩选(anchor 停在按下处)。
                // 指针未捕获,拖出控件外仍跟随——与桌面文本框一致
                if let Some((id, p)) = self.drag_input {
                    let sf = self.window.scale_factor();
                    let (lx, ly) = ((position.x / sf) as f32, (position.y / sf) as f32);
                    let byte = input_caret_at(&self.doc, &p, lx, ly);
                    self.doc.set_caret(id, byte, true);
                }
                self.update_hover();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.window.scale_factor();
                let (lx, ly) = (
                    (self.cursor.0 / scale) as f32,
                    (self.cursor.1 / scale) as f32,
                );
                // 行滚 ≈ 40 逻辑 px;触摸板 PixelDelta 直通(设备已平滑)。
                // **只给鼠标滚轮补缓动**:LineDelta 是离散的一格一格,不补会
                // 一跳 40px;PixelDelta 本身连续,再补一层只会更黏(S6)
                const LINE_PX: f32 = 40.0;
                let (dx, dy, smooth) = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => {
                        (x * LINE_PX, y * LINE_PX, true)
                    }
                    winit::event::MouseScrollDelta::PixelDelta(p) => {
                        ((p.x / scale) as f32, (p.y / scale) as f32, false)
                    }
                };
                let size = self.window.inner_size();
                // 中途布局会破坏性取走脏日志 —— 用 taking 变体并进待处理池,
                // 否则这些变更的损伤会在下一帧被静默吞掉(画错且无报错)
                let (layout, taken) = render::layout_full_cached_taking(
                    &self.doc,
                    size.width as f32 / scale as f32,
                    size.height as f32 / scale as f32,
                );
                self.damage.absorb(taken);
                // onwheel:原始滚轮先于滚动链派发(DOM 口径:正 = 向下/右滚,
                // 即 winit 的负向)。回调返回 true = 消费(preventDefault 心智,
                // Ctrl+滚轮缩放类手势),整条默认滚动链跳过
                let wheel_target = layout
                    .placed
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, p)| {
                        layout.hit_allowed(*i)
                            && p.hit(lx, ly)
                            && self.doc.wheel_handler(p.id).is_some()
                    })
                    .map(|(_, p)| p.id);
                if let Some(id) = wheel_target
                    && let Some(h) = self.doc.wheel_handler(id)
                    && h(-dx, -dy)
                {
                    return;
                }
                // winit 正值 = 内容向右/下移 → offset 减
                if route_wheel_with(
                    &self.doc,
                    &layout.placed,
                    &layout.scroll_areas,
                    lx,
                    ly,
                    -dx,
                    -dy,
                    smooth,
                )
                .is_some()
                {
                    // 滚动后指针下的内容变了,重派发悬停
                    self.update_hover();
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                // 编辑活动 → 光标先"亮"再重新开始闪(打字时不该闪没)
                self.caret_blink_reset = std::time::Instant::now();
                // is_synthetic:X11 窗口获焦时合成的按下事件,不过滤会误触发
                if is_synthetic {
                    return;
                }
                let released = event.state == ElementState::Released;
                if let Some(e) = map_key(
                    &event.logical_key,
                    event.text.as_deref(),
                    event.repeat,
                    self.mods,
                )
                .map(|e| if released { e.released() } else { e })
                {
                    // 路由(冒泡/编辑/导航/激活/快捷键)在 sv-ui,离屏可测。
                    // 没人消费才轮到几何相关的编辑动作 —— 多行输入的上下行
                    // 移动要知道视觉行在哪,那是排版的产物,模型层不该猜
                    if !sv_ui::dispatch_key(&self.doc, &e) {
                        self.route_line_move(&e);
                    }
                    // Tab/Esc 可能移焦进出输入框
                    self.sync_ime();
                }
            }
            WindowEvent::Ime(ime) => {
                self.caret_blink_reset = std::time::Instant::now();
                // 预编辑期间 winit 抑制 KeyboardInput,与编辑段无竞争
                if let Some(id) = self.doc.focused()
                    && self
                        .doc
                        .read(|inner| inner.nodes.get(id).is_some_and(|n| n.accepts_text))
                {
                    let ev = match ime {
                        winit::event::Ime::Enabled => sv_ui::ImeEvent::Enabled,
                        winit::event::Ime::Preedit(s, range) => sv_ui::ImeEvent::Preedit(s, range),
                        winit::event::Ime::Commit(s) => sv_ui::ImeEvent::Commit(s),
                        winit::event::Ime::Disabled => sv_ui::ImeEvent::Disabled,
                    };
                    sv_ui::handle_ime(&self.doc, id, ev);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                // 点击可能移动光标 → 重置闪烁,光标先亮
                self.caret_blink_reset = std::time::Instant::now();
                // :active / 按压回调:先派发 pointer_down,再派发点击
                let scale = self.window.scale_factor();
                let (lx, ly) = (
                    (self.cursor.0 / scale) as f32,
                    (self.cursor.1 / scale) as f32,
                );
                // 弹层关闭手势(调研 25 O2):点最上层自动关闭弹层之外 →
                // dismiss;OnClickOutside 吞掉该次点击
                if overlay_click_gate(&self.doc, &self.layout, lx, ly) {
                    self.sync_ime();
                    return;
                }
                // 滚动条 thumb 优先(S4):它是 shell 合成绘制的,不在场景树里,
                // 所以必须在命中树之前拦一道,否则会穿透去点底下的内容
                if let Some((id, grab)) =
                    scrollbar_grab(&self.doc, &self.layout.scroll_areas, lx, ly)
                {
                    self.drag_scroll = Some((id, grab));
                    return;
                }
                // 连击计数**每次按下只算一次**(它有副作用),文本选词与
                // ondblclick 共用。此前只在输入框分支里算——非输入按压不进
                // 计数,行为对输入框不变(4px 位移窗把跨控件连击天然排除)
                let streak = self.click_streak();
                self.pressed = self
                    .layout
                    .placed
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, p)| {
                        self.layout.hit_allowed(*i)
                            && p.hit(lx, ly)
                            && self.doc.pointer_down_handler(p.id).is_some()
                    })
                    .map(|(_, p)| p.id);
                if let Some(id) = self.pressed
                    && let Some(h) = self.doc.pointer_down_handler(id)
                {
                    h();
                }
                // 点击设焦(Slint focus-on-click 同款)。指针获焦**不显焦点环**
                // (`:focus-visible` 语义,环只属于键盘导航——2026-07-26 实机
                // 清单 A1:此前点哪儿红框跟到哪儿);点空白**清焦点**(浏览器/
                // arco 同款,替换掉旧的"桌面惯例不清"裁决——对标物是 web 应用)
                if let Some(p) = self
                    .layout
                    .placed
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, p)| {
                        self.layout.hit_allowed(*i) && p.hit(lx, ly) && self.doc.focusable(p.id)
                    })
                    .map(|(_, p)| *p)
                {
                    self.doc.set_focus_visible(false);
                    self.doc.focus(p.id);
                    // 输入框:点击处换算字节偏移定光标;连击升级为选词/全选
                    if self.doc.read(|inner| {
                        inner
                            .nodes
                            .get(p.id)
                            .is_some_and(|n| n.kind == sv_ui::ElementKind::TextInput)
                    }) {
                        let byte = input_caret_at(&self.doc, &p, lx, ly);
                        match streak {
                            1 => {
                                self.doc.set_caret(p.id, byte, false);
                                // 按下即进入拖选(移动时扩选,松开结束)
                                self.drag_input = Some((p.id, p));
                            }
                            2 => self.doc.select_word_at(p.id, byte),
                            _ => {
                                let len = self.doc.input_value(p.id).map(|v| v.len()).unwrap_or(0);
                                self.doc.select_range(p.id, 0, len);
                            }
                        }
                    }
                } else {
                    // 点空白清焦点(见上方裁决注释)。弹层点外关闭是另一条
                    // 独立通道(overlay dismiss),不经这里,互不影响
                    self.doc.blur();
                }
                self.sync_ime();
                self.click();
                // ondblclick:第二击时命中派发(DOM 序:排在 click 之后)。
                // 逻辑坐标同 contextmenu;禁用门在 handler getter 收口
                if streak == 2 {
                    let target = self
                        .layout
                        .placed
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(i, p)| {
                            self.layout.hit_allowed(*i)
                                && p.hit(lx, ly)
                                && self.doc.dbl_click_handler(p.id).is_some()
                        })
                        .map(|(_, p)| p.id);
                    if let Some(id) = target
                        && let Some(h) = self.doc.dbl_click_handler(id)
                    {
                        h(lx, ly);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.drag_input = None;
                self.drag_scroll = None;
                if let Some(id) = self.pressed.take()
                    && let Some(h) = self.doc.pointer_up_handler(id)
                {
                    h();
                }
            }
            // 右键:命中最上层带 oncontextmenu 的节点,以**逻辑坐标**调用回调
            // (用户据此开一个 overlay 上下文菜单)。禁用节点不触发(handler getter 收口)
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                let scale = self.window.scale_factor();
                let (lx, ly) = (
                    (self.cursor.0 / scale) as f32,
                    (self.cursor.1 / scale) as f32,
                );
                let target = self
                    .layout
                    .placed
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, p)| {
                        self.layout.hit_allowed(*i)
                            && p.hit(lx, ly)
                            && self.doc.context_menu_handler(p.id).is_some()
                    })
                    .map(|(_, p)| p.id);
                if let Some(id) = target
                    && let Some(h) = self.doc.context_menu_handler(id)
                {
                    h(lx, ly);
                }
            }
            // 中键(auxclick):命中派发,逻辑坐标;禁用门在 getter 收口
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Middle,
                ..
            } => {
                let scale = self.window.scale_factor();
                let (lx, ly) = (
                    (self.cursor.0 / scale) as f32,
                    (self.cursor.1 / scale) as f32,
                );
                let target = self
                    .layout
                    .placed
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(i, p)| {
                        self.layout.hit_allowed(*i)
                            && p.hit(lx, ly)
                            && self.doc.aux_click_handler(p.id).is_some()
                    })
                    .map(|(_, p)| p.id);
                if let Some(id) = target
                    && let Some(h) = self.doc.aux_click_handler(id)
                {
                    h(lx, ly);
                }
            }
            // OS 文件拖入(报告 29 §3 事件面 #1):窗口级回调(winit 不给光标
            // 坐标)。多文件 = 逐文件各一次事件
            WindowEvent::DroppedFile(path) => {
                window::dispatch_file_drop(self.doc.key(), window::FileDropEvent::Dropped(path));
            }
            WindowEvent::HoveredFile(path) => {
                window::dispatch_file_drop(self.doc.key(), window::FileDropEvent::Hovered(path));
            }
            WindowEvent::HoveredFileCancelled => {
                window::dispatch_file_drop(self.doc.key(), window::FileDropEvent::HoveredCancelled);
            }
            // 系统亮暗主题切换(Electron nativeTheme 对标的事件面)
            WindowEvent::ThemeChanged(theme) => {
                window::dispatch_theme_change(self.doc.key(), theme.into());
            }
            _ => {}
        }
    }
}

/// 开窗运行一个 sv 应用(单窗)。`build` 在窗口就绪后执行一次,之后一切更新由
/// signal 驱动。多窗体见 [`run_multi`];要控制创建时窗口属性(尺寸/约束/
/// 无边框/置顶/图标…)用 [`run_app_with`]。
pub fn run_app(
    title: &str,
    build: impl FnOnce(&Doc, ViewId) + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    run_app_with(window::WindowOptions::titled(title), build)
}

/// [`run_app`] 的全属性版:创建时窗口属性由 [`WindowOptions`] 指定
/// (Electron `new BrowserWindow(options)` 对标)。运行期控制用
/// [`window_of`] 取 [`WindowCtl`]。
pub fn run_app_with(
    options: window::WindowOptions,
    build: impl FnOnce(&Doc, ViewId) + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    run_windows(vec![(options, Box::new(build) as BuildFn)])
}

/// **多窗体启动**:一次开 N 个窗口,各自一棵 UI 树。所有 `build` 共享同一**线程内**
/// 响应式运行时——捕获同一个 `state` 的多个窗天然联动(一处写、处处精准更新),
/// 无需任何窗口间通信/序列化代码(核心已由 `shared_signal_drives_multiple_docs`
/// 测试证明)。关掉最后一个窗才退出。
///
/// ```ignore
/// let shared = state(0i32);
/// run_multi(vec![
///     ("窗 A".into(), Box::new(move |doc, root| build_a(doc, root, shared))),
///     ("窗 B".into(), Box::new(move |doc, root| build_b(doc, root, shared))),
/// ])?;
/// ```
///
/// (运行期动态开窗留作后续:`BuildFn` 是 `!Send`,不能走 `EventLoopProxy`;
/// 需 thread_local BuildFn 队列 + 无载荷唤醒。首发的多窗经本函数启动即建。)
pub fn run_multi(windows: Vec<(String, BuildFn)>) -> Result<(), Box<dyn std::error::Error>> {
    run_windows(
        windows
            .into_iter()
            .map(|(title, build)| (window::WindowOptions::titled(title), build))
            .collect(),
    )
}

/// [`run_multi`] 的全属性版:每个窗各带一份 [`WindowOptions`]
pub fn run_multi_with(
    windows: Vec<(window::WindowOptions, BuildFn)>,
) -> Result<(), Box<dyn std::error::Error>> {
    run_windows(windows)
}

/// [`run_app`] / [`run_multi`] 的共同实现:建事件循环、装剪贴板、把待建窗口
/// (`pending`)交给 [`App`],由 `resumed` 兑现。
fn run_windows(
    pending: Vec<(window::WindowOptions, BuildFn)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| ShellError::EventLoop(e.to_string()))?;
    let proxy = event_loop.create_proxy();
    // 系统剪贴板接入编辑内核(Ctrl+C/X/V;测试路径注入假实现,互不相扰)
    sv_ui::set_clipboard(ShellClipboard::default());
    let mut app = App {
        backend: select_backend(),
        pending,
        windows: std::collections::HashMap::new(),
        globals_wired: false,
        epoch: std::time::Instant::now(),
        show_fps: std::env::var("SV_SHOW_FPS").is_ok_and(|v| v == "1"),
        proxy,
        fatal: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| ShellError::EventLoop(e.to_string()))?;
    // 循环里发生的致命错误(建窗/建 surface)在这里冒泡,而不是当场 panic
    match app.fatal.take() {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// 离屏渲染一帧到 PNG(验证渲染栈用,不开窗)。返回构建好的 Doc 供进一步断言
pub fn render_to_png(
    build: impl FnOnce(&Doc, ViewId),
    phys_w: u32,
    phys_h: u32,
    scale: f32,
    path: &str,
) -> Result<Doc, Box<dyn std::error::Error>> {
    let doc = Doc::new();
    let (_, _scope) = create_root(|| build(&doc, doc.root()));
    render_doc_to_png(&doc, phys_w, phys_h, scale, path)?;
    Ok(doc)
}

/// 把一个(可能已被交互修改过的)Doc 离屏渲染成 PNG
pub fn render_doc_to_png(
    doc: &Doc,
    phys_w: u32,
    phys_h: u32,
    scale: f32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (pixmap, _) = render_frame(doc, phys_w, phys_h, scale);
    pixmap.save_png(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_reactive::state;
    use sv_ui::bind_text;

    /// 离屏整链路:signal → 树 → 布局 → 命中测试模拟点击 → 精准更新 → 重新布局
    #[test]
    fn offscreen_click_roundtrip() {
        let doc = Doc::new();
        let count = state(0);
        let (_, _scope) = create_root(|| {
            let root = doc.root();
            doc.update_style(root, |s| {
                s.padding = 16.0.into();
                s.gap = 8.0;
            });
            let label = doc.create_text("");
            doc.append(root, label);
            bind_text(&doc, label, move || format!("Count: {}", count.get()));
            let btn = doc.create_button("+1");
            doc.append(root, btn);
            doc.update_style(btn, |s| {
                s.padding = 8.0.into();
                s.bg = Some(sv_ui::Color::rgb(60, 120, 255));
            });
            doc.set_on_click(btn, move || count.update(|c| *c += 1));
        });

        let placed = layout_tree(&doc, 480.0, 400.0);
        // 按钮在 label 下方:padding 16 + label 高度 + gap 之后
        let btn_place = placed
            .iter()
            .find(|p| doc.click_handler(p.id).is_some())
            .copied()
            .expect("应能布局出可点击的按钮");
        let (cx, cy) = (
            btn_place.rect.x + btn_place.rect.w / 2.0,
            btn_place.rect.y + btn_place.rect.h / 2.0,
        );
        let target = hit_click_target(&doc, &placed, cx, cy).expect("按钮中心应命中");
        doc.click_handler(target).unwrap()();
        assert!(
            doc.dump().contains("Count: 1"),
            "点击后应精准更新:\n{}",
            doc.dump()
        );
    }

    /// **多窗体地基:一个共享 signal 同时精准驱动多个 Doc 的树。**
    ///
    /// 多窗体(见 docs/plans/multi-window.md)的窗口管理还没落地,但它的**核心
    /// 卖点**——跨窗响应式"免费"——此刻就成立且可离线验证:响应式运行时是线程内
    /// 单例(句柄 `Copy + !Send`),同一个 `state` 可被**多个独立 `create_root`
    /// 里的 effect** 订阅;写一次,所有窗口的树在同一次冲刷里各自精准更新——不需要
    /// 消息总线、不需要序列化、不需要窗口间同步代码。这条测试把"两个窗口共享一个
    /// 计数器,一处 +1 两处同步"钉成回归护栏:窗口管理重构只要保持"每个 Doc 一个
    /// root、共用运行时"这一形态,这个语义就自动成立。
    ///
    /// (无 `set_frame_scheduler` 时写入同步传播——与 `offscreen_click_roundtrip`
    /// 同理;真实多窗壳把冲刷排到帧前,再对所有窗请求重绘,语义不变。)
    #[test]
    fn shared_signal_drives_multiple_docs() {
        let shared = state(0);
        let doc_a = Doc::new();
        let doc_b = Doc::new();

        let bind = |doc: &Doc, tag: &'static str| {
            let t = doc.create_text("");
            doc.append(doc.root(), t);
            bind_text(doc, t, move || format!("{tag}:{}", shared.get()));
        };
        // 两个"窗口"各自建树、各订阅同一个 shared —— 模拟两个 Doc/两个窗
        let (_, _sa) = create_root(|| bind(&doc_a, "A"));
        let (_, _sb) = create_root(|| bind(&doc_b, "B"));

        assert!(doc_a.dump().contains("A:0"), "A 初值:\n{}", doc_a.dump());
        assert!(doc_b.dump().contains("B:0"), "B 初值:\n{}", doc_b.dump());

        // 一次共享写 → 两个 Doc 的树同时更新(跨窗响应式免费)
        shared.set(7);
        assert!(
            doc_a.dump().contains("A:7"),
            "A 未跨窗更新:\n{}",
            doc_a.dump()
        );
        assert!(
            doc_b.dump().contains("B:7"),
            "B 未跨窗更新:\n{}",
            doc_b.dump()
        );

        // 反向也成立:从任一窗改,另一窗跟随(没有"主窗"特权)
        shared.update(|v| *v += 1);
        assert!(doc_a.dump().contains("A:8"), "{}", doc_a.dump());
        assert!(doc_b.dump().contains("B:8"), "{}", doc_b.dump());
    }

    /// 可切换后端的支点验证:同一 paint_tree 对记录型后端产出稳定命令流
    /// (金样测试:零像素、零 GPU;未来新后端先对拍这条命令流)
    #[test]
    fn recording_painter_golden() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let card = doc.create_view();
            doc.append(doc.root(), card);
            doc.update_style(card, |s| {
                s.bg = Some(sv_ui::Color::rgb(240, 240, 246));
                s.corner_radius = 10.0;
                s.border = Some(sv_ui::Border {
                    width: 2.0,
                    color: sv_ui::Color::rgb(0, 0, 128),
                });
                s.padding = 8.0.into();
            });
            let t = doc.create_text("你好");
            doc.append(card, t);
        });
        let placed = layout_tree(&doc, 200.0, 100.0);
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec, 1.0);
        // 期望命令流:卡片底色填充 → 边框描边 → 文本字形
        assert!(
            matches!(rec.cmds[0], PaintCmd::FillRect { radius: 10, .. }),
            "第一条应为卡片填充:{:?}",
            rec.cmds
        );
        assert!(
            matches!(rec.cmds[1], PaintCmd::StrokeRect { width: 2, .. }),
            "第二条应为边框:{:?}",
            rec.cmds
        );
        assert!(
            matches!(rec.cmds[2], PaintCmd::Glyphs { count: 2, .. }),
            "第三条应为两枚字形:{:?}",
            rec.cmds
        );
        // 同一命令流可稳定重放(缓存/对拍的前提)
        let mut rec2 = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec2, 1.0);
        assert_eq!(rec.cmds, rec2.cmds, "命令流应确定性可重放");
    }

    /// box-shadow(A3):命令流里阴影在背景**之前**且几何偏移正确;
    /// CPU 解析式渲染在矩形下方真的落了暗像素、且羽化随距离衰减
    #[test]
    fn box_shadow_paints_under_bg_and_feathers() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let card = doc.create_view();
            doc.append(doc.root(), card);
            doc.update_style(card, |s| {
                s.width = Some(60.0);
                s.height = Some(30.0);
                s.bg = Some(sv_ui::Color::rgb(255, 255, 255));
                s.corner_radius = 4.0;
                s.shadow = Some(Box::new(sv_ui::BoxShadow {
                    dx: 0.0,
                    dy: 4.0,
                    blur: 10.0,
                    color: sv_ui::Color::rgba(0, 0, 0, 128),
                }));
            });
        });
        let placed = layout_tree(&doc, 120.0, 90.0);
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec, 1.0);
        // 根无 bg → 第一条即阴影,第二条卡片底
        assert!(
            matches!(
                rec.cmds[0],
                PaintCmd::Shadow {
                    y: 4,
                    sigma: 5,
                    radius: 4,
                    ..
                }
            ),
            "阴影应先于背景且 dy=4/σ=blur/2=5:{:?}",
            rec.cmds
        );
        assert!(
            matches!(rec.cmds[1], PaintCmd::FillRect { .. }),
            "背景紧随其后:{:?}",
            rec.cmds
        );

        // CPU 像素实证:白底上,矩形正下方(阴影带)应变暗,越远越浅
        let (pixmap, _) = render_frame(&doc, 120, 90, 1.0);
        let px = |x: u32, y: u32| pixmap.pixel(x, y).map(|p| p.red()).unwrap_or(255);
        // 卡片 (0,0,60,30) + dy4 blur10 → y=36 在阴影带内、y=60 在 3σ 外
        let near = px(30, 36);
        let far = px(30, 60);
        assert!(near < 250, "近处应有阴影暗化(得 {near})");
        assert!(far > near, "远处应比近处浅(近 {near} 远 {far})");
        // 卡片本体仍是白色(阴影画在背景之下)
        assert_eq!(px(30, 15), 255, "卡片内部应为纯白底");
    }

    /// box-shadow 的脏矩形出血:带阴影节点的损伤足迹必须含 3σ 羽化 + 偏移,
    /// 否则增量重绘会留鬼影
    #[test]
    fn box_shadow_inflates_damage_ink() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let v = doc.create_view();
            doc.append(doc.root(), v);
            doc.update_style(v, |s| {
                s.width = Some(50.0);
                s.height = Some(20.0);
                s.bg = Some(sv_ui::Color::WHITE);
                s.shadow = Some(Box::new(sv_ui::BoxShadow {
                    dx: 0.0,
                    dy: 4.0,
                    blur: 10.0,
                    color: sv_ui::Color::rgba(0, 0, 0, 26),
                }));
            });
        });
        let placed = layout_tree(&doc, 200.0, 100.0);
        let p = placed
            .iter()
            .find(|p| doc.read(|i| i.nodes.get(p.id).is_some_and(|n| n.style.shadow.is_some())))
            .expect("应有带阴影节点");
        let ink = doc.read(|i| damage::node_ink(i, p, 1.0, 200));
        // 底边出血 ≥ dy + 1.5×blur = 19
        assert!(
            ink.y1 >= (p.rect.y + p.rect.h + 19.0) as i32,
            "损伤下沿应含阴影羽化:ink.y1={} rect 底={}",
            ink.y1,
            p.rect.y + p.rect.h
        );
    }

    /// GPU/CPU 离屏对拍:同一 Doc 各自出图,非白像素数应同数量级
    /// (字体光栅路径不同,不做逐像素对比;无 GPU adapter 时跳过)
    #[cfg(feature = "backend-vello")]
    #[test]
    fn vello_offscreen_parity() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let card = doc.create_view();
            doc.append(doc.root(), card);
            doc.update_style(card, |s| {
                s.bg = Some(sv_ui::Color::rgb(240, 240, 246));
                s.corner_radius = 10.0;
                s.border = Some(sv_ui::Border {
                    width: 2.0,
                    color: sv_ui::Color::rgb(0, 0, 128),
                });
                s.padding = 12.0.into();
            });
            let t = doc.create_text("你好,vello!");
            doc.append(card, t);
        });

        let (w, h, scale) = (240u32, 120u32, 1.0f32);
        let Some(gpu) = render_frame_vello(&doc, w, h, scale) else {
            println!("跳过 vello_offscreen_parity:无可用 GPU adapter(回退路径已由 CPU 测试覆盖)");
            return;
        };
        assert_eq!(gpu.len(), (w * h * 4) as usize, "回读字节数应为 w*h*4");
        let (pixmap, _) = render_frame(&doc, w, h, scale);

        let non_white = |r: u8, g: u8, b: u8| r < 250 || g < 250 || b < 250;
        let gpu_count = gpu
            .chunks_exact(4)
            .filter(|p| non_white(p[0], p[1], p[2]))
            .count();
        let cpu_count = pixmap
            .pixels()
            .iter()
            .filter(|p| {
                let c = p.demultiply();
                non_white(c.red(), c.green(), c.blue())
            })
            .count();
        assert!(gpu_count > 0, "vello 应画出非白像素");
        assert!(cpu_count > 0, "CPU 应画出非白像素");
        let ratio = gpu_count as f64 / cpu_count as f64;
        println!("vello_offscreen_parity: gpu={gpu_count} cpu={cpu_count} ratio={ratio:.3}");
        assert!(
            (0.5..=2.0).contains(&ratio),
            "两后端非白像素数应同数量级:gpu={gpu_count} cpu={cpu_count} ratio={ratio:.3}"
        );
    }

    /// 离屏键盘整链路:Tab 移焦 → Enter 激活按钮 → signal 更新 → 树精准变更
    /// (复用 offscreen_click_roundtrip 模式,不开窗)
    #[test]
    fn offscreen_tab_enter_activates_button() {
        use sv_ui::{Key, KeyEvent, Mods, dispatch_key};
        let doc = Doc::new();
        let count = state(0);
        let (_, _scope) = create_root(|| {
            let label = doc.create_text("");
            doc.append(doc.root(), label);
            bind_text(&doc, label, move || format!("Count: {}", count.get()));
            let btn = doc.create_button("+1");
            doc.append(doc.root(), btn);
            doc.set_on_click(btn, move || count.update(|c| *c += 1));
        });

        // 合成键序:Tab(焦点落到按钮)→ Enter(激活)→ Shift+Tab(环绕仍是它)→ Space
        assert!(dispatch_key(&doc, &KeyEvent::new(Key::Tab, Mods::NONE)));
        assert!(doc.focused().is_some(), "Tab 应把焦点带到按钮");
        dispatch_key(&doc, &KeyEvent::new(Key::Enter, Mods::NONE));
        assert!(doc.dump().contains("Count: 1"), "\n{}", doc.dump());
        dispatch_key(&doc, &KeyEvent::new(Key::Tab, Mods::SHIFT));
        dispatch_key(&doc, &KeyEvent::new(Key::Space, Mods::NONE));
        assert!(doc.dump().contains("Count: 2"), "\n{}", doc.dump());
    }

    /// winit → sv-ui 键映射:具名键、字符、修饰键、synthetic 丢弃面
    #[test]
    fn map_key_covers_v0_surface() {
        use winit::keyboard::{Key as WKey, NamedKey, SmolStr};
        let none = ModifiersState::empty();
        let e = map_key(&WKey::Named(NamedKey::Tab), None, false, none).unwrap();
        assert_eq!(e.key, sv_ui::Key::Tab);
        let e = map_key(&WKey::Named(NamedKey::F5), None, false, none).unwrap();
        assert_eq!(e.key, sv_ui::Key::F(5));
        let e = map_key(
            &WKey::Character(SmolStr::new("s")),
            Some("s"),
            false,
            ModifiersState::CONTROL,
        )
        .unwrap();
        assert_eq!(e.key, sv_ui::Key::Char('s'));
        assert!(e.mods.ctrl && !e.mods.shift);
        assert_eq!(e.text.as_deref(), Some("s"));
        // 漏配键静默丢弃
        assert!(map_key(&WKey::Named(NamedKey::CapsLock), None, false, none).is_none());
    }

    /// 光标闪烁门:获焦输入框在"亮"相画光标竖线,"灭"相不画。
    /// 差值恰好一条命令(那条竖线),证明闪烁只切光标、不动别的。
    #[test]
    fn caret_blink_gate_toggles_only_the_caret() {
        let doc = Doc::new();
        let (input, _scope) = create_root(|| {
            let inp = doc.create_text_input();
            doc.append(doc.root(), inp);
            doc.set_input_value(inp, "abc");
            inp
        });
        doc.focus(input);
        let placed = layout_tree(&doc, 200.0, 60.0);

        crate::render::set_caret_visible(true);
        let mut on = crate::RecordingPainter::default();
        crate::render::paint_tree(&doc, &placed, &mut on, 1.0);

        crate::render::set_caret_visible(false);
        let mut off = crate::RecordingPainter::default();
        crate::render::paint_tree(&doc, &placed, &mut off, 1.0);

        crate::render::set_caret_visible(true); // 复原默认(离屏/别的测试恒亮)
        assert_eq!(
            on.cmds.len(),
            off.cmds.len() + 1,
            "亮相应恰好比灭相多一条命令(光标竖线)"
        );
    }

    /// 持久 framebuffer(脏矩形地基):复用缓冲的渲染必须与新分配**逐像素相同**,
    /// 且重复画进同一缓冲**不残留**旧内容(清屏正确)。这是"没有画面残留"的守卫。
    #[test]
    fn render_into_matches_render_frame_and_leaves_no_residue() {
        let doc = Doc::new();
        let (txt, _scope) = create_root(|| {
            let t = doc.create_text("持久缓冲 abc");
            doc.append(doc.root(), t);
            t
        });
        let (w, h, scale) = (200u32, 80u32, 1.0f32);

        // 复用缓冲 == 新分配
        let (fresh, _) = crate::render::render_frame(&doc, w, h, scale);
        let mut reused = tiny_skia::Pixmap::new(w, h).unwrap();
        crate::render::render_into(&doc, &mut reused, scale);
        assert_eq!(fresh.data(), reused.data(), "复用缓冲应与新分配逐像素相同");

        // 换内容后画进**同一旧缓冲** → 应等于该内容的新渲染(旧内容被清掉,无残留)
        doc.set_text(txt, "换了内容 XYZ 更长的一段");
        let (fresh2, _) = crate::render::render_frame(&doc, w, h, scale);
        crate::render::render_into(&doc, &mut reused, scale);
        assert_eq!(
            fresh2.data(),
            reused.data(),
            "内容变更后复用旧缓冲不应残留上一帧"
        );
    }

    // =====================================================================
    // scroll-blit / 脏矩形差分:损伤渲染必须与全量渲染逐字节相同
    // =====================================================================

    /// 差分基建:持久缓冲 + DamageCtx;每步操作后先走损伤渲染,再与
    /// `render_frame`(权威全量)逐字节对拍。对拍放在损伤渲染**之后**:
    /// 脏日志已被损伤路径消费,全量侧拿到干净日志 → 布局缓存直接复用,
    /// 两边同一份 Layout —— 差异只可能来自像素路径
    struct BlitHarness {
        doc: Doc,
        buf: tiny_skia::Pixmap,
        ctx: render::DamageCtx,
        scale: f32,
    }

    impl BlitHarness {
        fn new(doc: Doc, w: u32, h: u32, scale: f32) -> Self {
            let mut hn = BlitHarness {
                doc,
                buf: tiny_skia::Pixmap::new(w, h).unwrap(),
                ctx: render::DamageCtx::new(),
                scale,
            };
            hn.frame(false); // 首帧无快照 → 全量,同时建立 blit 基准
            hn
        }

        #[track_caller]
        fn frame(&mut self, caret_flip: bool) -> render::RenderOutcome {
            let (_, outcome) = render::render_into_cached(
                &self.doc,
                &mut self.buf,
                self.scale,
                &mut self.ctx,
                caret_flip,
            );
            let (oracle, _) =
                render_frame(&self.doc, self.buf.width(), self.buf.height(), self.scale);
            if oracle.data() != self.buf.data() {
                // 差异像素包围盒:直接指认哪块区域画错(裸 assert_eq 只会喷字节堆)
                let (w, h) = (self.buf.width() as usize, self.buf.height() as usize);
                let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
                let (a, b) = (oracle.data(), self.buf.data());
                for y in 0..h {
                    for x in 0..w {
                        let i = (y * w + x) * 4;
                        if a[i..i + 4] != b[i..i + 4] {
                            x0 = x0.min(x);
                            y0 = y0.min(y);
                            x1 = x1.max(x);
                            y1 = y1.max(y);
                        }
                    }
                }
                let _ = oracle.save_png(std::env::temp_dir().join("sv_blit_oracle.png"));
                let _ = self
                    .buf
                    .save_png(std::env::temp_dir().join("sv_blit_damage.png"));
                panic!(
                    "损伤渲染与全量渲染不同(outcome={outcome:?}),差异包围盒 \
                     x∈[{x0},{x1}] y∈[{y0},{y1}](物理 px,画布 {w}×{h});\
                     两侧 PNG 已存 %TEMP%/sv_blit_{{oracle,damage}}.png"
                );
            }
            outcome
        }
    }

    /// 有代表性的可滚文档:header 文本 + 带边框/圆角/底色的滚动容器
    /// (折行 CJK+emoji 段落、复选框、输入框、按钮)+ footer。
    /// 返回 (doc, 滚动容器, header, 复选框, 输入框)
    fn scrolly_doc() -> (Doc, ViewId, ViewId, ViewId, ViewId, RootHandle) {
        let doc = Doc::new();
        let d = doc.clone();
        let ((scroller, header, cb, input), scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| {
                s.padding = 12.0.into();
                s.gap = 10.0;
            });
            let header = d.create_text("滚动位置 0px");
            d.append(root, header);
            let scroller = d.create_view();
            d.update_style(scroller, |s| {
                s.height = Some(240.0);
                s.overflow = sv_ui::Overflow::Scroll;
                s.bg = Some(sv_ui::Color::rgb(250, 250, 255));
                s.border = Some(sv_ui::Border {
                    width: 1.0,
                    color: sv_ui::Color::rgb(200, 200, 212),
                });
                s.corner_radius = 6.0;
                s.padding = 8.0.into();
                s.gap = 6.0;
            });
            d.append(root, scroller);
            // 交互件放在内容**顶部**(初始可见):Paint{id} 局部化、光标闪烁、
            // 焦点环随滚动这些断言,对着视口外的控件全是空转
            let cb = d.create_checkbox();
            d.append(scroller, cb);
            let input = d.create_text_input();
            d.set_input_value(input, "初始值");
            d.append(scroller, input);
            let btn = d.create_button("确定");
            d.append(scroller, btn);
            for i in 0..8 {
                let t = d.create_text(&format!(
                    "第 {i} 段 —— 中文折行文本,混排 English 与 emoji 😀,\
                     再长一点以确保在窗口宽度下至少折成两行。"
                ));
                d.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
                d.append(scroller, t);
            }
            let footer = d.create_text("footer 说明文字");
            d.append(root, footer);
            (scroller, header, cb, input)
        });
        (doc, scroller, header, cb, input, scope)
    }

    /// 整数位移滚动必须走 blit,且与全量渲染逐字节相同;
    /// 覆盖:连滚、反向、贴底钳制大跳、回零
    #[test]
    fn blit_render_matches_full_render_on_integer_scroll() {
        let (doc, scroller, _, _, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.set_scroll(scroller, 0.0, 13.0);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 1, .. }),
            "整数滚动应走 blit,实际 {o:?}"
        );
        doc.set_scroll(scroller, 0.0, 26.0);
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 7.0); // 反向
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 99999.0); // 贴底大跳(钳制,delta 超视口)
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 0.0); // 回顶
        h.frame(false);
        assert!(
            h.ctx.stats.blit >= 2,
            "多次整数滚动至少该有 2 帧真 blit,实际 {:?}",
            h.ctx.stats
        );
    }

    /// 小数位移进不了 blit(字形按物理像素取整,搬了会错位),
    /// 必须降级为视口矩形重画 —— 且照样逐字节相同
    #[test]
    fn blit_render_matches_full_render_on_fractional_scroll() {
        let (doc, scroller, _, _, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.set_scroll(scroller, 0.0, 13.35);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 0, .. }),
            "小数位移不该 blit,应降级为矩形重画,实际 {o:?}"
        );
    }

    /// HiDPI:scale=2 时 6.5 逻辑 px = 13 物理 px,是合法整数位移;
    /// scale=1.25 时 8 逻辑 px = 10 物理 px 同理
    #[test]
    fn blit_render_matches_full_render_at_hidpi_scales() {
        for (scale, step) in [(2.0f32, 6.5f32), (1.25, 8.0)] {
            let (doc, scroller, _, _, _, _scope) = scrolly_doc();
            let mut h = BlitHarness::new(doc.clone(), 840, 800, scale);
            doc.set_scroll(scroller, 0.0, step);
            let o = h.frame(false);
            assert!(
                matches!(o, RenderOutcome::Partial { blits: 1, .. }),
                "scale={scale} step={step} 应走 blit,实际 {o:?}"
            );
            doc.set_scroll(scroller, 0.0, step * 3.0);
            h.frame(false);
        }
    }

    /// 旗舰场景(settings-sfc 形态):同一帧里滚动 + header 文本变更
    /// (bind:scrolly 的 set_text 是 Measure 脏,走重建档)。
    /// blit 照走,header 靠 placed 差分收进损伤
    #[test]
    fn blit_render_matches_full_render_on_scroll_plus_measure() {
        let (doc, scroller, header, _, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.set_scroll(scroller, 0.0, 13.0);
        doc.set_text(header, "滚动位置 13px");
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { .. }),
            "滚动+Measure 混合帧应仍是局部重画,实际 {o:?}"
        );
        doc.set_scroll(scroller, 0.0, 26.0);
        doc.set_text(header, "滚动位置 26px(更长的一段文本挤动布局)");
        h.frame(false);
    }

    /// Paint{id} 局部化:勾选复选框、输入框打字都只该重画那一小块
    #[test]
    fn damage_localizes_paint_only_changes() {
        let (doc, _, _, cb, input, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.set_checked(cb, true);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 0, rects } if rects >= 1),
            "勾选是 Paint{{id}},应局部重画,实际 {o:?}"
        );
        doc.set_input_value(input, "打了一些字 typing");
        let o = h.frame(false);
        assert!(matches!(o, RenderOutcome::Partial { .. }), "打字帧 {o:?}");
    }

    /// 光标闪烁翻转帧:脏日志是干净的,损伤 = 焦点输入框那一块
    #[test]
    fn caret_blink_flip_repaints_only_focused_box() {
        let (doc, _, _, _, input, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.focus(input);
        h.frame(false);
        crate::render::set_caret_visible(false);
        let o = h.frame(true);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 0, .. }),
            "闪烁翻转应只重画输入框,实际 {o:?}"
        );
        crate::render::set_caret_visible(true);
        h.frame(true);
    }

    /// 焦点在滚动内容里时滚动:焦点环画在所有裁剪之外、随内容移动,
    /// blit 会把旧环搬走 —— 新旧环矩形必须都进损伤
    #[test]
    fn blit_render_matches_full_render_with_focus_ring_inside_scroller() {
        let (doc, scroller, _, cb, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        doc.focus(cb);
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 17.0);
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 4.0);
        h.frame(false);
        doc.blur();
        h.frame(false);
    }

    /// 弹层(锚定滚动内容、叠画同一缓冲)出现即整帧;注册/注销都一样
    #[test]
    fn overlay_forces_full_repaint() {
        let (doc, scroller, header, _, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        let open = sv_reactive::state(false);
        let d2 = doc.clone();
        let (_, _s2) = create_root(move || {
            sv_ui::overlay_block(
                &d2,
                move || open.get(),
                move || sv_ui::Anchor::Node {
                    id: header,
                    side: sv_ui::Side::Below,
                    gap: 4.0,
                },
                sv_ui::OverlayOpts::default(),
                |d, root| {
                    let t = d.create_text("弹层内容");
                    d.append(root, t);
                },
            );
        });
        open.set(true);
        sv_reactive::tick();
        let o = h.frame(false);
        assert!(matches!(o, RenderOutcome::Full), "开弹层应整帧,实际 {o:?}");
        doc.set_scroll(scroller, 0.0, 13.0);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Full),
            "弹层开着时滚动不许 blit,实际 {o:?}"
        );
        open.set(false);
        sv_reactive::tick();
        let o = h.frame(false);
        assert!(matches!(o, RenderOutcome::Full), "关弹层应整帧,实际 {o:?}");
        // 弹层清干净之后,滚动应重新获得 blit 资格
        doc.set_scroll(scroller, 0.0, 26.0);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 1, .. }),
            "弹层关净后整数滚动应恢复 blit,实际 {o:?}"
        );
    }

    /// 结构变更(增删节点)整帧;纯 Position 起步 bump(scroll_y_to 未动)= Skip
    #[test]
    fn structure_forces_full_and_no_op_position_skips() {
        let (doc, scroller, _, _, _, _scope) = scrolly_doc();
        let mut h = BlitHarness::new(doc.clone(), 420, 400, 1.0);
        let extra = doc.create_text("新增的一行");
        doc.append(scroller, extra);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Full),
            "结构变更应整帧,实际 {o:?}"
        );
        // scroll_y_to 起步只 bump Position 不动偏移:没有任何像素变化
        sv_ui::anim::scroll_y_to(&doc, scroller, 60.0);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Skip),
            "零位移 Position 帧应 Skip,实际 {o:?}"
        );
    }

    /// 混合压力:两种 scale 下把滚动/文本/勾选/焦点/打字/闪烁搅在一起,
    /// 每帧逐字节对拍(抓组合态里的搬移污染)
    #[test]
    fn blit_render_matches_full_render_mixed_op_sweep() {
        for scale in [1.0f32, 2.0] {
            let (doc, scroller, header, cb, input, _scope) = scrolly_doc();
            let (w, h_px) = ((420.0 * scale) as u32, (400.0 * scale) as u32);
            let mut h = BlitHarness::new(doc.clone(), w, h_px, scale);
            let mut checked = false;
            for step in 0..24 {
                match step % 8 {
                    0 => doc.set_scroll(scroller, 0.0, (step * 9) as f32),
                    1 => doc.set_text(header, &format!("滚动位置 {step}px")),
                    2 => {
                        checked = !checked;
                        doc.set_checked(cb, checked);
                    }
                    3 => {
                        doc.set_scroll(scroller, 0.0, (step * 9) as f32 + 0.4);
                        doc.set_text(header, &format!("第 {step} 步混合"));
                    }
                    4 => doc.focus(if step % 16 < 8 { cb } else { input }),
                    5 => doc.set_input_value(input, &format!("值 {step}")),
                    6 => {
                        doc.set_scroll(scroller, 0.0, (200 - step * 7) as f32);
                        doc.set_checked(cb, step % 3 == 0);
                    }
                    _ => doc.blur(),
                }
                let flip = step % 5 == 4;
                if flip {
                    crate::render::set_caret_visible(step % 10 < 5);
                }
                h.frame(flip);
            }
            crate::render::set_caret_visible(true);
            assert!(
                h.ctx.stats.blit >= 1,
                "混合流里至少该命中一次 blit(scale={scale}):{:?}",
                h.ctx.stats
            );
        }
    }

    /// 横向滚动容器:dx 位移的 blit 与露出条(纵向 thumb 不存在时轨道列损伤无害)
    #[test]
    fn blit_render_matches_full_render_on_horizontal_scroll() {
        let doc = Doc::new();
        let d = doc.clone();
        let (hs, _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| s.padding = 10.0.into());
            let hs = d.create_view();
            d.update_style(hs, |s| {
                // 容器必须定宽:align-items 缺省 Start 不拉伸,
                // 宽度 auto 会被 max-content 撑到内容那么宽,反而没了溢出
                s.width = Some(340.0);
                s.height = Some(80.0);
                s.overflow_x = sv_ui::Overflow::Scroll;
                s.direction = sv_ui::Direction::Row;
                s.gap = 8.0;
                s.bg = Some(sv_ui::Color::rgb(248, 250, 248));
            });
            d.append(root, hs);
            for i in 0..14 {
                let t = d.create_text(&format!("列 {i} 内容块"));
                // 定宽 + 不许压缩:Row 布局默认 flex-shrink 会把列挤进视口,
                // 内容不溢出就没有横向滚动可测
                d.update_style(t, |s| {
                    s.width = Some(90.0);
                    s.flex_shrink = 0.0;
                });
                d.append(hs, t);
            }
            hs
        });
        let mut h = BlitHarness::new(doc.clone(), 360, 140, 1.0);
        doc.set_scroll(hs, 21.0, 0.0);
        let o = h.frame(false);
        assert!(
            matches!(o, RenderOutcome::Partial { blits: 1, .. }),
            "横向整数滚动应走 blit,实际 {o:?}"
        );
        doc.set_scroll(hs, 5.0, 0.0);
        h.frame(false);
    }

    // PROBE(verifier GEOM_EPS): Measure 帧里亚 EPS(0.008 ≤ 0.01)的兄弟位移
    // 被 rect_close 判为"没动"→ 不收损伤。文本字形按物理像素取整
    // (paint.rs g.x.round()),0.496→0.504 跨半像素 → 整像素跳变;
    // View 填充边缘的 AA 覆盖度也随小数坐标变。若确实漏损伤,
    // BlitHarness 的逐字节对拍应当 panic。
    #[test]
    fn probe_sub_eps_measure_shift_stale_pixels() {
        let doc = Doc::new();
        let d = doc.clone();
        let (a, _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| {
                s.direction = sv_ui::Direction::Row;
            });
            let a = d.create_view();
            d.update_style(a, |s| {
                s.width = Some(100.496);
                s.height = Some(60.0);
                s.bg = Some(sv_ui::Color::rgb(200, 30, 30));
            });
            d.append(root, a);
            let b = d.create_view();
            d.update_style(b, |s| {
                s.width = Some(200.0);
                s.height = Some(60.0);
                s.bg = Some(sv_ui::Color::rgb(30, 30, 200));
            });
            d.append(root, b);
            let t = d.create_text("Hello subpixel world 0123456789");
            d.append(root, t);
            a
        });
        let mut h = BlitHarness::new(doc.clone(), 900, 200, 1.0);
        // Δwidth = 0.008 < GEOM_EPS=0.01:B 与 t 各右移 0.008,
        // Measure 差分应把它们当"没动"跳过
        doc.update_style(a, |s| s.width = Some(100.504));
        let o = h.frame(false);
        eprintln!("PROBE sub-eps measure outcome: {o:?}");
        assert!(
            matches!(o, RenderOutcome::Partial { .. }),
            "亚 EPS 位移帧应走 Partial(否则本探针测不到目标路径),实际 {o:?}"
        );
    }

    /// 评审 PoC #0/#5:定高盒子里的大字号文本,字形尾巴垂在 border-box
    /// 之外(绘制端对 overflow:Visible 不裁)。换色帧与滚动帧的损伤都必须
    /// 盖住尾巴 —— 墨迹模型不带纵向文本溢出时这两个都会红
    #[test]
    fn blit_render_matches_full_render_with_text_overflow_tails() {
        let doc = Doc::new();
        let d = doc.clone();
        let ((tall, scroller), _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| {
                s.padding = 12.0.into();
                s.gap = 10.0;
            });
            // 定高 24 大字号 40:约 25px 字形尾巴垂进下方的滚动区
            let tall = d.create_text("大字尾巴 gY");
            d.update_style(tall, |s| {
                s.height = Some(24.0);
                s.font_size = 40.0;
            });
            d.append(root, tall);
            let scroller = d.create_view();
            d.update_style(scroller, |s| {
                s.height = Some(200.0);
                s.overflow = sv_ui::Overflow::Scroll;
                s.gap = 6.0;
            });
            d.append(root, scroller);
            for i in 0..12 {
                let t = d.create_text(&format!("行 {i} 的内容,长一点确保有内容"));
                d.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
                d.append(scroller, t);
            }
            // 滚动区里也放一个定高小盒大字文本(Paint 帧损伤要盖尾巴)
            let inner_tall = d.create_text("内 gj");
            d.update_style(inner_tall, |s| {
                s.height = Some(20.0);
                s.font_size = 36.0;
            });
            d.append(scroller, inner_tall);
            (tall, scroller)
        });
        let mut h = BlitHarness::new(doc.clone(), 420, 420, 1.0);
        // 换色帧:尾巴的旧颜色必须被重画掉
        doc.update_style(tall, |s| s.fg = Some(sv_ui::Color::rgb(200, 30, 30)));
        h.frame(false);
        // 滚动帧:header 尾巴悬进视口,搬移必须被拒或尾巴区被补画
        doc.set_scroll(scroller, 0.0, 13.0);
        h.frame(false);
        doc.set_scroll(scroller, 0.0, 2.0);
        h.frame(false);
    }

    /// 评审 PoC #1/#6:父 View 的继承/分组绘制属性(fg 沿链继承、opacity
    /// 逐级相乘)变化时,损伤必须盖住**溢出到父盒之外的后代**
    #[test]
    fn damage_covers_inherited_group_props_on_overflowing_children() {
        let doc = Doc::new();
        let d = doc.clone();
        let ((parent, wrap_parent), _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| {
                s.padding = 10.0.into();
                s.gap = 30.0;
            });
            // 窄父 + NoWrap 长文本子:字形横向溢出父盒很远
            let parent = d.create_view();
            d.update_style(parent, |s| {
                s.width = Some(100.0);
                s.height = Some(30.0);
            });
            d.append(root, parent);
            let long = d.create_text("NoWrap overflowing text 0123456789 ABCDEFGH");
            d.append(parent, long);
            // 定高父 + 折行高子:纵向溢出
            let wrap_parent = d.create_view();
            d.update_style(wrap_parent, |s| {
                s.width = Some(120.0);
                s.height = Some(30.0);
            });
            d.append(root, wrap_parent);
            let tallc = d.create_text("折行的长文本内容会折出很多行来,远远高过定高的父容器盒子。");
            d.update_style(tallc, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
            d.append(wrap_parent, tallc);
            (parent, wrap_parent)
        });
        let mut h = BlitHarness::new(doc.clone(), 460, 260, 1.0);
        doc.update_style(parent, |s| s.opacity = 0.4);
        h.frame(false);
        doc.update_style(parent, |s| s.fg = Some(sv_ui::Color::rgb(30, 120, 30)));
        h.frame(false);
        doc.update_style(wrap_parent, |s| s.opacity = 0.5);
        h.frame(false);
        doc.update_style(wrap_parent, |s| s.opacity = 1.0);
        h.frame(false);
    }

    /// 评审 #3/#7/#11 + #16:嵌套滚动 —— 外层滚动会把内层(以及自己)的
    /// 半透明 thumb 一起搬走;内层单独滚、双双同滚也都要逐字节对
    #[test]
    fn blit_render_matches_full_render_with_nested_scrollers() {
        let doc = Doc::new();
        let d = doc.clone();
        let ((outer, inner_sc), _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| s.padding = 10.0.into());
            let outer = d.create_view();
            d.update_style(outer, |s| {
                s.height = Some(220.0);
                s.overflow = sv_ui::Overflow::Scroll;
                s.gap = 8.0;
                s.bg = Some(sv_ui::Color::rgb(250, 250, 252));
            });
            d.append(root, outer);
            for i in 0..4 {
                let t = d.create_text(&format!("外层第 {i} 段,折行的长文本让外层有得滚。"));
                d.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
                d.append(outer, t);
            }
            // 内层纵向滚动区(有自己的 thumb)
            let inner_sc = d.create_view();
            d.update_style(inner_sc, |s| {
                s.height = Some(90.0);
                s.overflow = sv_ui::Overflow::Scroll;
                s.gap = 4.0;
            });
            d.append(outer, inner_sc);
            for i in 0..10 {
                let t = d.create_text(&format!("内层行 {i}"));
                d.append(inner_sc, t);
            }
            for i in 4..8 {
                let t = d.create_text(&format!("外层第 {i} 段,继续加长内容。"));
                d.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
                d.append(outer, t);
            }
            (outer, inner_sc)
        });
        let mut h = BlitHarness::new(doc.clone(), 400, 300, 1.0);
        doc.set_scroll(inner_sc, 0.0, 7.0); // 内层单独滚
        h.frame(false);
        doc.set_scroll(outer, 0.0, 15.0); // 外层滚(内层 thumb 在搬移区里)
        h.frame(false);
        doc.set_scroll(outer, 0.0, 30.0);
        doc.set_scroll(inner_sc, 0.0, 14.0); // 双双同滚
        h.frame(false);
        doc.set_scroll(outer, 0.0, 0.0);
        h.frame(false);
    }

    /// 评审 #2:NoWrap↔Wrap 切换帧 —— 旧帧真实画过的溢出字形,墨迹必须按
    /// **旧帧当时的样式**估(快照存的 ink),拿新样式估会漏掉
    #[test]
    fn damage_covers_wrap_toggle_ink_change() {
        let doc = Doc::new();
        let d = doc.clone();
        let (t, _scope) = create_root(move || {
            let root = d.root();
            d.update_style(root, |s| s.padding = 10.0.into());
            let t = d.create_text("这是一段挺长的文本内容 toggling wrap 0123456789");
            d.update_style(t, |s| s.width = Some(120.0));
            d.append(root, t);
            t
        });
        let mut h = BlitHarness::new(doc.clone(), 420, 160, 1.0);
        doc.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
        h.frame(false);
        doc.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::NoWrap);
        h.frame(false);
        doc.update_style(t, |s| s.text_wrap = sv_ui::TextWrap::Wrap);
        h.frame(false);
    }

    /// 焦点环金样:**键盘可见性下**获焦节点绘制后应多出一条外扩 2px 的
    /// StrokeRect,失焦后命令流回到原样;指针获焦(focus_visible=false)
    /// 不画环(`:focus-visible` 语义,实机清单 A1)
    #[test]
    fn recording_painter_focus_ring_golden() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let btn = doc.create_button("确定");
            doc.append(doc.root(), btn);
            doc.update_style(btn, |s| {
                s.padding = 8.0.into();
                s.bg = Some(sv_ui::Color::rgb(60, 120, 255));
            });
        });
        let placed = layout_tree(&doc, 200.0, 100.0);
        let mut plain = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut plain, 1.0);

        // 指针语义获焦(focus_visible 缺省 false):不画环
        doc.focus_next();
        let mut ptr_focused = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut ptr_focused, 1.0);
        assert_eq!(
            ptr_focused.cmds, plain.cmds,
            "指针获焦(focus_visible=false)不应画焦点环"
        );

        doc.set_focus_visible(true); // 键盘导航语义
        let mut focused = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut focused, 1.0);
        assert_eq!(
            focused.cmds.len(),
            plain.cmds.len() + 1,
            "获焦应只多一条焦点环命令"
        );
        let ring = focused.cmds.last().unwrap();
        let btn_place = placed.iter().find(|p| doc.focusable(p.id)).unwrap();
        match ring {
            PaintCmd::StrokeRect {
                x, y, w, h, width, ..
            } => {
                assert_eq!(*width, 2, "焦点环宽 2px");
                assert_eq!(*x, (btn_place.rect.x - 2.0) as i32, "外扩 2px");
                assert_eq!(*y, (btn_place.rect.y - 2.0) as i32);
                assert_eq!(*w, (btn_place.rect.w + 4.0) as i32);
                assert_eq!(*h, (btn_place.rect.h + 4.0) as i32);
            }
            other => panic!("最后一条应是焦点环 StrokeRect:{other:?}"),
        }

        doc.blur();
        let mut blurred = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut blurred, 1.0);
        assert_eq!(blurred.cmds, plain.cmds, "失焦后命令流应回到无环原样");
    }

    /// 把命令流压成"形状":连续的 `Glyphs` **合并成一项**,并返回字形总数。
    ///
    /// # 为什么金样不能写死 glyph run 的条数
    ///
    /// **run 的条数是字体 fallback 的产物,不是渲染契约。** 同一段文本在字体
    /// 覆盖不同的机器上会被拆成不同数量的 run —— 这正是 `mixed_cjk_fallback_no_notdef`
    /// 在测的那件事,也是 P0"run 级带字体身份"载体存在的理由。
    ///
    /// 踩过:`input_paint_golden` 原来断言 placeholder "请输入" 恰好一条 `Glyphs`。
    /// 本机(Windows)一条,**CI 的 Windows 跑道上是两条**(2 字形 + 1 字形,
    /// 两个不同 font_key)—— 于是这条金样在别人的机器上必然红,而它想守的
    /// "底/边 → 裁剪 → 字形 → 收剪"这个结构其实一点没变。
    ///
    /// 同一个测试里的预编辑那一段本来就是**求和**写的(`glyphs == 5`),
    /// 这里只是把前两段拉齐到同一种写法。
    fn cmd_shape(cmds: &[PaintCmd]) -> (Vec<&'static str>, usize) {
        let mut shape: Vec<&'static str> = Vec::new();
        let mut glyphs = 0usize;
        for c in cmds {
            let tag = match c {
                PaintCmd::FillRect { .. } => "fill",
                PaintCmd::StrokeRect { .. } => "stroke",
                PaintCmd::PushClip { .. } => "clip",
                PaintCmd::PopClip => "unclip",
                PaintCmd::Glyphs { count, .. } => {
                    glyphs += *count;
                    "glyphs"
                }
                PaintCmd::Path { .. } => "path",
                PaintCmd::StrokePath { .. } => "strokepath",
                PaintCmd::Image { .. } => "image",
                PaintCmd::Shadow { .. } => "shadow",
            };
            // 连续的 glyphs 只记一次:条数由 fallback 决定,不进形状
            if !(tag == "glyphs" && shape.last() == Some(&"glyphs")) {
                shape.push(tag);
            }
        }
        (shape, glyphs)
    }

    /// TextInput 金样:焦点框命令流 = 默认底/边 → PushClip → Glyphs(值)→
    /// 光标矩形 → PopClip;失焦无光标;选区时多一条高亮矩形
    #[test]
    fn input_paint_golden() {
        use sv_ui::{Caret, EditOp, apply_edit};
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let input = doc.create_text_input();
            doc.append(doc.root(), input);
            doc.set_placeholder(input, "请输入");
        });
        let input = doc.read(|inner| inner.nodes[inner.root].children[0]);
        let placed = layout_tree(&doc, 480.0, 100.0);

        // 未获焦 + 空值:底/边 + 裁剪内 placeholder 字形,无光标
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec, 1.0);
        let (shape, glyphs) = cmd_shape(&rec.cmds);
        assert_eq!(
            shape,
            ["fill", "stroke", "clip", "glyphs", "unclip"],
            "未获焦空值命令流:{:?}",
            rec.cmds
        );
        assert_eq!(glyphs, 3, "placeholder「请输入」三个字形:{:?}", rec.cmds);

        // 获焦 + 键入 + 选区:多出选区矩形与光标,外加默认焦点环
        // (环只在 focus_visible=true 键盘语义下画,金样显式置真)
        doc.focus(input);
        doc.set_focus_visible(true);
        apply_edit(&doc, input, EditOp::InsertStr("你好".into()));
        apply_edit(&doc, input, EditOp::Move(Caret::Left, true)); // Shift+Left 选"好"
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec, 1.0);
        let (shape, glyphs) = cmd_shape(&rec.cmds);
        assert_eq!(
            shape,
            [
                "fill",   // 默认底
                "stroke", // 默认边
                "clip", "fill", // 选区高亮
                "glyphs", "fill", // 光标
                "unclip", "stroke", // 默认焦点环
            ],
            "获焦选区命令流:{:?}",
            rec.cmds
        );
        assert_eq!(glyphs, 2, "值「你好」两个字形:{:?}", rec.cmds);
        // 焦点环的宽度是契约的一部分,单独钉住(形状比对看不见它)
        assert!(
            matches!(rec.cmds.last(), Some(PaintCmd::StrokeRect { width: 2, .. })),
            "最后一条应是宽 2 的焦点环:{:?}",
            rec.cmds
        );

        // 预编辑:组合文本上屏前可见(字形数=值2+预编辑2),带 2px 下划线
        sv_ui::handle_ime(
            &doc,
            input,
            sv_ui::ImeEvent::Preedit("shi".into(), Some((3, 3))),
        );
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &placed, &mut rec, 1.0);
        let glyphs: usize = rec
            .cmds
            .iter()
            .filter_map(|c| match c {
                PaintCmd::Glyphs { count, .. } => Some(*count),
                _ => None,
            })
            .sum();
        assert_eq!(glyphs, 5, "显示串应为 值(2) + 预编辑(shi=3):{:?}", rec.cmds);
    }

    /// 光标几何互逆:任意 char 边界 caret_x → caret_index_at 回到原位;
    /// caret_x 单调不减。P3 起两者都出自 Parley 的同一次单行排版
    #[test]
    fn caret_geometry_roundtrip() {
        let text = "a你b好c!";
        let px = 16.0;
        let mut last = -1.0f32;
        for (i, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let x = caret_x(text, px, i);
            assert!(x >= last, "caret_x 应单调:{i}");
            last = x;
            assert_eq!(
                caret_index_at(text, px, x + 0.1),
                i,
                "caret_x({i}) 处点击应回到 {i}"
            );
        }
        // 远超行尾 → 末尾;负数 → 0
        assert_eq!(caret_index_at(text, px, 10_000.0), text.len());
        assert_eq!(caret_index_at(text, px, -5.0), 0);
        // 空串退化:光标恒 0
        assert_eq!(caret_x("", px, 0), 0.0);
        assert_eq!(caret_index_at("", px, 12.0), 0);
    }

    /// 光标 x 现在带 shaping:CJK/Latin 混排下不再是"逐字 advance 求和",
    /// 且与实际绘制的 glyph run 起点对齐(画/点同源的最小可观测证据)
    #[test]
    fn caret_x_follows_shaped_runs() {
        let text = "AV你好";
        let px = 32.0;
        // 末尾光标 == 整串排版宽(fallback 换字体后仍成立)
        let (w, _) = crate::text::measure(text, px, None);
        assert!(
            (caret_x(text, px, text.len()) - w).abs() < 0.5,
            "末尾光标应落在排版宽处:{} vs {w}",
            caret_x(text, px, text.len())
        );
        // 每个 CJK 字起点应与该处 shaping 出的字形 x 对齐(±0.5px)
        let runs = crate::text::shape(text, px, None, sv_ui::TextAlign::Left, 0.0, 0.0, 1.0);
        let xs: Vec<f32> = runs
            .iter()
            .flat_map(|r| r.glyphs.iter().map(|g| g.x))
            .collect();
        let cx = caret_x(text, px, 2); // "你" 起点
        assert!(
            xs.iter().any(|x| (x - cx).abs() < 0.5),
            "光标 x={cx} 应命中某个字形起点:{xs:?}"
        );
    }

    /// 选区矩形:覆盖选中区间、区间为空时无矩形
    #[test]
    fn selection_rects_cover_range() {
        let text = "hello 世界";
        let px = 16.0;
        assert!(selection_rects(text, px, 3, 3).is_empty(), "空选区无矩形");
        let rects = selection_rects(text, px, 0, text.len());
        assert!(!rects.is_empty());
        let (x0, w) = (rects[0].0, rects.iter().map(|r| r.2).sum::<f32>());
        let (tw, _) = crate::text::measure(text, px, None);
        assert!(
            x0 <= 0.5 && (w - tw).abs() < 1.0,
            "全选矩形应覆盖整串:{rects:?}"
        );
    }

    /// a11y 档 B:滚动与弹层语义。**只用树里确实存在的信息**——
    /// 可不可滚看 overflow,弹层角色看层与 modal 位,都不猜
    #[test]
    fn a11y_scroll_and_overlay_semantics() {
        use accesskit::{Action, Role};
        let (doc, container, _rows) = scroll_doc();
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let update = build_tree_update(&doc, &layout.placed, 1.0);
        let nid = |v: sv_ui::ViewId| accesskit::NodeId(sv_ui::view_id_ffi(v));
        let node = |v: sv_ui::ViewId| {
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == nid(v))
                .map(|(_, n)| n.clone())
                .expect("语义树应含该节点")
        };

        let c = node(container);
        assert_eq!(c.role(), Role::ScrollView, "可滚容器应报 ScrollView");
        assert_eq!(c.scroll_y(), Some(0.0));
        assert!(c.supports_action(Action::ScrollDown), "AT 应能要求滚动");
        assert!(c.clips_children(), "裁剪容器应报 clips_children");

        // AT 请求滚动 → 走与滚轮同一条写入口
        assert!(dispatch_action(&doc, Action::ScrollDown, nid(container)));
        assert!(doc.scroll_of(container).1 > 0.0, "ScrollDown 应推动偏移");
        let before = doc.scroll_of(container).1;
        dispatch_action(&doc, Action::ScrollUp, nid(container));
        assert!(doc.scroll_of(container).1 < before, "ScrollUp 应回滚");
        // 钳到 0,不会变负
        for _ in 0..10 {
            dispatch_action(&doc, Action::ScrollUp, nid(container));
        }
        assert_eq!(doc.scroll_of(container).1, 0.0);

        // 多行输入报 MultilineTextInput(单行仍是 TextInput)
        let ta = doc.create_text_input();
        doc.append(doc.root(), ta);
        doc.set_multiline(ta, true, 3);
        let input = doc.create_text_input();
        doc.append(doc.root(), input);
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let update = build_tree_update(&doc, &layout.placed, 1.0);
        let role_of = |v: sv_ui::ViewId| {
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == nid(v))
                .map(|(_, n)| n.role())
                .unwrap()
        };
        assert_eq!(role_of(ta), Role::MultilineTextInput);
        assert_eq!(role_of(input), Role::TextInput);

        // 弹层角色出自层与 modal 位(树里就有,不是猜的)
        use sv_ui::{Anchor, OverlayLayer, OverlayOpts, overlay_block};
        let doc2 = Doc::new();
        let (_, _scope) = create_root(|| {
            let modal = sv_reactive::state(true);
            overlay_block(
                &doc2,
                move || modal.get(),
                move || Anchor::WindowCenter,
                OverlayOpts {
                    modal: true,
                    ..OverlayOpts::default()
                },
                |d, root| {
                    let t = d.create_text("对话框");
                    d.append(root, t);
                },
            );
            let menu = sv_reactive::state(true);
            overlay_block(
                &doc2,
                move || menu.get(),
                move || Anchor::Point(10.0, 10.0),
                OverlayOpts::default(),
                |d, root| {
                    let t = d.create_text("菜单项");
                    d.append(root, t);
                },
            );
            let tip = sv_reactive::state(true);
            overlay_block(
                &doc2,
                move || tip.get(),
                move || Anchor::Point(20.0, 20.0),
                OverlayOpts {
                    layer: OverlayLayer::Tooltip,
                    ..OverlayOpts::default()
                },
                |d, root| {
                    let t = d.create_text("提示");
                    d.append(root, t);
                },
            );
        });
        let layout2 = layout_tree_full(&doc2, 480.0, 400.0);
        let update2 = build_tree_update(&doc2, &layout2.placed, 1.0);
        let roots: Vec<sv_ui::ViewId> =
            doc2.read(|inner| inner.overlays.iter().map(|e| e.root).collect());
        let role2 = |v: sv_ui::ViewId| {
            update2
                .nodes
                .iter()
                .find(|(id, _)| *id == nid(v))
                .map(|(_, n)| n.role())
                .expect("弹层根应在语义树里")
        };
        let roles: Vec<Role> = roots.iter().map(|r| role2(*r)).collect();
        assert!(
            roles.contains(&Role::Dialog),
            "modal 弹层应报 Dialog:{roles:?}"
        );
        assert!(
            roles.contains(&Role::Menu),
            "非模态 Popup 应报 Menu:{roles:?}"
        );
        assert!(
            roles.contains(&Role::Tooltip),
            "Tooltip 层应报 Tooltip:{roles:?}"
        );
    }

    /// P6 增量语义树(调研 24 §5 验收名 `a11y_update_only_dirty_nodes`):
    /// 首次全量,之后**只推内容真变了的节点**。全量推会让屏幕阅读器把整棵树
    /// 重扫一遍——一次键入本该只动一个节点
    #[test]
    fn a11y_update_only_dirty_nodes() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            for label in ["甲", "乙", "丙"] {
                let t = doc.create_text(label);
                doc.append(doc.root(), t);
            }
            let b = doc.create_button("确定");
            doc.append(doc.root(), b);
            doc.set_on_click(b, || {});
        });
        let placed = layout_tree(&doc, 480.0, 400.0);
        let ids: Vec<sv_ui::ViewId> = doc.read(|inner| inner.nodes[inner.root].children.clone());
        let nid = |v: sv_ui::ViewId| accesskit::NodeId(sv_ui::view_id_ffi(v));

        let mut cache = A11yCache::default();
        let first = incremental_tree_update(&mut cache, &doc, &placed, 1.0);
        assert_eq!(first.nodes.len(), 5, "首次应全量(root + 4 子)");
        assert!(first.tree.is_some(), "首次必须带 Tree");

        // 没变:零节点(focus 仍必填)
        let idle = incremental_tree_update(&mut cache, &doc, &placed, 1.0);
        assert!(
            idle.nodes.is_empty(),
            "无变化不该推任何节点:{:?}",
            idle.nodes.len()
        );
        assert!(idle.tree.is_none(), "Tree 只在首次带");
        assert_eq!(idle.focus, nid(doc.read(|i| i.root)));

        // 改一个文本 → 只推那一个
        doc.set_text(ids[1], "乙乙");
        let one = incremental_tree_update(&mut cache, &doc, &placed, 1.0);
        assert_eq!(one.nodes.len(), 1, "只该推改动的那个节点");
        assert_eq!(one.nodes[0].0, nid(ids[1]));
        assert_eq!(one.nodes[0].1.label(), Some("乙乙"));

        // 焦点变化不改节点内容 → 零节点,但 focus 字段跟上
        doc.focus(ids[3]);
        let f = incremental_tree_update(&mut cache, &doc, &placed, 1.0);
        assert!(f.nodes.is_empty(), "只改焦点不该重推节点");
        assert_eq!(f.focus, nid(ids[3]));

        // 删一个节点:父的 children 变了 → 推父(被删的不必显式上报)
        doc.remove(ids[0]);
        let placed2 = layout_tree(&doc, 480.0, 400.0);
        let del = incremental_tree_update(&mut cache, &doc, &placed2, 1.0);
        let root_id = nid(doc.read(|i| i.root));
        assert!(
            del.nodes.iter().any(|(id, _)| *id == root_id),
            "父节点 children 变了应被推:{:?}",
            del.nodes.len()
        );
        assert!(
            !del.nodes.iter().any(|(id, _)| *id == nid(ids[0])),
            "被删节点不该出现在更新里"
        );
    }

    /// ADR-6 帧对齐在场景树上的可观测契约(渲染壳侧,零窗口):
    /// 写 signal 只催帧、不改树;帧前 `tick`(paint 的第一段)后树才更新
    #[test]
    fn frame_aligned_tree_updates_only_at_frame() {
        let doc = Doc::new();
        let label = std::cell::RefCell::new(None);
        let (_, _scope) = create_root(|| {
            let text = sv_reactive::state(String::from("旧"));
            let t = doc.create_text("");
            doc.append(doc.root(), t);
            sv_ui::bind_text(&doc, t, move || text.get());
            *label.borrow_mut() = Some(text);
        });
        let text = label.borrow().unwrap();
        let node_text = || doc.read(|inner| inner.nodes[inner.root].children[0]);
        let read = || doc.read(|inner| inner.nodes[node_text()].text.clone());
        assert_eq!(read(), "旧");

        // 渲染壳在 resumed 里做的事:把"催帧"接到 request_redraw
        let wakes = std::rc::Rc::new(std::cell::Cell::new(0));
        let w = wakes.clone();
        sv_reactive::set_frame_scheduler(move || w.set(w.get() + 1));

        let v0 = doc.version();
        text.set("新".into());
        text.set("更新".into());
        assert_eq!(read(), "旧", "帧对齐下写入不该当场改树");
        assert_eq!(doc.version(), v0, "树没动,版本号也不该动");
        assert_eq!(wakes.get(), 1, "连写两次只催一帧");

        // paint() 的第一段
        sv_reactive::tick();
        assert_eq!(read(), "更新", "帧前冲刷后树才更新");
        assert!(doc.version() > v0, "树变了,版本号该 bump(触发重绘)");
        sv_reactive::clear_frame_scheduler();
    }

    /// 去 panic 门禁(R4,调研 25 §3.4):事件循环/呈现层(lib.rs 非测试段)
    /// 不许有 `expect`/`unwrap`/`panic!`——那里的失败全部来自运行时环境
    /// (窗口系统、合成器、GPU),必须走 [`ShellError`] 或丢帧降级。
    /// 其余文件保留的 expect 只允许是"自证不变量"(taffy 自建树取回、
    /// 字体注册表键):不依赖外部环境,触发即本仓库的 bug。
    #[test]
    fn shell_panics_are_invariants_only() {
        let src = include_str!("lib.rs");
        let non_test = src
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(src);
        let offenders: Vec<&str> = non_test
            .lines()
            .filter(|l| {
                let code = l.trim_start();
                !code.starts_with("//")
                    && !code.starts_with("///")
                    && (code.contains(".expect(")
                        || code.contains(".unwrap()")
                        || code.contains("panic!("))
            })
            .collect();
        assert!(
            offenders.is_empty(),
            "呈现层不许 panic,请改走 ShellError 或丢帧降级:{offenders:#?}"
        );
        // 不变量白名单:剩下的 expect 集中在这两处,数量变化需连同理由一起改
        let invariant_files = [
            ("render.rs", include_str!("render.rs")),
            ("text.rs", include_str!("text.rs")),
        ];
        for (name, src) in invariant_files {
            let head = src
                .split_once("#[cfg(test)]")
                .map(|(h, _)| h)
                .unwrap_or(src);
            for l in head.lines() {
                let code = l.trim_start();
                if code.starts_with("//") {
                    continue;
                }
                assert!(
                    !code.contains(".unwrap()") && !code.contains("panic!("),
                    "{name} 里只允许带解释的 expect(不变量),不允许裸 unwrap/panic!:{l}"
                );
            }
        }
    }

    /// 多行 textarea:高度按 rows 算、文本按内容宽折行、光标带行号、
    /// 点第二行命中第二行、↑/↓ 按视觉行走
    #[test]
    fn textarea_multiline_geometry() {
        use sv_ui::{EditOp, apply_edit};
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let ta = doc.create_text_input();
            doc.append(doc.root(), ta);
            doc.update_style(ta, |s| s.width = Some(160.0));
            doc.set_multiline(ta, true, 4);
        });
        let ta = doc.read(|inner| inner.nodes[inner.root].children[0]);
        let placed = layout_tree(&doc, 480.0, 400.0);
        let p = *placed.iter().find(|pp| pp.id == ta).unwrap();

        // 布局高 = 4 行(单行输入是 1 行高)
        let line_h = crate::text::line_height(16.0);
        assert!(
            (p.rect.h - line_h * 4.0).abs() < 1.0,
            "rows=4 的高应是 4 行:{} vs {}",
            p.rect.h,
            line_h * 4.0
        );

        // 硬换行 → 光标 y 落到第二行
        apply_edit(
            &doc,
            ta,
            EditOp::InsertStr(
                "ab
cd"
                .into(),
            ),
        );
        let (x1, y1, h1) = crate::text::caret_rect(
            "ab
cd",
            16.0,
            Some(160.0),
            2,
        );
        let (x2, y2, _) = crate::text::caret_rect(
            "ab
cd",
            16.0,
            Some(160.0),
            3,
        );
        assert!(y2 > y1, "换行后光标应下移一行:{y1} → {y2}");
        assert!(x2 < x1, "新行光标应回到行首:{x1} → {x2}");
        assert!(h1 > 0.0);

        // 点第二行:命中第二行的字节(不再恒落在第一行)
        let bw = 0.0;
        let text_y = p.rect.y + bw;
        let hit = input_caret_at(&doc, &p, p.rect.x + 1.0, text_y + y2 + h1 * 0.5);
        assert!(hit >= 3, "点第二行应命中换行符之后:{hit}");

        // ↑/↓ 按视觉行走
        doc.set_caret(ta, 4, false); // 第二行中间
        let up = input_caret_line_move(&doc, &p, false).expect("多行应支持上下移动");
        assert!(up <= 2, "↑ 应回到第一行:{up}");
        doc.set_caret(ta, up, false);
        let down = input_caret_line_move(&doc, &p, true).expect("多行应支持上下移动");
        assert!(down >= 3, "↓ 应回到第二行:{down}");

        // 单行输入不参与行移动(方向键留给导航段)
        let input = doc.create_text_input();
        doc.append(doc.root(), input);
        let placed = layout_tree(&doc, 480.0, 400.0);
        let pi = *placed.iter().find(|pp| pp.id == input).unwrap();
        assert!(input_caret_line_move(&doc, &pi, true).is_none());
    }

    /// 溢出输入框的点击命中:文本被光标跟随推左后,点右端应落在串尾附近
    /// (P3 前 `input_caret_at` 忽略滚移,长文本点哪都偏到左边)
    #[test]
    fn click_hits_scrolled_text() {
        use sv_ui::{Caret, EditOp, apply_edit};
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let input = doc.create_text_input();
            doc.append(doc.root(), input);
            doc.update_style(input, |s| s.width = Some(120.0));
        });
        let input = doc.read(|inner| inner.nodes[inner.root].children[0]);
        let text = "abcdefghijklmnopqrstuvwxyz0123456789";
        apply_edit(&doc, input, EditOp::InsertStr(text.into()));
        apply_edit(&doc, input, EditOp::Move(Caret::End, false));
        let placed = layout_tree(&doc, 480.0, 100.0);
        let p = *placed.iter().find(|p| p.id == input).unwrap();

        // 光标在末尾 → 已滚到最右;点内容区右缘应命中串尾附近
        let right = p.rect.x + p.rect.w - 4.0;
        let hit = input_caret_at(&doc, &p, right, p.rect.y);
        assert!(
            hit >= text.len() - 2,
            "右缘点击应命中串尾附近,得到 {hit}/{}",
            text.len()
        );
        // 回到串首(滚移归零)后,同一 x 命中的是可见窗口内的字符,不再是串尾
        apply_edit(&doc, input, EditOp::Move(Caret::Home, false));
        let hit0 = input_caret_at(&doc, &p, right, p.rect.y);
        assert!(hit0 < hit, "滚移归零后同一坐标应命中更靠前的字符:{hit0}");
    }

    /// IME 光标区域上报:随键入右移、随 HiDPI 缩放、无焦点输入框时为 None
    #[test]
    fn ime_cursor_area_tracks_caret() {
        use sv_ui::{EditOp, apply_edit};
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let input = doc.create_text_input();
            doc.append(doc.root(), input);
        });
        let input = doc.read(|inner| inner.nodes[inner.root].children[0]);
        let placed = layout_tree(&doc, 480.0, 100.0);

        assert!(
            ime_caret_rect(&doc, &placed, 1.0).is_none(),
            "无焦点时不应上报光标区域"
        );
        doc.focus(input);
        let (x0, _, _, h) = ime_caret_rect(&doc, &placed, 1.0).unwrap();
        apply_edit(&doc, input, EditOp::InsertStr("你好".into()));
        let (x1, _, _, _) = ime_caret_rect(&doc, &placed, 1.0).unwrap();
        assert!(x1 > x0, "键入后光标区域应右移:{x0} → {x1}");
        assert!(h > 0.0);
        // HiDPI:2x 缩放下 x 坐标同步放大
        let (x2, _, _, _) = ime_caret_rect(&doc, &placed, 2.0).unwrap();
        assert!(
            (x2 - x1 * 2.0).abs() < 2.0,
            "2x 缩放光标 x 应约为 1x 的两倍:{x1} vs {x2}"
        );
    }

    /// 建一个 200 高的滚动容器,内放 10 行 40 高 → 内容 400,max_y = 240
    /// (padding 20×2 → 内区 160)
    fn scroll_doc() -> (Doc, sv_ui::ViewId, Vec<sv_ui::ViewId>) {
        let doc = Doc::new();
        let mut rows = Vec::new();
        let container = doc.create_view();
        doc.append(doc.root(), container);
        doc.update_style(container, |s| {
            s.overflow = sv_ui::Overflow::Scroll;
            s.width = Some(300.0);
            s.height = Some(200.0);
            s.padding = 20.0.into();
        });
        for i in 0..10 {
            let row = doc.create_view();
            doc.update_style(row, |s| s.height = Some(40.0));
            let t = doc.create_text(&format!("行 {i}"));
            doc.append(row, t);
            doc.append(container, row);
            rows.push(row);
        }
        (doc, container, rows)
    }

    /// S6 平滑滚动(R2 档 B):滚轮给的是目标,偏移由动画通道逐帧逼近;
    /// 连续滚要在**目标**上累加,否则快滚会越滚越慢
    #[test]
    fn smooth_scroll_animates_to_target() {
        let (doc, container, _rows) = scroll_doc();
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let a = *layout
            .scroll_areas
            .iter()
            .find(|a| a.id == container)
            .unwrap();
        let (cx, cy) = (a.viewport.x + 10.0, a.viewport.y + 10.0);

        // 平滑:一次滚轮不立刻到位
        route_wheel_with(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            cx,
            cy,
            0.0,
            40.0,
            true,
        );
        assert_eq!(doc.scroll_of(container).1, 0.0, "平滑模式下当帧不该跳到位");
        assert_eq!(
            sv_ui::anim::scroll_y_target(&doc, container),
            40.0,
            "目标应已就位"
        );

        // 逐帧逼近:中途在两端之间,收尾精确等于目标
        assert!(sv_ui::anim::pump(0.0));
        assert!(sv_ui::anim::pump(70.0));
        let mid = doc.scroll_of(container).1;
        assert!(mid > 0.0 && mid < 40.0, "中途应在两端之间:{mid}");
        assert!(!sv_ui::anim::pump(500.0), "超时应完成出队");
        assert_eq!(doc.scroll_of(container).1, 40.0, "收尾应精确落在目标");

        // 连续滚:在目标上累加(而不是在当前帧位置上)
        route_wheel_with(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            cx,
            cy,
            0.0,
            40.0,
            true,
        );
        sv_ui::anim::pump(1000.0); // 只推一点点
        route_wheel_with(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            cx,
            cy,
            0.0,
            40.0,
            true,
        );
        assert_eq!(
            sv_ui::anim::scroll_y_target(&doc, container),
            120.0,
            "第二次滚轮应叠在目标上,而不是叠在落后的当前位置上"
        );

        // 非平滑(触摸板 PixelDelta):当帧直接到位
        let (doc2, c2, _r2) = scroll_doc();
        let l2 = layout_tree_full(&doc2, 480.0, 400.0);
        route_wheel_with(
            &doc2,
            &l2.placed,
            &l2.scroll_areas,
            cx,
            cy,
            0.0,
            30.0,
            false,
        );
        assert_eq!(doc2.scroll_of(c2).1, 30.0, "非平滑应直接写偏移");
    }

    /// R2 档 B:overflow 按轴拆分。"横向裁掉、纵向滚"是最常见的组合,
    /// 过去只有一个 overflow 字段,横向也会跟着可滚
    #[test]
    fn overflow_axis_split() {
        let doc = Doc::new();
        let container = doc.create_view();
        doc.append(doc.root(), container);
        doc.update_style(container, |s| {
            s.overflow = sv_ui::Overflow::Scroll; // 纵向滚
            s.overflow_x = sv_ui::Overflow::Hidden; // 横向裁
            s.width = Some(200.0);
            s.height = Some(100.0);
        });
        // 内容比容器又宽又高
        let wide = doc.create_view();
        doc.update_style(wide, |s| {
            s.width = Some(600.0);
            s.height = Some(400.0);
        });
        doc.append(container, wide);

        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let a = layout
            .scroll_areas
            .iter()
            .find(|a| a.id == container)
            .expect("纵向可滚 → 应有滚动区");
        assert!(a.max.1 > 0.0, "纵向应可滚:{:?}", a.max);
        assert_eq!(a.max.0, 0.0, "横向 hidden 不该给出滚动范围:{:?}", a.max);

        // 滚轮:纵向消费,横向因为无范围而不动
        let (cx, cy) = (a.viewport.x + 10.0, a.viewport.y + 10.0);
        assert!(
            route_wheel(
                &doc,
                &layout.placed,
                &layout.scroll_areas,
                cx,
                cy,
                0.0,
                50.0
            )
            .is_some(),
            "纵向滚轮应被消费"
        );
        let before = doc.scroll_of(container).0;
        route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            cx,
            cy,
            50.0,
            0.0,
        );
        assert_eq!(doc.scroll_of(container).0, before, "横向 hidden 不该被推动");

        // 两轴都 hidden:只裁不滚,连滚动区都不该产生
        doc.update_style(container, |s| s.overflow = sv_ui::Overflow::Hidden);
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        assert!(
            !layout.scroll_areas.iter().any(|a| a.id == container),
            "都 hidden 不该有滚动区"
        );
        assert!(
            layout
                .placed
                .iter()
                .any(|p| p.id == wide && p.clip.is_some()),
            "hidden 仍然要裁剪"
        );
    }

    #[test]
    fn scroll_offset_shifts_children_and_clamps() {
        let (doc, container, rows) = scroll_doc();
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let a = layout
            .scroll_areas
            .iter()
            .find(|a| a.id == container)
            .expect("应产出滚动区元数据");
        // taffy/CSS 口径:scrollable overflow 含容器 padding(400 + 20×2)
        assert_eq!(a.content.1, 440.0, "内容高 = 10 行 × 40 + padding 40");
        assert_eq!(a.max.1, 240.0, "max = scroll_height = 440 − 200");

        let row0_y = |placed: &[Placed]| {
            placed
                .iter()
                .find(|p| p.id == rows[0])
                .map(|p| p.rect.y)
                .unwrap()
        };
        let y_before = row0_y(&layout.placed);
        doc.set_scroll(container, 0.0, 100.0);
        let layout2 = layout_tree_full(&doc, 480.0, 400.0);
        assert_eq!(
            row0_y(&layout2.placed),
            y_before - 100.0,
            "滚动 100 应把子行上移 100"
        );
        // 布局期钳制:超出 max 的 offset 不产生额外平移
        doc.set_scroll(container, 0.0, 9999.0);
        let layout3 = layout_tree_full(&doc, 480.0, 400.0);
        assert_eq!(row0_y(&layout3.placed), y_before - 240.0);
        // 子行携带裁剪矩形 = 容器 border-box
        let p = layout3.placed.iter().find(|p| p.id == rows[0]).unwrap();
        assert!(p.clip.is_some() && p.clip_depth == 1);
    }

    #[test]
    fn clipped_child_not_hit() {
        let (doc, container, rows) = scroll_doc();
        for r in &rows {
            doc.set_on_click(*r, || {});
        }
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        // 行 8 在视口(高 200)外
        let p8 = layout.placed.iter().find(|p| p.id == rows[8]).unwrap();
        let (cx, cy) = (p8.rect.x + p8.rect.w / 2.0, p8.rect.y + p8.rect.h / 2.0);
        assert!(
            hit_click_target(&doc, &layout.placed, cx, cy).is_none()
                || hit_click_target(&doc, &layout.placed, cx, cy) != Some(rows[8]),
            "视口外的行不应命中"
        );
        // 滚到底后行 8 进入视口,可命中
        doc.set_scroll(container, 0.0, 240.0);
        let layout2 = layout_tree_full(&doc, 480.0, 400.0);
        let p8 = layout2.placed.iter().find(|p| p.id == rows[8]).unwrap();
        let (cx, cy) = (p8.rect.x + p8.rect.w / 2.0, p8.rect.y + p8.rect.h / 2.0);
        assert_eq!(
            hit_click_target(&doc, &layout2.placed, cx, cy),
            Some(rows[8]),
            "滚入视口后应可命中"
        );
    }

    #[test]
    fn wheel_routes_and_chains_to_ancestor_at_edge() {
        // 外层滚动容器嵌内层滚动容器
        let doc = Doc::new();
        let outer = doc.create_view();
        doc.append(doc.root(), outer);
        doc.update_style(outer, |s| {
            s.overflow = sv_ui::Overflow::Scroll;
            s.width = Some(300.0);
            s.height = Some(200.0);
        });
        let inner = doc.create_view();
        doc.append(outer, inner);
        doc.update_style(inner, |s| {
            s.overflow = sv_ui::Overflow::Scroll;
            s.width = Some(300.0);
            s.height = Some(100.0);
        });
        let filler = doc.create_view();
        doc.update_style(filler, |s| {
            s.width = Some(100.0);
            s.height = Some(150.0); // inner 内容 150 > 视口 100 → max 50
        });
        doc.append(inner, filler);
        let tall = doc.create_view();
        doc.update_style(tall, |s| {
            s.width = Some(100.0);
            s.height = Some(400.0); // outer 内容 100+400 > 200 → 可滚
        });
        doc.append(outer, tall);

        let layout = layout_tree_full(&doc, 480.0, 400.0);
        // 指针悬在内层上:滚轮先消费内层
        let consumed = route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            50.0,
            50.0,
            0.0,
            30.0,
        );
        assert_eq!(consumed, Some(inner));
        assert_eq!(doc.scroll_of(inner).1, 30.0);
        // 再滚 100:内层只剩 20 到边界,但 v0 语义为整段交给内层直到贴边,
        // 下一次滚动才链到外层
        route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            50.0,
            50.0,
            0.0,
            100.0,
        );
        assert_eq!(doc.scroll_of(inner).1, 50.0, "内层应贴边");
        let consumed = route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            50.0,
            50.0,
            0.0,
            40.0,
        );
        assert_eq!(consumed, Some(outer), "内层到边后应链到外层祖先");
        assert_eq!(doc.scroll_of(outer).1, 40.0);
        // 反向同理:外层在顶、内层也在顶时,向上滚不消费
        doc.set_scroll(inner, 0.0, 0.0);
        doc.set_scroll(outer, 0.0, 0.0);
        let consumed = route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            50.0,
            50.0,
            0.0,
            -10.0,
        );
        assert_eq!(consumed, None, "全部贴顶时向上滚不应有消费者");
    }

    /// 裁剪金样:滚动容器命令流 = 容器底色 → PushClip → 子行内容 → PopClip
    /// → 滚动条 thumb;CPU 像素级:视口外行的文字不落像素
    #[test]
    fn scroll_clip_golden_and_cpu_pixels() {
        let (doc, container, _rows) = scroll_doc();
        doc.update_style(container, |s| s.bg = Some(sv_ui::Color::rgb(240, 240, 246)));
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let mut rec = RecordingPainter::default();
        paint_tree(&doc, &layout.placed, &mut rec, 1.0);
        paint_scrollbars(&doc, &layout.scroll_areas, &mut rec, 1.0);
        let pushes = rec
            .cmds
            .iter()
            .filter(|c| matches!(c, PaintCmd::PushClip { .. }))
            .count();
        let pops = rec
            .cmds
            .iter()
            .filter(|c| matches!(c, PaintCmd::PopClip))
            .count();
        assert_eq!(pushes, 1, "一个滚动容器一层裁剪:{:?}", rec.cmds);
        assert_eq!(pushes, pops, "push/pop 应配平");
        assert!(
            matches!(rec.cmds.last(), Some(PaintCmd::FillRect { .. })),
            "最后应是滚动条 thumb:{:?}",
            rec.cmds.last()
        );

        // CPU 像素:容器(y∈[0,200))外不应有文字像素(白底)
        let (pixmap, _) = render_frame(&doc, 480, 400, 1.0);
        let below_viewport_nonwhite = pixmap
            .pixels()
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let y = i / 480;
                y > 210 && p.red() < 250 // 210 留滚动条/抗锯齿余量
            })
            .count();
        assert_eq!(
            below_viewport_nonwhite, 0,
            "视口下方不应有内容像素(裁剪生效)"
        );
    }

    #[test]
    fn scrollbar_thumb_geometry() {
        // 内容未溢出 → 无 thumb
        assert!(scrollbar_thumb(200.0, 200.0, 100.0, 0.0).is_none());
        // 视口 200 / 内容 400 → thumb 半轨道;顶部在 0,滚到底贴底
        let (pos, len) = scrollbar_thumb(200.0, 200.0, 400.0, 0.0).unwrap();
        assert_eq!((pos, len), (0.0, 100.0));
        let (pos, len) = scrollbar_thumb(200.0, 200.0, 400.0, 200.0).unwrap();
        assert_eq!(pos + len, 200.0, "滚到底 thumb 应贴轨道底");
        // 超长内容:thumb 不小于 24
        let (_, len) = scrollbar_thumb(200.0, 200.0, 100_000.0, 0.0).unwrap();
        assert_eq!(len, 24.0);
    }

    /// S4 验收:滚动条 thumb 拖动(命中 → 按比例反算 offset → 钳制)。
    /// thumb 是 shell 合成绘制的,不在场景树里,所以命中要单独一条通道
    #[test]
    fn scrollbar_thumb_drag() {
        let (doc, container, _rows) = scroll_doc();
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let a = *layout
            .scroll_areas
            .iter()
            .find(|a| a.id == container)
            .expect("应有滚动区");

        // 条在容器右缘内侧;点内容区中间不该抓到 thumb
        let miss = scrollbar_grab(
            &doc,
            &layout.scroll_areas,
            a.viewport.x + 10.0,
            a.viewport.y + 10.0,
        );
        assert!(miss.is_none(), "内容区不该抓到滚动条");

        // 抓 thumb 顶部附近
        let bar_x = a.viewport.x + a.viewport.w - 5.0;
        let (id, grab) = scrollbar_grab(&doc, &layout.scroll_areas, bar_x, a.viewport.y + 4.0)
            .expect("thumb 顶部应可抓");
        assert_eq!(id, container);
        assert!(grab >= 0.0);

        // 往下拖:offset 增大且钳在 max 内
        let off = scrollbar_drag_offset(&layout.scroll_areas, id, a.viewport.y + 60.0, grab)
            .expect("拖动应给出 offset");
        assert!(
            off > 0.0 && off <= a.max.1,
            "offset 应在 (0, max]:{off}/{}",
            a.max.1
        );

        // 拖过头钳到底;往回拖过头钳到 0
        let bottom =
            scrollbar_drag_offset(&layout.scroll_areas, id, a.viewport.y + 9999.0, grab).unwrap();
        assert_eq!(bottom, a.max.1, "拖过底应钳到 max");
        let top =
            scrollbar_drag_offset(&layout.scroll_areas, id, a.viewport.y - 9999.0, grab).unwrap();
        assert_eq!(top, 0.0, "拖过顶应钳到 0");

        // 抓点偏移被记住:同一指针位置、不同抓点 → 不同 offset
        let (_, grab_mid) = scrollbar_grab(&doc, &layout.scroll_areas, bar_x, a.viewport.y + 20.0)
            .expect("thumb 中部应可抓");
        let off_mid =
            scrollbar_drag_offset(&layout.scroll_areas, id, a.viewport.y + 60.0, grab_mid).unwrap();
        assert!(off_mid < off, "抓得靠下,同一指针位置应滚得更少(thumb 不跳)");
    }

    /// S5 验收:virtual_list + virtual_scroll 由 route_wheel 真实输入驱动
    #[test]
    fn virtual_list_driven_by_wheel() {
        use sv_reactive::state;
        let doc = Doc::new();
        let offset = state(0usize);
        let container = doc.create_view();
        doc.append(doc.root(), container);
        doc.update_style(container, |s| {
            s.overflow = sv_ui::Overflow::Scroll;
            s.width = Some(300.0);
            s.height = Some(200.0);
        });
        let (_, _scope) = create_root(|| {
            sv_ui::virtual_list(
                &doc,
                container,
                || 100_000usize,
                offset,
                10,
                |i| format!("行 {i}"),
                |doc, parent, slot, _| {
                    let t = doc.create_text("");
                    doc.append(parent, t);
                    bind_text(doc, t, move || slot.get().unwrap_or_default());
                },
            );
            sv_ui::virtual_scroll(&doc, container, || 100_000usize, 20.0, offset);
        });
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let a = layout
            .scroll_areas
            .iter()
            .find(|a| a.id == container)
            .unwrap();
        assert_eq!(
            a.content.1, 2_000_000.0,
            "虚拟内容高 = 100k 行 × 20(content_override)"
        );
        // 滚轮滚 4000px → 行号 200,槽位内容更新
        route_wheel(
            &doc,
            &layout.placed,
            &layout.scroll_areas,
            50.0,
            50.0,
            0.0,
            4000.0,
        );
        assert_eq!(offset.get(), 200, "像素域应换算到行域");
        assert!(doc.dump().contains("行 200"), "\n{}", doc.dump());
        assert!(!doc.dump().contains("行 0\n"), "旧首行应被替换");
        // 节点数不随滚动增长(虚拟化不变量)
        assert!(doc.read(|inner| inner.nodes.len()) < 30);
    }

    // -----------------------------------------------------------------------
    // 调研 23:taffy + 折行 + flex 验收
    // -----------------------------------------------------------------------

    #[test]
    fn text_wraps_at_container_width() {
        // parley 度量:限宽 = 最宽单词 + 2px,恰好每词一行
        let px = 16.0;
        let one_word_w = ["hello", "world", "again"]
            .iter()
            .map(|s| crate::text::measure(s, px, None).0)
            .fold(0.0f32, f32::max);
        let lines = crate::text::line_ranges("hello world again", px, Some(one_word_w + 2.0));
        assert_eq!(lines.len(), 3, "三个词应折成三行:{lines:?}");
        let (w, h) = crate::text::measure("hello world again", px, Some(one_word_w + 2.0));
        assert!(w <= one_word_w + 2.0);
        assert!(
            h > crate::text::measure("hello", px, None).1 * 2.0,
            "三行高"
        );
        // 单行模式(NoWrap)不折
        assert_eq!(
            crate::text::line_ranges("hello world again", px, None).len(),
            1
        );
    }

    #[test]
    fn cjk_wraps_without_spaces_and_respects_punct() {
        let px = 16.0;
        let two_cjk_w = crate::text::measure("中文", px, None).0;
        // 无空格的 CJK 应能逐字断行
        let lines = crate::text::line_ranges("中文换行测试", px, Some(two_cjk_w + 0.5));
        assert_eq!(lines.len(), 3, "六字限宽两字应三行:{lines:?}");
        // 标点禁则:句号不能落行首("。"跟随前字)
        let text = "你好。世界";
        let lines = crate::text::line_ranges(text, px, Some(two_cjk_w + 0.5));
        for r in &lines {
            assert!(
                !text[r.clone()].starts_with('。'),
                "行首不应出现句号:{lines:?}"
            );
        }
    }

    #[test]
    fn long_token_force_breaks() {
        let px = 16.0;
        let w4 = crate::text::measure("abcd", px, None).0;
        let lines =
            crate::text::line_ranges("https://example.com/very/long/url", px, Some(w4 + 0.5));
        assert!(lines.len() > 3, "超长不可断段应按字符强制断:{lines:?}");
        let (w, _) = crate::text::measure("https://example.com/very/long/url", px, Some(w4 + 0.5));
        assert!(w <= w4 + 1.0, "强制断后行宽不应超限:{w}");
    }

    /// P1 验收(调研 24):fallback 混排——CJK 与 Latin 由 fontique 按
    /// script 选字体,多字体 run 经 P0 载体发射;不应出现 .notdef(id=0)
    #[test]
    fn mixed_cjk_fallback_no_notdef() {
        let runs = crate::text::shape(
            "Hello你好",
            16.0,
            None,
            sv_ui::TextAlign::Left,
            0.0,
            0.0,
            1.0,
        );
        assert!(!runs.is_empty());
        let mut keys = std::collections::HashSet::new();
        for run in &runs {
            // 回归卫兵:fontique Blob id 从 0 起,注册键必须避开内置字体
            // 的保留键 0(撞键 = Latin 全员错字,实测踩过)
            assert_ne!(run.font.key, 0, "fontique 字体键不得与内置键 0 相撞");
            keys.insert(run.font.key);
            for g in &run.glyphs {
                assert_ne!(g.id, 0, "fallback 后不应出现 .notdef 方框");
            }
        }
        // Windows CI(默认 sans-serif=Segoe UI,CJK fallback=微软雅黑)应出双字体;
        // 其它平台字体配置不可控,只验 notdef
        #[cfg(target_os = "windows")]
        assert!(
            keys.len() >= 2,
            "CJK/Latin 混排应触发 fallback 多字体:{keys:?}"
        );
    }

    /// 两趟测量协议:MaxContent(不限宽)= 单行固有宽;
    /// Definite(限宽)= 折行后高度增长
    #[test]
    fn wrapped_measure_two_pass() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let container = doc.create_view();
            doc.append(doc.root(), container);
            doc.update_style(container, |s| s.width = Some(120.0));
            let t = doc.create_text("这是一段需要在一百二十像素宽的容器里折成多行的长文本");
            doc.append(container, t);
        });
        let placed = layout_tree(&doc, 480.0, 400.0);
        let text_p = placed.last().unwrap();
        let (_, single_h) = crate::text::measure("字", 16.0, None);
        assert!(
            text_p.rect.h > single_h * 2.5,
            "长文本在 120px 容器内应折成多行(高 {} vs 单行 {single_h})",
            text_p.rect.h
        );
        assert!(text_p.rect.w <= 120.0 + 0.5, "折行后宽不超容器");
    }

    #[test]
    fn flex_grow_and_justify_and_align() {
        let doc = Doc::new();
        let container = doc.create_view();
        doc.append(doc.root(), container);
        doc.update_style(container, |s| {
            s.direction = sv_ui::Direction::Row;
            s.width = Some(300.0);
            s.height = Some(100.0);
        });
        let fixed = doc.create_view();
        doc.update_style(fixed, |s| {
            s.width = Some(100.0);
            s.height = Some(20.0);
        });
        doc.append(container, fixed);
        let grower = doc.create_view();
        doc.update_style(grower, |s| {
            s.flex_grow = 1.0;
            s.height = Some(20.0);
        });
        doc.append(container, grower);

        let placed = layout_tree(&doc, 480.0, 400.0);
        let rect = |id| placed.iter().find(|p| p.id == id).map(|p| p.rect).unwrap();
        assert_eq!(rect(grower).w, 200.0, "flex-grow 应吃掉剩余 200px");

        // justify-content: space-between —— 两个定宽子项分居两端
        doc.update_style(container, |s| {
            s.justify_content = sv_ui::JustifyContent::SpaceBetween;
        });
        doc.update_style(grower, |s| {
            s.flex_grow = 0.0;
            s.width = Some(50.0);
            s.height = Some(20.0);
        });
        let placed = layout_tree(&doc, 480.0, 400.0);
        let rect = |id| placed.iter().find(|p| p.id == id).map(|p| p.rect).unwrap();
        assert_eq!(rect(fixed).x, 0.0);
        assert_eq!(
            rect(grower).x + rect(grower).w,
            300.0,
            "space-between 尾项应贴容器右缘"
        );

        // align-items: center —— 交叉轴居中
        doc.update_style(container, |s| {
            s.align_items = sv_ui::AlignItems::Center;
        });
        let placed = layout_tree(&doc, 480.0, 400.0);
        let r = placed.iter().find(|p| p.id == fixed).unwrap().rect;
        assert_eq!(r.y, 40.0, "100 高容器内 20 高子项应居中于 y=40");
    }

    /// gap 语义钉住(调研 23 §2.2):nowrap 单轴与旧引擎等价;
    /// wrap 后交叉轴 gap 也生效(taffy/CSS 双轴语义,与旧引擎不同,记录在案)
    #[test]
    fn gap_cross_axis_semantics_pinned() {
        let doc = Doc::new();
        let container = doc.create_view();
        doc.append(doc.root(), container);
        doc.update_style(container, |s| {
            s.direction = sv_ui::Direction::Row;
            s.gap = 10.0;
            s.width = Some(110.0);
            s.flex_wrap = sv_ui::FlexWrap::Wrap;
        });
        let mut items = Vec::new();
        for _ in 0..2 {
            let it = doc.create_view();
            doc.update_style(it, |s| {
                s.width = Some(60.0);
                s.height = Some(20.0);
            });
            doc.append(container, it);
            items.push(it);
        }
        let placed = layout_tree(&doc, 480.0, 400.0);
        let r = |id| placed.iter().find(|p| p.id == id).map(|p| p.rect).unwrap();
        // 60+10+60 > 110 → 换行;第二项 y = 20(首行高)+ 10(交叉轴 gap)
        assert_eq!(r(items[1]).y, 30.0, "wrap 后交叉轴 gap 应生效(双轴语义)");
        assert_eq!(r(items[1]).x, 0.0);
    }

    // ======================================================================
    // 变更分级(增量布局 2a/2b)的验收。
    //
    // 全部用**结构性断言**,不用毫秒数:`Rc::ptr_eq` 判"整份复用"、
    // `cache_has_trees` 判"树没被扔掉"、比值判"数量级没退化"。
    // 绝对毫秒门槛在这台机器上跑间抖动能到 2 倍,只会变成随机红的测试。
    // ======================================================================

    /// 够大的一棵树,让 KEEP_TREE_MIN_NODES 闸门放行(小界面不留树是设计,
    /// 拿小树测"树被复用了"会假绿)
    fn big_doc(rows: usize) -> (Doc, RootHandle, ViewId) {
        let doc = Doc::new();
        let (scroller, scope) = create_root(|| {
            let scroller = doc.create_view();
            doc.update_style(scroller, |s| s.overflow = sv_ui::Overflow::Scroll);
            doc.update_style(scroller, |s| s.height = Some(200.0));
            doc.append(doc.root(), scroller);
            for i in 0..rows {
                let row = doc.create_view();
                doc.update_style(row, |s| s.direction = sv_ui::Direction::Row);
                doc.append(scroller, row);
                for j in 0..3 {
                    let t = doc.create_text(&format!("行 {i} 列 {j}"));
                    doc.append(row, t);
                }
            }
            scroller
        });
        (doc, scope, scroller)
    }

    #[test]
    fn paint_only_change_reuses_layout_verbatim() {
        crate::render::cache_reset();
        let (doc, _scope, _) = big_doc(300);
        let first = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(first.placed.len() >= 512, "树要够大才会被留下");

        // 换前景色 —— 不进 taffy 也不进 measure
        doc.update_style(doc.root(), |s| s.fg = Some(sv_ui::Color::rgb(1, 2, 3)));
        let second = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(
            std::rc::Rc::ptr_eq(&first, &second),
            "换色必须整份复用上一帧的布局产物,连重走都不该有"
        );

        // 勾选 / 聚焦 / 打字同理
        let input = doc.create_text_input();
        doc.append(doc.root(), input);
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0); // 结构变了,重建
        let before_typing = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        sv_ui::input::apply_edit(&doc, input, sv_ui::input::EditOp::InsertStr("你好".into()));
        let after_typing = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(
            std::rc::Rc::ptr_eq(&before_typing, &after_typing),
            "在输入框里打字是纯绘制帧:输入框测量恒为 200×行高×rows,与内容无关"
        );
    }

    #[test]
    fn scroll_reuses_the_tree_but_moves_the_pixels() {
        crate::render::cache_reset();
        let (doc, _scope, scroller) = big_doc(300);
        let first = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(crate::render::cache_has_trees(), "大树应被留下");

        // 找一个滚动区内的节点,记下它的 y
        let y_of = |layout: &crate::render::Layout, id: ViewId| {
            layout.placed.iter().find(|p| p.id == id).map(|p| p.rect.y)
        };
        let probe = doc.read(|inner| inner.nodes[scroller].children[5]);
        let y_before = y_of(&first, probe).expect("探针节点应在布局里");

        doc.set_scroll(scroller, 0.0, 40.0);
        let after = crate::render::layout_full_cached(&doc, 800.0, 600.0);

        assert!(
            !std::rc::Rc::ptr_eq(&first, &after),
            "滚动必须产出新坐标 —— 复用上一份就是画不动"
        );
        assert!(
            crate::render::cache_has_trees(),
            "但布局树必须原地留着:滚动偏移根本不进 taffy"
        );
        let y_after = y_of(&after, probe).expect("探针节点应在布局里");
        assert!(
            (y_before - y_after - 40.0).abs() < 0.01,
            "滚 40px 后内容应上移 40px:{y_before} → {y_after}"
        );
        // 和全量重算的结果逐条对齐 —— 复用树不能改变答案
        let full = crate::render::layout_tree_full(&doc, 800.0, 600.0);
        assert_eq!(full.placed.len(), after.placed.len());
        for (a, b) in full.placed.iter().zip(after.placed.iter()) {
            assert_eq!(a.id, b.id);
            assert!((a.rect.y - b.rect.y).abs() < 0.001 && (a.rect.x - b.rect.x).abs() < 0.001);
        }
    }

    #[test]
    fn text_change_rebuilds_and_is_correct() {
        crate::render::cache_reset();
        let doc = Doc::new();
        let (label, _scope) = create_root(|| {
            let wrap = doc.create_view();
            doc.append(doc.root(), wrap);
            let label = doc.create_text("短");
            doc.append(wrap, label);
            // 撑到闸门之上,确保走的是"留树"分支
            for i in 0..600 {
                let t = doc.create_text(&format!("填充 {i}"));
                doc.append(wrap, t);
            }
            label
        });
        let before = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let w_before = before
            .placed
            .iter()
            .find(|p| p.id == label)
            .expect("标签应在布局里")
            .rect
            .w;

        doc.set_text(label, "这是一段明显更长的文本用来把宽度撑开");
        let after = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let w_after = after
            .placed
            .iter()
            .find(|p| p.id == label)
            .expect("标签应在布局里")
            .rect
            .w;
        assert!(
            w_after > w_before * 1.5,
            "Text 的 set_text 必须真的重排:{w_before} → {w_after}"
        );
    }

    #[test]
    fn overlay_open_is_not_paint_only() {
        // 整套分级里最容易漏的一条:`add_overlay` **一个节点都不脏**,
        // 它只往注册表 push。若日志表达不了这种变更,弹层永远不出现
        crate::render::cache_reset();
        let (doc, _scope, _) = big_doc(300);
        let base = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(base.overlay_regions.is_empty());

        let open = sv_reactive::state(false);
        let d2 = doc.clone();
        let (_, _s2) = create_root(move || {
            sv_ui::overlay_block(
                &d2,
                move || open.get(),
                move || sv_ui::Anchor::WindowCenter,
                sv_ui::OverlayOpts::default(),
                |d, root| {
                    let t = d.create_text("弹层内容");
                    d.append(root, t);
                },
            );
        });
        // 关着的时候什么都不该多出来
        let still_closed = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(still_closed.overlay_regions.is_empty());

        open.set(true);
        let with_overlay = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert_eq!(
            with_overlay.overlay_regions.len(),
            1,
            "打开弹层的那一帧布局产物必须多出一个 OverlayRegion ——              add_overlay 一个节点都不脏,靠 OverlayRegistry 这一档才没被漏掉"
        );
        assert!(!std::rc::Rc::ptr_eq(&base, &with_overlay));

        // 关回去也要对称
        open.set(false);
        let closed_again = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(
            closed_again.overlay_regions.is_empty(),
            "关闭弹层同样要重建 —— 注册表少一项也是结构变更"
        );
    }

    #[test]
    fn reparent_keeps_node_placed_exactly_once() {
        // taffy 的 add_child 既不摘旧父也不标脏旧父,而 Doc::append 是 reparent
        // 语义。持久只读树靠"结构变了就整棵扔掉"绕开了这条,但要有测试钉住:
        // 一旦哪天真做了增量更新,这条会第一个红
        crate::render::cache_reset();
        let doc = Doc::new();
        let (ids, _scope) = create_root(|| {
            let a = doc.create_view();
            let b = doc.create_view();
            let child = doc.create_text("搬来搬去");
            doc.append(doc.root(), a);
            doc.append(doc.root(), b);
            doc.append(a, child);
            (a, b, child)
        });
        let (a, b, child) = ids;
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        doc.append(b, child); // reparent
        let after = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let n = after.placed.iter().filter(|p| p.id == child).count();
        assert_eq!(n, 1, "被搬走的节点只能出现一次,出现两次说明旧父没摘干净");
        assert_eq!(doc.read(|i| i.nodes[a].children.len()), 0);
        assert_eq!(doc.read(|i| i.nodes[b].children.len()), 1);
        assert_eq!(
            after.placed.len(),
            crate::render::layout_tree_full(&doc, 800.0, 600.0)
                .placed
                .len()
        );
    }

    #[test]
    fn idle_and_scroll_frames_are_orders_of_magnitude_cheaper() {
        // **比值断言,不是毫秒门槛**:这台机器上同一条命令前后能差 2–2.5 倍,
        // 绝对值门槛没有信息量,只会随机红。比值对机器速度免疫,
        // 拦的仍然是"分级失效退化回全量"这种数量级回归
        crate::render::cache_reset();
        let (doc, _scope, scroller) = big_doc(2000);
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);

        let t = std::time::Instant::now();
        let full = crate::render::layout_tree_full(&doc, 800.0, 600.0);
        let full_ns = t.elapsed().as_nanos().max(1);
        assert!(full.placed.len() > 6000);

        // 空转帧:什么都没脏
        let t = std::time::Instant::now();
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let idle_ns = t.elapsed().as_nanos().max(1);

        // 滚动帧:复用树,只重走
        doc.set_scroll(scroller, 0.0, 10.0);
        let t = std::time::Instant::now();
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let scroll_ns = t.elapsed().as_nanos().max(1);

        println!(
            "[probe] 全量 {:.2}ms / 空转 {:.4}ms / 滚动 {:.2}ms",
            full_ns as f64 / 1e6,
            idle_ns as f64 / 1e6,
            scroll_ns as f64 / 1e6
        );
        if cfg!(not(debug_assertions)) {
            assert!(
                idle_ns * 100 < full_ns,
                "空转帧应比全量便宜两个数量级以上:{idle_ns}ns vs {full_ns}ns"
            );
            assert!(
                scroll_ns * 5 < full_ns,
                "滚动帧应至少便宜 5 倍:{scroll_ns}ns vs {full_ns}ns"
            );
        }
    }

    #[test]
    fn dirty_log_does_not_grow_without_a_consumer() {
        // 没有渲染壳的场景(单测、离屏 PNG、直调 layout_tree_full)不取日志。
        // 上限兜底之后行为是"退化成全量",方向安全 —— 但内存不能涨
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let v = doc.create_view();
            doc.append(doc.root(), v);
            for i in 0..(sv_ui::dirty::DIRTY_LOG_CAP * 3) {
                doc.set_text(v, &format!("{i}"));
            }
        });
        let log = doc.take_dirty();
        assert!(log.overflowed);
        assert!(log.items.is_empty());
        assert!(log.needs_rebuild(), "溢出必须退化成全量,不能被当成'没变'");
    }

    /// **从场景树到像素的端到端**:一个动画节点真的画出来了吗,换帧真的换画面吗。
    ///
    /// 这条把三段拼在一起验:`sv_ui` 的 `ElementKind::Animation` + 时间轴、
    /// `sv_shell::animation` 的句柄注册表、`Painter::draw_image`。
    /// 三段各自都有单元测试,但**"接起来能不能出图"是它们谁都答不了的**——
    /// 上一版这里是个什么都不画的空分支,而全套测试照样全绿。
    #[test]
    fn animation_node_renders_pixels_and_frame_change_changes_them() {
        crate::animation::reset_for_test();
        crate::render::cache_reset();

        // 两帧纯色:第 0 帧红、第 1 帧绿
        let solid = |rgba: [u8; 4]| {
            let px: Vec<u8> = (0..(8 * 8)).flat_map(|_| rgba).collect();
            crate::PixelImage::new(8, 8, px).expect("固件应能构造")
        };
        let handle = crate::register_frames(vec![solid([255, 0, 0, 255]), solid([0, 255, 0, 255])]);

        let doc = Doc::new();
        let (id, _scope) = create_root(|| {
            let id = doc.create_animation(sv_ui::AnimData {
                source: sv_ui::AnimSource::Frames { handle },
                intrinsic: (8.0, 8.0),
                frame_rate: 10.0,
                frame_count: 2,
                frame: 0,
                looped: true,
                playing: false,
            });
            doc.append(doc.root(), id);
            id
        });

        // 固有尺寸真的进了布局
        let layout = crate::render::layout_tree_full(&doc, 40.0, 40.0);
        let placed = layout
            .placed
            .iter()
            .find(|p| p.id == id)
            .expect("动画节点应在布局里");
        assert!(
            (placed.rect.w - 8.0).abs() < 0.01 && (placed.rect.h - 8.0).abs() < 0.01,
            "动画的盒子应等于固有尺寸,实得 {}x{}",
            placed.rect.w,
            placed.rect.h
        );

        let pixel_at = |doc: &Doc, x: u32, y: u32| {
            let (pm, _) = render_frame(doc, 40, 40, 1.0);
            let p = pm.pixel(x, y).expect("取样点应在画面内").demultiply();
            (p.red(), p.green(), p.blue())
        };

        // 第 0 帧:红
        let c0 = pixel_at(&doc, 4, 4);
        assert_eq!(c0, (255, 0, 0), "第 0 帧应画出红色,实得 {c0:?}");

        // 换帧 → 画面必须跟着变
        doc.set_anim_frame(id, 1);
        let c1 = pixel_at(&doc, 4, 4);
        assert_eq!(c1, (0, 255, 0), "换到第 1 帧应变绿,实得 {c1:?}");

        // 素材注销后:什么都不画(背景白),**不是**画一块占位灰
        crate::unregister(handle);
        let c2 = pixel_at(&doc, 4, 4);
        assert_eq!(
            c2,
            (255, 255, 255),
            "素材没了就该什么都不画(留背景),而不是占位方块;实得 {c2:?}"
        );
    }

    /// 时间轴 → 帧号 → 像素:整条链一起走一遍
    #[test]
    fn timeline_drives_the_rendered_frame() {
        crate::animation::reset_for_test();
        crate::render::cache_reset();
        let solid = |rgba: [u8; 4]| {
            let px: Vec<u8> = (0..(8 * 8)).flat_map(|_| rgba).collect();
            crate::PixelImage::new(8, 8, px).expect("固件应能构造")
        };
        // 4 帧:红 绿 蓝 黑,10fps → 每帧 100ms
        let handle = crate::register_frames(vec![
            solid([255, 0, 0, 255]),
            solid([0, 255, 0, 255]),
            solid([0, 0, 255, 255]),
            solid([0, 0, 0, 255]),
        ]);
        let doc = Doc::new();
        let (id, _scope) = create_root(|| {
            let id = doc.create_animation(sv_ui::AnimData {
                source: sv_ui::AnimSource::Frames { handle },
                intrinsic: (8.0, 8.0),
                frame_rate: 10.0,
                frame_count: 4,
                frame: 0,
                looped: true,
                playing: false,
            });
            doc.append(doc.root(), id);
            id
        });
        sv_ui::anim::play(&doc, id);

        let sample = |doc: &Doc| {
            let (pm, _) = render_frame(doc, 40, 40, 1.0);
            let p = pm.pixel(4, 4).expect("取样点应在画面内").demultiply();
            (p.red(), p.green(), p.blue())
        };
        sv_ui::anim::pump(0.0);
        assert_eq!(sample(&doc), (255, 0, 0));
        sv_ui::anim::pump(250.0);
        assert_eq!(sample(&doc), (0, 0, 255), "250ms @10fps = 第 2 帧");
        // 循环:450ms → 第 4 帧 → 环绕回第 0 帧
        sv_ui::anim::pump(450.0);
        assert_eq!(sample(&doc), (255, 0, 0), "环绕回第 0 帧");
        sv_ui::anim::stop(&doc, id);
    }

    /// 动画帧不该重建布局树。
    ///
    /// `docs/plans/pag-2-integration.md` §4.2 把这条点成了接动画格式(PAG/Lottie)
    /// 前的硬前置:帧循环的静止短路是 `unchanged && !animating`,**`animating`
    /// 一真就每帧走完整渲染路径**。以前那意味着每帧重建整棵 taffy 树 ——
    /// 一个淡入动画会让 30k 树连着 20 帧各花 300ms。
    ///
    /// 变更分级之后这条自动成立了,但**必须钉住**:淡入改的是 `opacity`
    /// (纯绘制)、平滑滚动改的是滚动偏移(只挪位置),两者都不进 taffy。
    /// 哪天有人给 `Style` 加个"看起来只是绘制、其实进布局"的字段并接进动画通道,
    /// 这条会红。
    #[test]
    fn animation_frames_do_not_rebuild_layout() {
        crate::render::cache_reset();
        let (doc, _scope, scroller) = big_doc(300);
        let target = doc.read(|i| i.nodes[scroller].children[3]);
        let first = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(crate::render::cache_has_trees());

        // 淡入:逐帧推进 opacity
        sv_ui::anim::transition_in_fade(&doc, target, 200);
        let after_start = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(
            std::rc::Rc::ptr_eq(&first, &after_start),
            "起手把 opacity 设为 0 是纯绘制,不该动布局"
        );
        let mut t = 0.0;
        let mut fade_frames = 0;
        while sv_ui::anim::pump(t) {
            let f = crate::render::layout_full_cached(&doc, 800.0, 600.0);
            assert!(
                std::rc::Rc::ptr_eq(&first, &f),
                "淡入的每一帧都只改 opacity,布局产物必须整份复用"
            );
            fade_frames += 1;
            t += 16.0;
            assert!(t < 5000.0, "动画没有在合理时间内结束");
        }
        // 没有这条,上面那个 while 一次都不进也照样绿 —— 断言循环必须自证跑过
        assert!(
            fade_frames > 3,
            "淡入只推进了 {fade_frames} 帧,这条断言等于没测"
        );

        // 平滑滚动:每帧改滚动偏移 —— 布局树要复用,但坐标要重算
        sv_ui::anim::scroll_y_to(&doc, scroller, 120.0);
        let mut frames = 0;
        let mut t = 0.0;
        while sv_ui::anim::pump(t) {
            let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);
            assert!(
                crate::render::cache_has_trees(),
                "平滑滚动的每一帧都不该重建布局树"
            );
            frames += 1;
            t += 16.0;
            assert!(t < 5000.0, "动画没有在合理时间内结束");
        }
        assert!(frames > 3, "滚动动画至少要推进几帧,否则这条没测到东西");
    }

    /// 增量 Measure(计划步骤 3 的安全子集):纯文本变更**复用布局树**、
    /// 只让 taffy 重算脏子树,且产物与全量重算**逐字段相同**。
    ///
    /// 这条和差分 fuzz 是两个层面的守卫:fuzz 证明"随机负载下增量 == 全量"(正确性),
    /// 这条证明"增量路径真的被走(不是死代码)+ 结构没动时确实没重建树"(它生效了)。
    #[test]
    fn incremental_measure_reuses_tree_and_matches_full() {
        crate::render::cache_reset();
        crate::render::reset_incremental_hits();
        let (doc, _scope, scroller) = big_doc(300);
        let _ = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        assert!(crate::render::cache_has_trees(), "大树应留着(>512 节点)");

        // 改一个文本节点的文字:纯 Measure(结构不变)
        let text_id = doc.read(|i| {
            let row = i.nodes[scroller].children[0];
            i.nodes[row].children[0]
        });
        doc.set_text(text_id, "改成很长很长很长很长很长的一段文字撑大它的固有宽");

        let before = crate::render::incremental_hits();
        let incr = crate::render::layout_full_cached(&doc, 800.0, 600.0);
        let after = crate::render::incremental_hits();
        assert_eq!(
            after,
            before + 1,
            "纯文本变更应走增量 Measure 路径,而不是全量重建"
        );
        assert!(crate::render::cache_has_trees(), "增量后树仍留着,没被重建");

        // 增量结果必须与全量重算逐个坐标相同(taffy disable_rounding → 确定性)
        let full = crate::render::layout_tree_full(&doc, 800.0, 600.0);
        assert_eq!(incr.placed.len(), full.placed.len(), "节点数应一致");
        for (a, b) in incr.placed.iter().zip(full.placed.iter()) {
            assert_eq!(a.id, b.id, "顺序/身份应一致");
            assert_eq!(
                (a.rect.x, a.rect.y, a.rect.w, a.rect.h),
                (b.rect.x, b.rect.y, b.rect.w, b.rect.h),
                "增量与全量的坐标必须逐个相同(node {:?})",
                a.id
            );
        }
    }

    /// 分级漏项的差分 fuzz —— **这是变更分级唯一真正的安全网**。
    ///
    /// 分级机制的失败模式是最难查的那种:**不报错、不 panic、别的测试全绿,
    /// 只是画的是上一帧**。定级写错一个(比如把 `set_multiline` 当成纯绘制),
    /// 表现是"多行输入框改了行数但没变高",只在那一个属性上复现 ——
    /// 靠人写用例覆盖不过来(计划里那张人工分级表被对抗性复核补过一轮,仍漏了 8 项)。
    ///
    /// 所以这里不写用例,写**对拍**:随机敲写操作,每敲一下就把"走分级的增量路径"
    /// 与"无条件全量重算"两份布局逐字段比。分级判轻了,下一次比对就红。
    ///
    /// # 这个测试自己被验证过能红
    ///
    /// 第一版**是假绿的**,而且看不出来:树只有 142 个节点、在
    /// `KEEP_TREE_MIN_NODES`(512)之下,于是持久树那条路径根本没被走到;
    /// 随机 op 又用 match guard 选目标,选不中就落到默认分支,
    /// `set_multiline` 在 480 步里期望只跑 1.7 次、还有一半是空操作。
    /// 把 `set_multiline` 故意错判成 `Paint`,它照样绿。
    ///
    /// 现在:①树够大,持久树与"只重走"路径都真的走到(开头断言);
    /// ②按节点 kind 选操作,不再落默认分支;③滚动类操作打在**真的会滚**的容器上
    /// (第一版对 161 个 view 随机取,只有 1 个是滚动容器,36 次 `set_scroll`
    /// 期望只有 0.2 次真的滚了);④**结尾断言每种操作都至少跑过** ——
    /// 否则它会随着代码演化悄悄退化回假绿,而没人会发现。
    ///
    /// # 变异测试结果(2026-07-22,逐条把分级改低再跑本测试)
    ///
    /// | 变异 | 结果 |
    /// |---|---|
    /// | `set_multiline` → Paint | 🔴 抓到 |
    /// | `set_scroll` → Paint | 🔴 抓到 |
    /// | `set_text` 不看 kind、恒 Paint | 🔴 抓到 |
    /// | `update_style` 恒 Paint | 🔴 抓到 |
    /// | `remove` → Paint | 🔴 抓到 |
    /// | `set_content_override` → Paint | 🔴 抓到 |
    /// | `append` 的 Structure → Paint | 🟢 **没抓到** |
    /// | `update_style` 去掉 `InheritFontSize` | 🟢 **没抓到** |
    ///
    /// 后两条**不是本测试的洞,是分级本身有冗余**:`append` 同时记 `Structure`
    /// 与 `InheritFontSize`,`update_style(font_size)` 同时记 `Measure` 与
    /// `InheritFontSize` —— 任一条都会触发重建。追加实验:把 `append` 的**两条**
    /// 一起拿掉,立刻 🔴。这层冗余今天是白拿的保险,做增量 `mark_dirty` 之后
    /// 会变成真正的信息(见 `sv_ui::dirty` 顶部那段说明)。
    ///
    /// 复验方式(改完分级请照做一遍):把任意一条 `bump` 的级别改低,本测试必须红。
    #[test]
    fn dirty_classification_matches_full_recompute_under_fuzz() {
        // xorshift64:不引依赖,序列固定 —— 随机测试必须可复现,否则红了也查不了
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                self.0
            }
            fn below(&mut self, n: usize) -> usize {
                (self.next() % n as u64) as usize
            }
        }

        // 每种操作至少要被跑到过,否则测试是假绿的
        let mut coverage: std::collections::BTreeMap<&'static str, u32> = Default::default();

        for seed in [0x5EED_1234_u64, 0xDEAD_BEEF, 0x0F0F_A1A1] {
            crate::render::cache_reset();
            let mut rng = Rng(seed);
            let doc = Doc::new();
            // 混合树:每种 kind 都有、有滚动容器与多行输入,
            // **且节点数必须过 KEEP_TREE_MIN_NODES** —— 否则持久树路径根本不走
            let (state, _scope) = create_root(|| {
                let mut views: Vec<ViewId> = Vec::new();
                let mut texts: Vec<ViewId> = Vec::new();
                let mut inputs: Vec<ViewId> = Vec::new();
                let mut checks: Vec<ViewId> = Vec::new();
                let scroller = doc.create_view();
                doc.update_style(scroller, |s| {
                    s.overflow = sv_ui::Overflow::Scroll;
                    s.height = Some(120.0);
                });
                doc.append(doc.root(), scroller);
                views.push(scroller);
                let mut scrollers: Vec<ViewId> = vec![scroller];
                for i in 0..160 {
                    let row = doc.create_view();
                    doc.append(scroller, row);
                    views.push(row);
                    // 每 16 行再造一个真滚动容器:滚动类操作必须打在**真的会滚**
                    // 的节点上。第一版对 views 随机取,161 个里只有 1 个是滚动容器,
                    // 于是 36 次 set_scroll 期望只有 0.2 次真的滚了 —— 假绿
                    if i % 16 == 0 {
                        doc.update_style(row, |s| {
                            s.overflow = sv_ui::Overflow::Scroll;
                            s.height = Some(60.0);
                        });
                        scrollers.push(row);
                    }
                    let t = doc.create_text(&format!("文本 {i}"));
                    doc.append(row, t);
                    texts.push(t);
                    let b = doc.create_button(&format!("按钮 {i}"));
                    doc.append(row, b);
                    texts.push(b);
                    if i % 4 == 0 {
                        let c = doc.create_checkbox();
                        doc.append(row, c);
                        checks.push(c);
                        let inp = doc.create_text_input();
                        doc.append(row, inp);
                        inputs.push(inp);
                    }
                }
                (views, texts, inputs, checks, scrollers)
            });
            let (mut views, mut texts, inputs, checks, scrollers) = state;

            let compare = |step: usize, op: &str| {
                // 顺序要紧:先走分级路径(它会取走脏日志),再全量重算当基准
                let incremental = crate::render::layout_full_cached(&doc, 640.0, 480.0);
                let full = crate::render::layout_tree_full(&doc, 640.0, 480.0);
                assert_eq!(
                    incremental.placed.len(),
                    full.placed.len(),
                    "步 {step}({op}):增量与全量的节点数对不上"
                );
                for (i, (a, b)) in incremental
                    .placed
                    .iter()
                    .zip(full.placed.iter())
                    .enumerate()
                {
                    assert_eq!(a.id, b.id, "步 {step}({op}):第 {i} 个 Placed 的节点不同");
                    let same = (a.rect.x - b.rect.x).abs() < 0.01
                        && (a.rect.y - b.rect.y).abs() < 0.01
                        && (a.rect.w - b.rect.w).abs() < 0.01
                        && (a.rect.h - b.rect.h).abs() < 0.01
                        && a.clip_depth == b.clip_depth;
                    assert!(
                        same,
                        "步 {step}({op}):节点 {i} 几何不一致 —— 某次变更被分级判轻了。\
                         增量 {:?} vs 全量 {:?}",
                        a.rect, b.rect
                    );
                }
                assert_eq!(
                    incremental.scroll_areas.len(),
                    full.scroll_areas.len(),
                    "步 {step}({op}):滚动区数量不一致"
                );
                assert_eq!(
                    incremental.overlay_regions.len(),
                    full.overlay_regions.len(),
                    "步 {step}({op}):弹层区间数量不一致"
                );
            };

            compare(0, "初始");
            assert!(
                crate::render::cache_has_trees(),
                "树没被留下,持久树那条路径根本没走到 —— 这个 fuzz 会变成假绿"
            );

            for step in 1..=240 {
                // 按 kind 选操作,不再"选不中就落默认分支"
                let op: &str = match rng.below(15) {
                    0 if !texts.is_empty() => {
                        let id = texts[rng.below(texts.len())];
                        doc.set_text(id, &format!("改过的文本 {step}"));
                        "set_text(Text/Button)"
                    }
                    1 if !checks.is_empty() => {
                        let id = checks[rng.below(checks.len())];
                        doc.set_checked(id, step % 2 == 0);
                        "set_checked"
                    }
                    2 if !checks.is_empty() => {
                        let id = checks[rng.below(checks.len())];
                        doc.set_text(id, &format!("勾选项 {step}"));
                        "set_text(Checkbox)"
                    }
                    3 if !inputs.is_empty() => {
                        let id = inputs[rng.below(inputs.len())];
                        // 恒 multiline=true:否则 rows 被忽略,操作变空转
                        doc.set_multiline(id, true, (step % 4 + 1) as u16);
                        "set_multiline"
                    }
                    4 if !inputs.is_empty() => {
                        let id = inputs[rng.below(inputs.len())];
                        sv_ui::input::apply_edit(
                            &doc,
                            id,
                            sv_ui::input::EditOp::InsertStr(format!("{step}")),
                        );
                        "apply_edit"
                    }
                    5 if !inputs.is_empty() => {
                        let id = inputs[rng.below(inputs.len())];
                        doc.set_placeholder(id, &format!("占位 {step}"));
                        "set_placeholder"
                    }
                    6 => {
                        let id = views[rng.below(views.len())];
                        doc.update_style(id, |s| s.fg = Some(sv_ui::Color::rgb(9, 9, 9)));
                        "update_style(fg)"
                    }
                    7 => {
                        let id = views[rng.below(views.len())];
                        doc.update_style(id, |s| s.gap = (step % 7) as f32);
                        "update_style(gap)"
                    }
                    8 => {
                        let id = views[rng.below(views.len())];
                        doc.update_style(id, |s| s.width = Some(20.0 + (step % 50) as f32));
                        "update_style(width)"
                    }
                    9 => {
                        // 改中间层字号:继承要沿子树下传,是最容易漏的一条
                        let id = views[rng.below(views.len())];
                        doc.update_style(id, |s| s.font_size = 12.0 + (step % 9) as f32);
                        "update_style(font_size)"
                    }
                    10 => {
                        let id = scrollers[rng.below(scrollers.len())];
                        doc.set_scroll(id, 0.0, (step % 60) as f32);
                        "set_scroll"
                    }
                    11 => {
                        let id = scrollers[rng.below(scrollers.len())];
                        doc.set_content_override(id, Some((300.0, 40.0 * (step % 20) as f32)));
                        "set_content_override"
                    }
                    12 => {
                        let id = views[rng.below(views.len())];
                        // RootHandle 不实现 Drop —— 丢掉它不会销毁作用域,
                        // 新节点会一直活着,正是这里要的
                        let (n, _) = create_root(|| {
                            let n = doc.create_text(&format!("新增 {step}"));
                            doc.append(id, n);
                            n
                        });
                        texts.push(n);
                        "append(new)"
                    }
                    13 if views.len() > 4 => {
                        // reparent:把一个已有子树搬到另一个父下。
                        // 搬到自己的后代下会成环(Doc 不防),跳过
                        let a = views[rng.below(views.len())];
                        let b = views[rng.below(views.len())];
                        let cyclic = doc.read(|i| {
                            let mut cur = Some(b);
                            while let Some(c) = cur {
                                if c == a {
                                    return true;
                                }
                                cur = i.nodes.get(c).and_then(|n| n.parent);
                            }
                            false
                        });
                        if a != b && !cyclic && a != doc.root() {
                            doc.append(b, a);
                            "append(reparent)"
                        } else {
                            continue;
                        }
                    }
                    _ => {
                        let id = views[rng.below(views.len())];
                        doc.update_style(id, |s| s.padding = sv_ui::Edges::all((step % 5) as f32));
                        "update_style(padding)"
                    }
                };
                *coverage.entry(op).or_default() += 1;
                compare(step, op);
            }
            // 删一棵子树:结构变更里唯一会让节点消失的那种
            if views.len() > 10 {
                let victim = views.remove(5);
                if victim != doc.root() {
                    doc.remove(victim);
                    *coverage.entry("remove(subtree)").or_default() += 1;
                    compare(999, "remove(subtree)");
                }
            }
        }

        println!("[fuzz] 操作覆盖:{coverage:?}");
        for op in [
            "set_text(Text/Button)",
            "set_text(Checkbox)",
            "set_checked",
            "set_multiline",
            "apply_edit",
            "set_placeholder",
            "update_style(fg)",
            "update_style(gap)",
            "update_style(width)",
            "update_style(font_size)",
            "update_style(padding)",
            "set_scroll",
            "set_content_override",
            "append(new)",
            "append(reparent)",
            "remove(subtree)",
        ] {
            assert!(
                coverage.get(op).copied().unwrap_or(0) > 0,
                "操作 {op} 一次都没跑到 —— fuzz 已经退化成假绿,覆盖表:{coverage:?}"
            );
        }
    }

    /// 调研 23 §2.6 触发线探针:30k 节点全量档 build+layout 的 2ms 触发线
    /// **已确认越线**(2026-07-18 实测 release ≈130–160ms:taffy 裸 compute
    /// ~45ms + 叶子 measure ~70ms + build ~30ms)→ 按预案启动"Blitz 式低层
    /// trait 增量布局"升级路径(档 B 欠账,2–3 人周);全量大树的档 A 出路
    /// 仍是虚拟化(1M 虚拟化 p99=5.56ms 达标,ADR-9)。
    /// 这里只设灾难性回归上限;`cargo test --release -- layout_30k --nocapture` 看真值
    #[test]
    fn layout_30k_full_tree_budget_probe() {
        // **两个探针,因为量尺本身会骗人**:文本 measure 走 text.rs 的两代缓存,
        // 而缓存键是(文本, 字号, 折行宽)。全树共享两种串时,30000 个叶子只产生
        // 两个 distinct 键 —— 缓存永远命中,量到的是"没有 measure 成本的布局",
        // 比真实界面乐观三倍以上。真实界面每行文本都不一样。
        // 两个都留着:差值本身就是"measure 到底占多少"的读数。
        let build = |distinct: bool| {
            let doc = Doc::new();
            let (_, scope) = create_root(|| {
                for i in 0..6000 {
                    let row = doc.create_view();
                    doc.update_style(row, |s| s.direction = sv_ui::Direction::Row);
                    doc.append(doc.root(), row);
                    for j in 0..5 {
                        let t = if distinct {
                            doc.create_text(&format!("第 {i} 行第 {j} 列"))
                        } else {
                            doc.create_text(if j % 2 == 0 { "标签" } else { "value" })
                        };
                        doc.append(row, t);
                    }
                }
            });
            (doc, scope)
        };
        let measure = |doc: &Doc| {
            let _ = layout_tree_full(doc, 1920.0, 1080.0);
            let t = std::time::Instant::now();
            let layout = layout_tree_full(doc, 1920.0, 1080.0);
            (t.elapsed().as_secs_f64() * 1000.0, layout)
        };

        let (shared_doc, _s1) = build(false);
        let (shared_ms, shared_layout) = measure(&shared_doc);
        let (distinct_doc, _s2) = build(true);
        let (distinct_ms, distinct_layout) = measure(&distinct_doc);

        println!(
            "[probe] 30k 全量热布局:共享文本 {shared_ms:.2}ms / 逐行唯一 {distinct_ms:.2}ms\n             [probe] 差值即 measure 成本;逐行唯一才是真实界面的口径"
        );
        assert!(shared_layout.placed.len() > 30_000);
        assert!(distinct_layout.placed.len() > 30_000);
        if cfg!(not(debug_assertions)) {
            // 上限按"灾难性回归"设,不是性能目标 —— 这台机器上跑间抖动能到 2 倍,
            // 卡紧了只会变成一条随机红的测试。真正的性能追踪在 membench + CI bench job
            assert!(
                distinct_ms <= 800.0,
                "30k 逐行唯一文本布局 {distinct_ms:.2}ms 出现灾难性回归"
            );
        }
    }

    /// 超深嵌套**截断而不是爆栈**。栈溢出既 catch 不了也没有栈回溯,
    /// 是所有失败模式里最难查的一种;宁可界面缺一块并在日志里说清楚。
    /// 实测天花板约 400 层(Windows 主线程 1MB),上限设 256 留一倍余量
    #[test]
    fn deeply_nested_tree_truncates_instead_of_overflowing() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            // 600 层:旧版在这里直接栈溢出(membench --scene deep --depth 600 复现过)
            let mut parent = doc.root();
            for _ in 0..600 {
                let v = doc.create_view();
                doc.append(parent, v);
                parent = v;
            }
            // 最深处塞一个文本:被截断之后它不该出现在布局里
            let t = doc.create_text("最深处");
            doc.append(parent, t);
        });

        let layout = layout_tree_full(&doc, 480.0, 400.0);
        // 没崩就是主要结论;其次是"确实截断了":布局节点数远少于 601
        assert!(
            layout.placed.len() < 601,
            "超过上限的子树应被截断,实际 {} 个节点",
            layout.placed.len()
        );
        assert!(
            layout.placed.len() > 200,
            "上限以内的部分要照常布局,实际 {} 个",
            layout.placed.len()
        );
    }

    /// AccessKit 语义树金样(调研 24 P4:零窗口零平台):
    /// role/名称/bounds/焦点/动作面逐项断言
    #[test]
    fn a11y_roles_names_bounds_golden() {
        use accesskit::{Action, Role, Toggled};
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let t = doc.create_text("标题");
            doc.append(doc.root(), t);
            let b = doc.create_button("确定");
            doc.append(doc.root(), b);
            doc.set_on_click(b, || {});
            let c = doc.create_checkbox();
            doc.set_text(c, "同意");
            doc.set_checked(c, true);
            doc.append(doc.root(), c);
            let i = doc.create_text_input();
            doc.set_placeholder(i, "请输入");
            doc.append(doc.root(), i);
            doc.set_accessible_label(i, "用户名");
            doc.focus(b);
        });
        let placed = layout_tree(&doc, 480.0, 400.0);
        let update = build_tree_update(&doc, &placed, 2.0);

        let ids: Vec<sv_ui::ViewId> = doc.read(|inner| inner.nodes[inner.root].children.clone());
        let node_of = |vid: sv_ui::ViewId| {
            let nid = accesskit::NodeId(sv_ui::view_id_ffi(vid));
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == nid)
                .map(|(_, n)| n.clone())
                .expect("语义树应含该节点")
        };

        let text = node_of(ids[0]);
        assert_eq!(text.role(), Role::Label);
        assert_eq!(text.label(), Some("标题"));

        let btn = node_of(ids[1]);
        assert_eq!(btn.role(), Role::Button);
        assert_eq!(btn.label(), Some("确定"));
        assert!(btn.supports_action(Action::Click), "按钮应可点");
        assert!(btn.supports_action(Action::Focus), "按钮应可聚焦");

        let cb = node_of(ids[2]);
        assert_eq!(cb.role(), Role::CheckBox);
        assert_eq!(cb.toggled(), Some(Toggled::True), "勾选态应直通");

        let input = node_of(ids[3]);
        assert_eq!(input.role(), Role::TextInput);
        assert_eq!(input.label(), Some("用户名"), "aria-label 应覆盖占位符");

        // bounds:逻辑 rect × scale(与命中测试同源)
        let p = placed.iter().find(|p| p.id == ids[1]).unwrap();
        let b = btn.bounds().expect("按钮应有 bounds");
        assert_eq!(b.x0, (p.rect.x * 2.0) as f64);
        assert_eq!(b.y1, ((p.rect.y + p.rect.h) * 2.0) as f64);

        // focus 必填:当前焦点在按钮
        assert_eq!(update.focus, accesskit::NodeId(sv_ui::view_id_ffi(ids[1])));
        // 根与树信息
        assert!(update.tree.is_some());
    }

    /// AccessKit 动作回派(P5 纯逻辑面):Click/Focus/Blur → 场景树
    #[test]
    fn a11y_action_dispatch_roundtrip() {
        use accesskit::Action;
        use std::cell::RefCell;
        use std::rc::Rc;
        let doc = Doc::new();
        let clicks: Rc<RefCell<u32>> = Default::default();
        let c = clicks.clone();
        let btn = doc.create_button("加");
        doc.append(doc.root(), btn);
        doc.set_on_click(btn, move || *c.borrow_mut() += 1);

        let nid = accesskit::NodeId(sv_ui::view_id_ffi(btn));
        assert!(dispatch_action(&doc, Action::Click, nid));
        assert_eq!(*clicks.borrow(), 1, "Click 动作应走点击回调");
        assert!(dispatch_action(&doc, Action::Focus, nid));
        assert_eq!(doc.focused(), Some(btn), "Focus 动作应走焦点链");
        assert!(dispatch_action(&doc, Action::Blur, nid));
        assert_eq!(doc.focused(), None);
        // 已删节点的动作静默失败(世代键防复用)
        doc.remove(btn);
        assert!(!dispatch_action(&doc, Action::Click, nid));
    }

    // -----------------------------------------------------------------------
    // 调研 25:弹层体系验收(O1 锚定 / O2 关闭 / O3 模态 / O5 tooltip)
    // -----------------------------------------------------------------------

    use sv_reactive::state as ov_state;
    use sv_ui::{Anchor, CloseBehavior, OverlayLayer, OverlayOpts, Side, overlay_block};

    /// O1:弹层 Placed 追加在基础层之后(后画即在上)、dump 可见、命中优先弹层
    #[test]
    fn overlay_paints_after_base_and_hit_prefers_it() {
        let doc = Doc::new();
        let open = ov_state(true);
        let pop_clicks = std::rc::Rc::new(std::cell::RefCell::new(0));
        let pc = pop_clicks.clone();
        let (_, _scope) = create_root(|| {
            let btn = doc.create_button("底部按钮");
            doc.append(doc.root(), btn);
            doc.update_style(btn, |s| {
                s.width = Some(200.0);
                s.height = Some(60.0);
            });
            doc.set_on_click(btn, || {});
            overlay_block(
                &doc,
                move || open.get(),
                move || Anchor::Point(10.0, 10.0),
                OverlayOpts::default(),
                move |d, root| {
                    d.update_style(root, |s| {
                        s.width = Some(150.0);
                        s.height = Some(80.0);
                    });
                    let ob = d.create_button("弹层按钮");
                    d.append(root, ob);
                    let pc = pc.clone();
                    d.set_on_click(ob, move || *pc.borrow_mut() += 1);
                },
            );
        });
        assert!(
            doc.dump().contains("== overlay"),
            "dump 应含弹层段:{}",
            doc.dump()
        );
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let r = *layout.overlay_regions.first().expect("应有弹层区间");
        assert!(
            r.start > 0 && r.end == layout.placed.len(),
            "弹层应追加在末尾"
        );
        // 弹层按钮盖在底部按钮上方 → 重叠处优先命中弹层。
        //
        // **取样点必须离边界足够远**:原来打在 (30, 30),而弹层按钮实测是
        // `rect=(10.0, 10.0, 64.0, 20.3)` —— 下边界 30.3,只剩 **0.3px** 余量。
        // 按钮高度来自文本行高,而行高随字体版本浮动;本机绿、CI 的 macOS 与
        // Windows 双双红,就是这 0.3px 翻了面(本地探针量出来的)。
        // 改打按钮中心附近:横向 64 宽里取 20,纵向 20.3 高里取 15,
        // 两轴都留出**数倍于字体差异**的余量
        let hit = layout.hit_click(&doc, 20.0, 15.0).expect("应命中");
        assert!(
            layout.placed[r.start..r.end].iter().any(|p| p.id == hit),
            "重叠处应优先命中弹层"
        );
        // 关闭后区间消失、底部按钮恢复命中
        open.set(false);
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        assert!(layout.overlay_regions.is_empty());
        assert!(layout.hit_click(&doc, 20.0, 15.0).is_some());
    }

    /// O1:Below 锚定放不下时翻转 Above,最终 clamp 进窗口
    #[test]
    fn anchor_below_flips_when_clipped() {
        let doc = Doc::new();
        let open = ov_state(true);
        let anchor_btn = std::rc::Rc::new(std::cell::RefCell::new(None));
        let ab = anchor_btn.clone();
        let (_, _scope) = create_root(|| {
            let spacer = doc.create_view();
            doc.update_style(spacer, |s| s.height = Some(350.0));
            doc.append(doc.root(), spacer);
            let btn = doc.create_button("锚点");
            doc.append(doc.root(), btn);
            *ab.borrow_mut() = Some(btn);
            overlay_block(
                &doc,
                move || open.get(),
                move || Anchor::Node {
                    id: btn,
                    side: Side::Below,
                    gap: 4.0,
                },
                OverlayOpts::default(),
                |d, root| {
                    d.update_style(root, |s| {
                        s.width = Some(100.0);
                        s.height = Some(120.0);
                    });
                },
            );
        });
        // 窗口 400 高,锚点 y≈350,下方剩 ~30 放不下 120 → 应翻到上方
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let r = layout.overlay_regions[0];
        let overlay_rect = layout.placed[r.start].rect;
        let anchor_rect = layout
            .placed
            .iter()
            .find(|p| p.id == anchor_btn.borrow().unwrap())
            .unwrap()
            .rect;
        assert!(
            overlay_rect.y + overlay_rect.h <= anchor_rect.y + 0.5,
            "放不下应翻转到锚点上方:overlay={overlay_rect:?} anchor={anchor_rect:?}"
        );
        assert!(overlay_rect.y >= 0.0, "翻转后仍应在窗口内");
    }

    /// O2:点弹层外 dismiss(OnClickOutside 吞点击);Esc LIFO 逐层关
    #[test]
    fn click_outside_and_esc_dismiss_lifo() {
        use sv_ui::{Key, KeyEvent, Mods, dispatch_key};
        let doc = Doc::new();
        let open1 = ov_state(true);
        let open2 = ov_state(true);
        let (_, _scope) = create_root(|| {
            overlay_block(
                &doc,
                move || open1.get(),
                move || Anchor::Point(10.0, 10.0),
                OverlayOpts {
                    close: CloseBehavior::OnClickOutside,
                    on_dismiss: Some(std::rc::Rc::new(move || open1.set(false))),
                    ..Default::default()
                },
                |d, root| {
                    d.update_style(root, |s| {
                        s.width = Some(100.0);
                        s.height = Some(100.0);
                    });
                },
            );
            overlay_block(
                &doc,
                move || open2.get(),
                move || Anchor::Point(200.0, 10.0),
                OverlayOpts {
                    close: CloseBehavior::OnClickOutside,
                    on_dismiss: Some(std::rc::Rc::new(move || open2.set(false))),
                    ..Default::default()
                },
                |d, root| {
                    d.update_style(root, |s| {
                        s.width = Some(100.0);
                        s.height = Some(100.0);
                    });
                },
            );
        });
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        assert_eq!(layout.overlay_regions.len(), 2);
        // 点在最上层(弹层 2)之内:不 dismiss、不吞
        assert!(!overlay_click_gate(&doc, &layout, 250.0, 50.0));
        assert!(open2.get());
        // 点在其外:最上层先关,点击被吞
        assert!(overlay_click_gate(&doc, &layout, 400.0, 300.0));
        assert!(!open2.get(), "最上层应先关");
        assert!(open1.get(), "下层不受影响");
        // Esc:LIFO 关剩下的弹层 1
        dispatch_key(&doc, &KeyEvent::new(Key::Escape, Mods::NONE));
        assert!(!open1.get(), "Esc 应关最上层剩余弹层");
    }

    /// O3:modal 阻断底层命中;Tab 环限定弹层内;关闭恢复原焦点
    #[test]
    fn modal_blocks_base_and_traps_focus() {
        use sv_ui::{Key, KeyEvent, Mods, dispatch_key};
        let doc = Doc::new();
        let open = ov_state(false);
        let base_btn = std::rc::Rc::new(std::cell::RefCell::new(None));
        let bb = base_btn.clone();
        let (_, _scope) = create_root(|| {
            let btn = doc.create_button("底部");
            doc.append(doc.root(), btn);
            doc.set_on_click(btn, || {});
            *bb.borrow_mut() = Some(btn);
            overlay_block(
                &doc,
                move || open.get(),
                move || Anchor::WindowCenter,
                OverlayOpts {
                    modal: true,
                    close: CloseBehavior::None,
                    ..Default::default()
                },
                |d, root| {
                    d.update_style(root, |s| {
                        s.width = Some(200.0);
                        s.height = Some(100.0);
                    });
                    let ok = d.create_button("确定");
                    d.append(root, ok);
                    let cancel = d.create_button("取消");
                    d.append(root, cancel);
                },
            );
        });
        let base = base_btn.borrow().unwrap();
        doc.focus(base);
        // 打开 modal:焦点应移入弹层
        open.set(true);
        let focused = doc.focused().expect("modal 打开应带焦点");
        assert_ne!(focused, base, "焦点应离开底层");
        // Tab 环限定在弹层内(两个按钮来回)
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4 {
            seen.insert(doc.focused().unwrap());
            dispatch_key(&doc, &KeyEvent::new(Key::Tab, Mods::NONE));
        }
        assert_eq!(seen.len(), 2, "Tab 环应只在弹层两按钮间循环");
        assert!(!seen.contains(&base), "底层按钮不应进入 Tab 环");
        // 命中阻断:底层按钮不可点
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let base_rect = layout.placed.iter().find(|p| p.id == base).unwrap().rect;
        assert!(
            layout
                .hit_click(&doc, base_rect.x + 1.0, base_rect.y + 1.0)
                .is_none(),
            "modal 之下整体不可命中"
        );
        // 关闭恢复原焦点
        open.set(false);
        assert_eq!(doc.focused(), Some(base), "关闭应恢复原焦点");
    }

    /// O5:tooltip 悬停延时(代数计数防错位)+ Tooltip 层不可命中
    #[test]
    fn tooltip_delay_and_never_hit() {
        let doc = Doc::new();
        let target = std::rc::Rc::new(std::cell::RefCell::new(None));
        let t = target.clone();
        let (_, _scope) = create_root(|| {
            let btn = doc.create_button("悬停我");
            doc.append(doc.root(), btn);
            *t.borrow_mut() = Some(btn);
            sv_ui::tooltip(&doc, btn, 10, "提示内容", |d, root| {
                let txt = d.create_text("提示内容");
                d.append(root, txt);
            });
        });
        let btn = target.borrow().unwrap();
        // 悬停 → 延时后出现
        doc.pointer_enter_handler(btn).unwrap()();
        std::thread::sleep(std::time::Duration::from_millis(80));
        sv_ui::tasks::pump();
        assert!(
            doc.dump().contains("提示内容"),
            "延时后应出现:{}",
            doc.dump()
        );
        let layout = layout_tree_full(&doc, 480.0, 400.0);
        let r = layout
            .overlay_regions
            .iter()
            .find(|r| r.layer == OverlayLayer::Tooltip)
            .expect("应有 Tooltip 区间");
        for i in r.start..r.end {
            assert!(!layout.hit_allowed(i), "Tooltip 恒不可命中");
        }
        // 离开即隐;延时期间离开(代数变化)不应再打开
        doc.pointer_leave_handler(btn).unwrap()();
        assert!(!doc.dump().contains("提示内容"));
        doc.pointer_enter_handler(btn).unwrap()();
        doc.pointer_leave_handler(btn).unwrap()();
        std::thread::sleep(std::time::Duration::from_millis(80));
        sv_ui::tasks::pump();
        assert!(
            !doc.dump().contains("提示内容"),
            "代数已变,过期延时不应再打开"
        );
    }

    #[test]
    fn render_frame_produces_pixels() {
        let doc = Doc::new();
        let (_, _scope) = create_root(|| {
            let t = doc.create_text("你好,sv!");
            doc.append(doc.root(), t);
        });
        let (pixmap, layout) = render_frame(&doc, 200, 100, 1.0);
        assert!(!layout.placed.is_empty());
        // 画了黑色文字,不应全是白色像素
        let non_white = pixmap.pixels().iter().filter(|p| p.red() < 250).count();
        assert!(non_white > 10, "文字应该被光栅化出来,non_white={non_white}");
    }
}
