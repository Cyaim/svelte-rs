//! 窗口属性控制面(报告 29 §1.1 缺口的填补;Electron `BrowserWindow` 对标)。
//!
//! 三件套:
//! - [`WindowOptions`] —— **创建时**属性(标题/尺寸/约束/位置/无边框/置顶/
//!   全屏/图标…),经 [`WindowOptions::to_attributes`] 纯函数映射到 winit
//!   `WindowAttributes`(纯映射 → 单测钉死,无需真窗);
//! - [`WindowCtl`] —— **运行期**控制柄,按 Doc 归属查询([`window_of`]),
//!   方法全是对 winit `Window` 的薄转发(逻辑坐标口径,与模板层一致);
//! - 窗口级事件回调 —— [`set_on_file_drop`] (OS 文件拖入,winit `DroppedFile`
//!   **不带光标坐标**,故是窗口级而非节点级;报告 29 §3 事件面 #1)与
//!   [`set_on_theme_change`] (系统亮暗切换)。
//!
//! 注册表都是 thread_local(响应式同款单线程模型):Pane 创建时登记
//! 「Doc key → Arc&lt;Window&gt;」,关窗注销;回调按 Doc key 挂,窗还没建好时
//! 先挂上也行(派发时才查)。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use sv_ui::Doc;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{Fullscreen, Icon, Window, WindowAttributes, WindowLevel};

/// 创建时窗口属性(Electron `BrowserWindowConstructorOptions` 对标的 v0 面)。
///
/// 字段全部可缺省:`WindowOptions::default()` + 改想要的字段即可;
/// [`crate::run_app`]/[`crate::run_multi`] 旧签名等价于只设 `title`。
/// 尺寸/位置一律**逻辑像素**(DPI 无关,与模板层同口径)。
#[derive(Debug, Clone)]
pub struct WindowOptions {
    /// 窗口标题(默认空串)
    pub title: String,
    /// 内容区尺寸(默认 None = 480×400,沿用单窗时代的默认)
    pub inner_size: Option<(f64, f64)>,
    /// 内容区最小尺寸约束
    pub min_inner_size: Option<(f64, f64)>,
    /// 内容区最大尺寸约束
    pub max_inner_size: Option<(f64, f64)>,
    /// 初始外框位置(屏幕坐标;None = 系统摆放)
    pub position: Option<(f64, f64)>,
    /// 可否拖边调整大小(默认 true)
    pub resizable: bool,
    /// 系统边框/标题栏(默认 true;false = 无边框窗,Electron `frame:false`)
    pub decorations: bool,
    /// 透明窗(默认 false)。**CPU 后端注意**:内容区仍会画不透明底色,
    /// 透明只对不画底的区域生效;完整透明合成是 GPU 后端(vello)的事
    pub transparent: bool,
    /// 置顶(默认 false;Electron `alwaysOnTop`)
    pub always_on_top: bool,
    /// 启动即无边框全屏(默认 false;运行期切换用 [`WindowCtl::set_fullscreen`])
    pub fullscreen: bool,
    /// 启动即最大化(默认 false)
    pub maximized: bool,
    /// 窗口图标:RGBA8 像素 + 宽 + 高(任务栏/标题栏;None = 系统默认)
    pub icon_rgba: Option<(Vec<u8>, u32, u32)>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            inner_size: None,
            min_inner_size: None,
            max_inner_size: None,
            position: None,
            resizable: true,
            decorations: true,
            transparent: false,
            always_on_top: false,
            fullscreen: false,
            maximized: false,
            icon_rgba: None,
        }
    }
}

