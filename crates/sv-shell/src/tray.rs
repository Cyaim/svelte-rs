//! 系统托盘(Electron `Tray` 对标;feature `tray`,tray-icon 后端)。
//!
//! v0 形态:**应用一个托盘**(Electron 多托盘极少用),图标 + tooltip +
//! 托盘菜单(复用 [`crate::menu::MenuEntry`] 声明;左键默认弹菜单——
//! tray-icon 的平台惯例默认)。菜单点击与应用菜单走同一条 muda 事件通道,
//! 由 `menu::pump_menu_events` 按 id 归属路由。
//!
//! **Linux 不支持 v0**(tray-icon 在 linux 要求 gtk 事件线程):返回 false +
//! `log::warn!`。托盘图标点击事件(非菜单)v0 不暴露——常驻交互请走菜单。

use std::cell::RefCell;
// 只有 win/mac 分支用得到:linux 整块降级,不带门的话原生道 clippy 红
#[cfg(any(target_os = "windows", target_os = "macos"))]
use std::collections::HashSet;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use std::rc::Rc;

use crate::menu::MenuEntry;

/// 托盘配置。`icon_rgba`:RGBA8 像素 + 宽 + 高(托盘必须有图标)
#[derive(Debug, Clone)]
pub struct TrayOptions {
    pub icon_rgba: (Vec<u8>, u32, u32),
    /// 悬停提示(Electron `setToolTip`)
    pub tooltip: Option<String>,
    /// 托盘菜单(空 = 无菜单,纯图标)
    pub menu: Vec<MenuEntry>,
}

thread_local! {
    /// 应用唯一托盘(持有权 = 托盘存活;drop = 从系统托盘区消失)
    static TRAY: RefCell<Option<tray_icon::TrayIcon>> = const { RefCell::new(None) };
}

/// 装/换应用托盘(重复调用 = 整体替换)。成功 true;linux false + warn。
/// `on_menu_action` 收到被点菜单项的 id。
///
/// Electron 对标:`new Tray(icon)` + `tray.setContextMenu(...)`
pub fn set_tray(opts: &TrayOptions, on_menu_action: impl Fn(&str) + 'static) -> bool {
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (opts, on_menu_action);
        log::warn!("set_tray:linux v0 不支持(tray-icon 需 gtk 事件线程)");
        false
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let (rgba, w, h) = opts.icon_rgba.clone();
        let icon = match tray_icon::Icon::from_rgba(rgba, w, h) {
            Ok(i) => i,
            Err(e) => {
                log::warn!("托盘图标无效:{e}");
                return false;
            }
        };
        let mut builder = tray_icon::TrayIconBuilder::new().with_icon(icon);
        if let Some(tip) = &opts.tooltip {
            builder = builder.with_tooltip(tip);
        }
        let mut ids = HashSet::new();
        if !opts.menu.is_empty() {
            crate::menu::collect_ids(&opts.menu, &mut ids);
            builder = builder.with_menu(Box::new(crate::menu::build_menu_for_tray(&opts.menu)));
        }
        match builder.build() {
            Ok(tray) => {
                // 菜单点击路由(与应用菜单同通道,按 id 归属分派)
                crate::menu::set_tray_menu_route(ids, Rc::new(on_menu_action));
                TRAY.with(|t| *t.borrow_mut() = Some(tray));
                true
            }
            Err(e) => {
                log::warn!("托盘创建失败:{e}");
                false
            }
        }
    }
}

/// 摘掉托盘(Electron `tray.destroy()`)。没装过则 no-op
pub fn remove_tray() {
    TRAY.with(|t| *t.borrow_mut() = None);
    crate::menu::clear_tray_menu_route();
}