impl WindowOptions {
    /// 只设标题的便捷构造(= 旧 `run_app(title, …)` 的语义)
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// 纯映射到 winit `WindowAttributes`。**始终 `visible:false`**——
    /// AccessKit 要求 adapter 在窗口首次可见前创建,可见性由 Pane 建好后翻开
    /// (与单窗时代同序)。畸形图标(长宽×4 ≠ 字节数)静默忽略——图标是
    /// 装饰,不该让整个应用起不来;`log::warn!` 留痕。
    pub(crate) fn to_attributes(&self) -> WindowAttributes {
        let mut attrs = Window::default_attributes()
            .with_title(self.title.clone())
            .with_visible(false)
            .with_resizable(self.resizable)
            .with_decorations(self.decorations)
            .with_transparent(self.transparent)
            .with_maximized(self.maximized);
        let (w, h) = self.inner_size.unwrap_or((480.0, 400.0));
        attrs = attrs.with_inner_size(LogicalSize::new(w, h));
        if let Some((w, h)) = self.min_inner_size {
            attrs = attrs.with_min_inner_size(LogicalSize::new(w, h));
        }
        if let Some((w, h)) = self.max_inner_size {
            attrs = attrs.with_max_inner_size(LogicalSize::new(w, h));
        }
        if let Some((x, y)) = self.position {
            attrs = attrs.with_position(LogicalPosition::new(x, y));
        }
        if self.always_on_top {
            attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
        }
        if self.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        if let Some((rgba, w, h)) = &self.icon_rgba {
            match Icon::from_rgba(rgba.clone(), *w, *h) {
                Ok(icon) => attrs = attrs.with_window_icon(Some(icon)),
                Err(e) => log::warn!("窗口图标无效,已忽略:{e}"),
            }
        }
        attrs
    }
}

/// 系统主题(亮/暗)。winit `Theme` 的稳定再导出——消费方不必依赖 winit
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTheme {
    Light,
    Dark,
}

impl From<winit::window::Theme> for ColorTheme {
    fn from(t: winit::window::Theme) -> Self {
        match t {
            winit::window::Theme::Light => ColorTheme::Light,
            winit::window::Theme::Dark => ColorTheme::Dark,
        }
    }
}

/// 一块显示器的信息(Electron `screen.getAllDisplays` 对标)。
/// 尺寸/位置是**物理像素**(跨屏 DPI 可能不同,除以各自 `scale_factor` 得逻辑值)
#[derive(Debug, Clone)]
pub struct MonitorInfo {
    /// 平台显示器名(有些平台拿不到)
    pub name: Option<String>,
    /// 物理分辨率 (宽, 高)
    pub size: (u32, u32),
    /// 在虚拟桌面里的物理位置 (x, y)
    pub position: (i32, i32),
    /// DPI 缩放
    pub scale_factor: f64,
    /// 刷新率(毫赫兹;拿不到为 None)
    pub refresh_rate_millihertz: Option<u32>,
}

fn monitor_info(m: &winit::monitor::MonitorHandle) -> MonitorInfo {
    MonitorInfo {
        name: m.name(),
        size: (m.size().width, m.size().height),
        position: (m.position().x, m.position().y),
        scale_factor: m.scale_factor(),
        refresh_rate_millihertz: m.refresh_rate_millihertz(),
    }
}

/// 运行期窗口控制柄([`window_of`] 取得;Electron `BrowserWindow` 实例方法对标)。
///
/// 方法全是对 winit `Window` 的薄转发,坐标口径**逻辑像素**。句柄可 clone、
/// 可存进闭包(内部 `Arc<Window>`);窗口关闭后残留句柄的调用是无害 no-op
/// (winit 层面窗口已销毁的调用被忽略)。
#[derive(Clone)]
pub struct WindowCtl {
    pub(crate) window: Arc<Window>,
}

impl WindowCtl {
    /// 运行期改标题(Electron `setTitle`)
    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    /// 请求改内容区尺寸(逻辑像素;Electron `setSize`)。
    /// 平台可能拒绝/钳制,以随后的 Resized 事件为准
    pub fn set_inner_size(&self, w: f64, h: f64) {
        let _ = self.window.request_inner_size(LogicalSize::new(w, h));
    }

    /// 当前内容区尺寸(逻辑像素)
    pub fn inner_size(&self) -> (f64, f64) {
        let s = self
            .window
            .inner_size()
            .to_logical::<f64>(self.scale_factor());
        (s.width, s.height)
    }

    /// 尺寸约束(逻辑像素;None = 解除;Electron `setMinimumSize`/`setMaximumSize`)
    pub fn set_min_inner_size(&self, size: Option<(f64, f64)>) {
        self.window
            .set_min_inner_size(size.map(|(w, h)| LogicalSize::new(w, h)));
    }

    pub fn set_max_inner_size(&self, size: Option<(f64, f64)>) {
        self.window
            .set_max_inner_size(size.map(|(w, h)| LogicalSize::new(w, h)));
    }

    /// 移动窗口(外框逻辑坐标;Electron `setPosition`)
    pub fn set_outer_position(&self, x: f64, y: f64) {
        self.window.set_outer_position(LogicalPosition::new(x, y));
    }

    /// 外框位置(逻辑坐标;最小化等状态下拿不到为 None)
    pub fn outer_position(&self) -> Option<(f64, f64)> {
        self.window.outer_position().ok().map(|p| {
            let p = p.to_logical::<f64>(self.scale_factor());
            (p.x, p.y)
        })
    }

    pub fn set_resizable(&self, resizable: bool) {
        self.window.set_resizable(resizable);
    }

    /// 系统边框/标题栏开关(Electron `frame` 的运行期版)
    pub fn set_decorations(&self, decorations: bool) {
        self.window.set_decorations(decorations);
    }

    /// 置顶开关(Electron `setAlwaysOnTop`)
    pub fn set_always_on_top(&self, on_top: bool) {
        self.window.set_window_level(if on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        });
    }

    /// 无边框全屏开关(当前显示器;Electron `setFullScreen`)
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.window
            .set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
    }

    pub fn is_fullscreen(&self) -> bool {
        self.window.fullscreen().is_some()
    }

    pub fn set_maximized(&self, maximized: bool) {
        self.window.set_maximized(maximized);
    }

    pub fn is_maximized(&self) -> bool {
        self.window.is_maximized()
    }

    pub fn set_minimized(&self, minimized: bool) {
        self.window.set_minimized(minimized);
    }

    /// 显隐(Electron `show`/`hide`)
    pub fn set_visible(&self, visible: bool) {
        self.window.set_visible(visible);
    }

    /// 运行期换图标(RGBA8;畸形数据忽略并 warn,同创建时语义)
    pub fn set_icon_rgba(&self, rgba: Vec<u8>, w: u32, h: u32) {
        match Icon::from_rgba(rgba, w, h) {
            Ok(icon) => self.window.set_window_icon(Some(icon)),
            Err(e) => log::warn!("窗口图标无效,已忽略:{e}"),
        }
    }

    /// 抢焦点(Electron `focus`)
    pub fn focus(&self) {
        self.window.focus_window();
    }

    pub fn has_focus(&self) -> bool {
        self.window.has_focus()
    }

    /// 任务栏/程序坞注意提示(Electron `flashFrame`;None 类型由平台选默认)
    pub fn request_user_attention(&self) {
        self.window
            .request_user_attention(Some(winit::window::UserAttentionType::Informational));
    }

    /// 系统当前主题(拿不到为 None;变化回调见 [`set_on_theme_change`])
    pub fn theme(&self) -> Option<ColorTheme> {
        self.window.theme().map(Into::into)
    }

    pub fn scale_factor(&self) -> f64 {
        self.window.scale_factor()
    }

    /// 本窗所在显示器
    pub fn current_monitor(&self) -> Option<MonitorInfo> {
        self.window.current_monitor().map(|m| monitor_info(&m))
    }

    /// 主显示器
    pub fn primary_monitor(&self) -> Option<MonitorInfo> {
        self.window.primary_monitor().map(|m| monitor_info(&m))
    }

    /// 全部显示器(Electron `screen.getAllDisplays`)
    pub fn monitors(&self) -> Vec<MonitorInfo> {
        self.window
            .available_monitors()
            .map(|m| monitor_info(&m))
            .collect()
    }

    /// 关闭本窗(Electron `close`)。走与点 ✕ 相同的路径:Pane 移除、
    /// 关最后一窗退事件循环。实现是催一次「检查关闭标记」——直接在回调里
    /// 拆 Pane 会撞上借用(回调正被该 Pane 调用),故标记 + 事件循环兑现
    pub fn close(&self) {
        CLOSE_REQUESTS.with(|c| c.borrow_mut().push(self.window.id()));
        // 催一帧让事件循环立刻醒来处理(request_redraw 是最轻的唤醒手段)
        self.window.request_redraw();
    }
}

/// OS 文件拖放的窗口级事件(winit `DroppedFile`/`HoveredFile` 的稳定再导出)。
///
/// **无光标坐标**(winit 0.30 窗口级事件如此,报告 29 §3 的订正),要按
/// 落点分区得配合 [`crate::run_app`] 后每帧 `onpointermove` 自记的最近位置。
/// 多文件拖入 = 逐文件各来一次 `Hovered`/`Dropped`。
#[derive(Debug, Clone)]
pub enum FileDropEvent {
    /// 文件悬停进入窗口(可用于高亮拖放区)
    Hovered(PathBuf),
    /// 文件落下
    Dropped(PathBuf),
    /// 悬停取消(拖出窗口/按 Esc)
    HoveredCancelled,
}

// ---------------------------------------------------------------------------
// thread_local 注册表(单线程模型;Pane 建/关时登记/注销)
// ---------------------------------------------------------------------------

/// 按 Doc key 挂的回调表(文件拖放/主题变化共用的形状)
type Handlers<E> = RefCell<HashMap<usize, Rc<dyn Fn(E)>>>;

thread_local! {
    /// Doc key → 窗口(WindowCtl 查询面)
    static WINDOWS: RefCell<HashMap<usize, Arc<Window>>> = RefCell::new(HashMap::new());
    /// Doc key → 文件拖放回调
    static FILE_DROP: Handlers<FileDropEvent> = RefCell::new(HashMap::new());
    /// Doc key → 主题变化回调
    static THEME_CHANGE: Handlers<ColorTheme> = RefCell::new(HashMap::new());
    /// WindowCtl::close 的待办(事件循环每帧兑现;见 close 的借用说明)
    pub(crate) static CLOSE_REQUESTS: RefCell<Vec<winit::window::WindowId>> =
        const { RefCell::new(Vec::new()) };
    /// open_window 的待办(批末兑现成 Pane;BuildFn !Send,队列纯本线程)
    static PENDING_OPEN: RefCell<Vec<(WindowOptions, crate::BuildFn)>> =
        const { RefCell::new(Vec::new()) };
    /// 催醒句柄(wire_globals 时装上;None = 事件循环未运行)
    static OPEN_WAKER: RefCell<Option<winit::event_loop::EventLoopProxy<crate::UserEvent>>> =
        const { RefCell::new(None) };
}

/// 事件循环启动时装催醒句柄(wire_globals 调)
pub(crate) fn set_open_waker(proxy: winit::event_loop::EventLoopProxy<crate::UserEvent>) {
    OPEN_WAKER.with(|w| *w.borrow_mut() = Some(proxy));
}

/// 取走全部待开窗请求(App 批末兑现)
pub(crate) fn take_pending_open() -> Vec<(WindowOptions, crate::BuildFn)> {
    PENDING_OPEN.with(|p| p.borrow_mut().split_off(0))
}

/// 运行期动态开新窗(Electron 运行期 `new BrowserWindow`;报告 29 §1.1 的
/// 最后一个 ❌)。事件循环运行中随时可调(事件回调/菜单/托盘/热键里都行):
/// 请求入 thread_local 队列 + 催醒事件循环,批末兑现成新 Pane。
/// 新窗与既有窗共享同一线程内响应式运行时(跨窗联动照旧免费)。
///
/// 事件循环未运行(离屏路径 / `run_app` 之前)返回 false + warn。
/// **`BuildFn` 是 `!Send`,本函数只能在事件循环线程调**(单线程模型下自然满足)。
pub fn open_window(
    options: WindowOptions,
    build: impl FnOnce(&Doc, sv_ui::ViewId) + 'static,
) -> bool {
    let awake = OPEN_WAKER.with(|w| {
        w.borrow().as_ref().map(|proxy| {
            let _ = proxy.send_event(crate::UserEvent::Wake);
        })
    });
    if awake.is_none() {
        log::warn!("open_window:事件循环未运行(离屏路径?),请求被丢弃");
        return false;
    }
    PENDING_OPEN.with(|p| p.borrow_mut().push((options, Box::new(build))));
    true
}

/// 取一个 Doc 所属窗口的控制柄。
///
/// 开窗路径下(`run_app`/`run_multi`)build 闭包与一切事件回调里都可用;
/// 离屏/测试路径没有窗,恒 None(窗口控制代码自然跳过,离屏测试不炸)。
pub fn window_of(doc: &Doc) -> Option<WindowCtl> {
    WINDOWS.with(|w| {
        w.borrow().get(&doc.key()).map(|win| WindowCtl {
            window: win.clone(),
        })
    })
}

/// 挂 OS 文件拖放回调(窗口级;后设覆盖先设)。窗还没建好时先挂上也行——
/// 派发按 Doc key 查表。离屏路径永远不派发(没有窗)。
pub fn set_on_file_drop(doc: &Doc, f: impl Fn(FileDropEvent) + 'static) {
    FILE_DROP.with(|m| m.borrow_mut().insert(doc.key(), Rc::new(f)));
}

/// 挂系统主题(亮/暗)变化回调(后设覆盖先设)。当前值查 [`WindowCtl::theme`]
pub fn set_on_theme_change(doc: &Doc, f: impl Fn(ColorTheme) + 'static) {
    THEME_CHANGE.with(|m| m.borrow_mut().insert(doc.key(), Rc::new(f)));
}

// ---- Pane 侧接线(crate 内部) ----

pub(crate) fn register_window(doc_key: usize, window: Arc<Window>) {
    WINDOWS.with(|w| w.borrow_mut().insert(doc_key, window));
}

/// 关窗清理:窗口表 + 两张回调表一起清,防 Doc key(指针值)复用串台
pub(crate) fn unregister_window(doc_key: usize) {
    WINDOWS.with(|w| w.borrow_mut().remove(&doc_key));
    FILE_DROP.with(|m| m.borrow_mut().remove(&doc_key));
    THEME_CHANGE.with(|m| m.borrow_mut().remove(&doc_key));
}

/// 文件拖放派发(clone 出回调再调,不持表借用——回调里可再挂回调)
pub(crate) fn dispatch_file_drop(doc_key: usize, ev: FileDropEvent) {
    let cb = FILE_DROP.with(|m| m.borrow().get(&doc_key).cloned());
    if let Some(cb) = cb {
        cb(ev);
    }
}

pub(crate) fn dispatch_theme_change(doc_key: usize, theme: ColorTheme) {
    let cb = THEME_CHANGE.with(|m| m.borrow().get(&doc_key).cloned());
    if let Some(cb) = cb {
        cb(theme);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 创建时选项 → winit 属性的纯映射(字段全 pub,无需真窗)。
    /// 可见性恒 false(AccessKit 前置),尺寸缺省 480×400(单窗时代默认)。
    #[test]
    fn options_map_to_winit_attributes() {
        let attrs = WindowOptions::default().to_attributes();
        assert_eq!(attrs.title, "");
        assert!(!attrs.visible, "AccessKit 前置:创建时必须隐身");
        assert!(attrs.resizable && attrs.decorations && !attrs.transparent);
        assert_eq!(
            attrs.inner_size,
            Some(LogicalSize::new(480.0, 400.0).into()),
            "缺省尺寸应是单窗时代的 480×400"
        );
        assert!(attrs.min_inner_size.is_none() && attrs.max_inner_size.is_none());
        assert!(matches!(attrs.window_level, WindowLevel::Normal));
        assert!(attrs.fullscreen.is_none() && !attrs.maximized);

        let full = WindowOptions {
            title: "工具窗".into(),
            inner_size: Some((800.0, 600.0)),
            min_inner_size: Some((320.0, 240.0)),
            max_inner_size: Some((1600.0, 1200.0)),
            position: Some((100.0, 50.0)),
            resizable: false,
            decorations: false,
            transparent: true,
            always_on_top: true,
            fullscreen: true,
            maximized: true,
            // 1×1 合法图标
            icon_rgba: Some((vec![255, 0, 0, 255], 1, 1)),
        }
        .to_attributes();
        assert_eq!(full.title, "工具窗");
        assert_eq!(full.inner_size, Some(LogicalSize::new(800.0, 600.0).into()));
        assert_eq!(
            full.min_inner_size,
            Some(LogicalSize::new(320.0, 240.0).into())
        );
        assert_eq!(
            full.max_inner_size,
            Some(LogicalSize::new(1600.0, 1200.0).into())
        );
        assert_eq!(
            full.position,
            Some(LogicalPosition::new(100.0, 50.0).into())
        );
        assert!(!full.resizable && !full.decorations && full.transparent && full.maximized);
        assert!(matches!(full.window_level, WindowLevel::AlwaysOnTop));
        assert!(full.fullscreen.is_some(), "应是无边框全屏");
        assert!(full.window_icon.is_some(), "合法 RGBA 应成图标");
    }

    /// 畸形图标忽略不炸(图标是装饰,不该让应用起不来)
    #[test]
    fn bad_icon_is_ignored_not_fatal() {
        let attrs = WindowOptions {
            icon_rgba: Some((vec![1, 2, 3], 2, 2)), // 3 字节 ≠ 2×2×4
            ..Default::default()
        }
        .to_attributes();
        assert!(attrs.window_icon.is_none(), "畸形图标应被忽略");
    }

    /// 回调注册表:按 Doc key 挂/派发/注销;关窗把两张回调表一并清
    /// (Doc key 是指针值,可能复用——不清会串到下一个 Doc)
    #[test]
    fn drop_and_theme_registries_dispatch_by_doc_key() {
        use std::cell::RefCell as Cell2;
        let doc = Doc::new();
        let other = Doc::new();
        let seen: Rc<Cell2<Vec<String>>> = Rc::new(Cell2::new(Vec::new()));
        {
            let seen = seen.clone();
            set_on_file_drop(&doc, move |ev| {
                seen.borrow_mut().push(format!("{ev:?}"));
            });
        }
        {
            let seen = seen.clone();
            set_on_theme_change(&doc, move |t| {
                seen.borrow_mut().push(format!("theme:{t:?}"));
            });
        }
        // 别的 Doc 的派发不落到本回调
        dispatch_file_drop(other.key(), FileDropEvent::HoveredCancelled);
        assert!(seen.borrow().is_empty(), "不同 Doc 不应串台");

        dispatch_file_drop(doc.key(), FileDropEvent::Dropped(PathBuf::from("a.txt")));
        dispatch_theme_change(doc.key(), ColorTheme::Dark);
        assert_eq!(seen.borrow().len(), 2);
        assert!(seen.borrow()[0].contains("a.txt"));
        assert!(seen.borrow()[1].contains("Dark"));

        // 注销后不再派发
        unregister_window(doc.key());
        dispatch_file_drop(doc.key(), FileDropEvent::HoveredCancelled);
        dispatch_theme_change(doc.key(), ColorTheme::Light);
        assert_eq!(seen.borrow().len(), 2, "注销后回调不应再触发");
    }

    /// 离屏路径(无窗)下 window_of 恒 None——窗口控制代码自然跳过
    #[test]
    fn window_of_is_none_offscreen() {
        assert!(window_of(&Doc::new()).is_none());
    }
}
