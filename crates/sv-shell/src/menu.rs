//! 原生菜单(Electron `Menu` 对标;feature `menu`,muda 后端)。
//!
//! 两个入口(本页下方):
//! - `set_app_menu` —— 窗口菜单栏(Windows)/ 应用菜单(macOS,全局一份);
//! - `show_context_menu` —— **原生**右键菜单(配 `oncontextmenu` 事件用;
//!   自绘 overlay 菜单仍在,要统一视觉用自绘、要系统外观用这个)。
//!
//! **Linux 不支持**(muda 的菜单栏只接 gtk 窗,winit 非 gtk):调用返回
//! false + `log::warn!`,应用照常跑——与 GNOME 桌面"应用没有菜单栏"的
//! 现实一致,linux 上请用自绘 overlay 菜单。
//!
//! 菜单项声明是纯数据 `MenuEntry`(可单测);点击经 muda 的事件通道在
//! 事件循环 `about_to_wait` 里统一泵出(`pump_menu_events`,crate 内部),
//! 按 **id 归属**路由到注册时给的回调——回调里写 signal 即可驱动 UI(帧对齐照常)。
//!
//! 已知限制(v0):Windows 下菜单**加速键的按键触发**需要往消息循环里接
//! `TranslateAcceleratorW`,未接——加速键会显示在菜单上,按键请用应用内
//! 快捷键层(shortcuts)承接;菜单**点击**不受影响。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use sv_ui::Doc;

/// 菜单项声明(纯数据,平台无关)。
#[derive(Debug, Clone)]
pub enum MenuEntry {
    /// 可点动作项。`id` 是回调收到的标识;`accelerator` 形如 `"Ctrl+O"`/
    /// `"CmdOrCtrl+Shift+S"`(muda 语法;解析失败则无加速键 + warn)
    Action {
        id: String,
        label: String,
        accelerator: Option<String>,
        enabled: bool,
    },
    /// 分隔线
    Separator,
    /// 子菜单
    Submenu {
        label: String,
        items: Vec<MenuEntry>,
    },
}

impl MenuEntry {
    /// 常用形态:启用、无加速键
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        MenuEntry::Action {
            id: id.into(),
            label: label.into(),
            accelerator: None,
            enabled: true,
        }
    }

    /// 带加速键的动作项
    pub fn action_accel(
        id: impl Into<String>,
        label: impl Into<String>,
        accel: impl Into<String>,
    ) -> Self {
        MenuEntry::Action {
            id: id.into(),
            label: label.into(),
            accelerator: Some(accel.into()),
            enabled: true,
        }
    }

    pub fn submenu(label: impl Into<String>, items: Vec<MenuEntry>) -> Self {
        MenuEntry::Submenu {
            label: label.into(),
            items,
        }
    }
}

/// 声明树里收集全部动作 id(事件路由的归属集;重复 id 只会都路由到同一回调,
/// 不报错——同一菜单里复用 id 是调用方自己的语义)
pub(crate) fn collect_ids(entries: &[MenuEntry], out: &mut HashSet<String>) {
    for e in entries {
        match e {
            MenuEntry::Action { id, .. } => {
                out.insert(id.clone());
            }
            MenuEntry::Submenu { items, .. } => collect_ids(items, out),
            MenuEntry::Separator => {}
        }
    }
}

/// 声明 → muda 菜单项(递归)。加速键解析失败降级为无加速键 + warn
fn build_items(entries: &[MenuEntry]) -> Vec<Box<dyn muda::IsMenuItem>> {
    let mut out: Vec<Box<dyn muda::IsMenuItem>> = Vec::new();
    for e in entries {
        match e {
            MenuEntry::Action {
                id,
                label,
                accelerator,
                enabled,
            } => {
                let accel = accelerator.as_ref().and_then(|s| {
                    s.parse::<muda::accelerator::Accelerator>()
                        .map_err(|e| log::warn!("加速键 `{s}` 解析失败,忽略:{e}"))
                        .ok()
                });
                out.push(Box::new(muda::MenuItem::with_id(
                    id.clone(),
                    label,
                    *enabled,
                    accel,
                )));
            }
            MenuEntry::Separator => {
                out.push(Box::new(muda::PredefinedMenuItem::separator()));
            }
            MenuEntry::Submenu { label, items } => {
                let sub = muda::Submenu::new(label, true);
                for item in build_items(items) {
                    if let Err(e) = sub.append(item.as_ref()) {
                        log::warn!("子菜单项添加失败:{e}");
                    }
                }
                out.push(Box::new(sub));
            }
        }
    }
    out
}

fn build_menu(entries: &[MenuEntry]) -> muda::Menu {
    let menu = muda::Menu::new();
    for item in build_items(entries) {
        if let Err(e) = menu.append(item.as_ref()) {
            log::warn!("菜单项添加失败:{e}");
        }
    }
    menu
}

/// 一次菜单注册:muda 菜单本体(持有权 = 菜单存活)+ id 归属集 + 回调
struct MenuReg {
    _menu: muda::Menu,
    ids: HashSet<String>,
    handler: Rc<dyn Fn(&str)>,
}

/// 托盘菜单路由项:id 归属集 + 回调(托盘本体在 tray.rs 持有)
type TrayRoute = (HashSet<String>, Rc<dyn Fn(&str)>);

thread_local! {
    /// Doc key → 应用菜单(窗口菜单栏)
    static APP_MENUS: RefCell<HashMap<usize, MenuReg>> = RefCell::new(HashMap::new());
    /// 最近一次弹出的原生右键菜单(同一时刻最多一个在屏)
    static CONTEXT: RefCell<Option<MenuReg>> = const { RefCell::new(None) };
    static TRAY_MENU: RefCell<Option<TrayRoute>> = const { RefCell::new(None) };
}

#[cfg(target_os = "windows")]
fn hwnd_of(window: &winit::window::Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// 设置窗口菜单栏(Windows:该 Doc 所属窗;macOS:应用级全局菜单,后设胜)。
/// 成功 true;linux / 离屏(无窗)false + warn。回调收到被点项的 id。
/// 同窗重复调用 = 整体替换(Windows `SetMenu` 语义)。
///
/// **多窗注意**:muda 的事件通道只带 item id 不带窗口——**多个窗的菜单请用
/// 各自不重复的 id**(如 `"a:open"`/`"b:open"`),同 id 会路由到先注册的窗。
///
/// Electron 对标:`Menu.setApplicationMenu(Menu.buildFromTemplate(...))`
pub fn set_app_menu(doc: &Doc, entries: &[MenuEntry], on_action: impl Fn(&str) + 'static) -> bool {
    let menu = build_menu(entries);
    let mut ids = HashSet::new();
    collect_ids(entries, &mut ids);

    #[cfg(target_os = "windows")]
    let ok = {
        let Some(ctl) = crate::window::window_of(doc) else {
            log::warn!("set_app_menu:该 Doc 没有窗口(离屏路径?)");
            return false;
        };
        let Some(hwnd) = hwnd_of(&ctl.window) else {
            log::warn!("set_app_menu:拿不到 HWND");
            return false;
        };
        // SAFETY:hwnd 来自本线程存活的 winit 窗口;muda 要求的就是这个窗柄
        match unsafe { menu.init_for_hwnd(hwnd) } {
            Ok(()) => true,
            Err(e) => {
                log::warn!("菜单栏初始化失败:{e}");
                false
            }
        }
    };
    #[cfg(target_os = "macos")]
    let ok = {
        // macOS 菜单是应用级的(不挂窗);窗口归属仅用于注册表键
        menu.init_for_nsapp();
        true
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let ok = {
        log::warn!("set_app_menu:linux 无原生菜单栏支持(muda 需 gtk 窗),请用自绘 overlay 菜单");
        false
    };

    if ok {
        APP_MENUS.with(|m| {
            m.borrow_mut().insert(
                doc.key(),
                MenuReg {
                    _menu: menu,
                    ids,
                    handler: Rc::new(on_action),
                },
            )
        });
    }
    ok
}

/// 弹**原生**右键菜单(阻塞到用户选择/取消;点选经回调派发 id)。
/// `at`:窗口内逻辑坐标(None = 当前光标处)。成功弹出 true。
///
/// 典型用法:`oncontextmenu={|x, y| …show_context_menu(&doc, 项表, 回调, Some((x,y)))}`
pub fn show_context_menu(
    doc: &Doc,
    entries: &[MenuEntry],
    on_action: impl Fn(&str) + 'static,
    at: Option<(f64, f64)>,
) -> bool {
    let menu = build_menu(entries);
    let mut ids = HashSet::new();
    collect_ids(entries, &mut ids);
    // 先登记再弹:Windows 的 TrackPopupMenu 阻塞,事件在弹出期间产生
    CONTEXT.with(|c| {
        *c.borrow_mut() = Some(MenuReg {
            _menu: menu.clone(),
            ids,
            handler: Rc::new(on_action),
        })
    });

    #[cfg(target_os = "windows")]
    {
        let Some(ctl) = crate::window::window_of(doc) else {
            log::warn!("show_context_menu:该 Doc 没有窗口(离屏路径?)");
            return false;
        };
        let Some(hwnd) = hwnd_of(&ctl.window) else {
            return false;
        };
        let pos =
            at.map(|(x, y)| muda::dpi::Position::Logical(muda::dpi::LogicalPosition::new(x, y)));
        use muda::ContextMenu;
        // SAFETY:同 set_app_menu——本线程存活窗口的 HWND
        unsafe { menu.show_context_menu_for_hwnd(hwnd, pos) }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (doc, at);
        log::warn!(
            "show_context_menu:当前平台未接原生右键菜单(macOS 需 NSView 句柄接线,linux 无支持),请用自绘 overlay 菜单"
        );
        false
    }
}

/// 移除一个 Doc 的应用菜单注册(窗口关闭时由壳层调;手动摘菜单也可用)
pub fn remove_app_menu(doc_key: usize) {
    APP_MENUS.with(|m| m.borrow_mut().remove(&doc_key));
}

/// 托盘菜单构建(tray.rs 用;同一份声明 → muda 菜单)。
/// cfg 与唯一调用方对齐:tray.rs 的 linux 分支整块降级,这两个函数在
/// linux 上无人调用,不带平台门的话原生道 clippy(ubuntu)按 dead_code 红
#[cfg(all(feature = "tray", any(target_os = "windows", target_os = "macos")))]
pub(crate) fn build_menu_for_tray(entries: &[MenuEntry]) -> muda::Menu {
    build_menu(entries)
}

/// 托盘菜单归属登记(tray.rs 用;id 集 + 回调)。cfg 理由同上
#[cfg(all(feature = "tray", any(target_os = "windows", target_os = "macos")))]
pub(crate) fn set_tray_menu_route(ids: HashSet<String>, handler: Rc<dyn Fn(&str)>) {
    TRAY_MENU.with(|t| *t.borrow_mut() = Some((ids, handler)));
}

pub(crate) fn clear_tray_menu_route() {
    TRAY_MENU.with(|t| *t.borrow_mut() = None);
}

/// 菜单事件泵:muda 把所有菜单(菜单栏/右键/托盘)的点击都发进同一条通道,
/// 这里按 **id 归属**路由到对应回调。事件循环每轮 `about_to_wait` 调一次
/// (菜单点击发生在消息泵里,本轮批末必被排走,无需额外唤醒)。
pub(crate) fn pump_menu_events() {
    while let Ok(ev) = muda::MenuEvent::receiver().try_recv() {
        let id: &str = ev.id.as_ref();
        // 归属查找一律「clone 出回调、出借用再调」——回调里可能再
        // set_app_menu/show_context_menu(改这些注册表),持借用调会 RefCell panic。
        // **路由次序:右键 → 应用菜单 → 托盘**——右键菜单是"刚弹出的那个",
        // 与应用菜单共用 id(如都叫 "copy")时必须它先接,否则被菜单栏截胡
        let ctx = CONTEXT.with(|c| {
            c.borrow()
                .as_ref()
                .filter(|reg| reg.ids.contains(id))
                .map(|reg| reg.handler.clone())
        });
        if let Some(h) = ctx {
            h(id);
            continue;
        }
        let app = APP_MENUS.with(|m| {
            m.borrow()
                .values()
                .find(|reg| reg.ids.contains(id))
                .map(|reg| reg.handler.clone())
        });
        if let Some(h) = app {
            h(id);
            continue;
        }
        // 托盘菜单
        let tray = TRAY_MENU.with(|t| {
            t.borrow()
                .as_ref()
                .filter(|(ids, _)| ids.contains(id))
                .map(|(_, h)| h.clone())
        });
        if let Some(h) = tray {
            h(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 声明树 → id 归属集(路由正确性的根基):嵌套子菜单全收,分隔线不收
    #[test]
    fn collect_ids_walks_nested_submenus() {
        let entries = vec![
            MenuEntry::action("open", "打开"),
            MenuEntry::Separator,
            MenuEntry::submenu(
                "编辑",
                vec![
                    MenuEntry::action_accel("copy", "复制", "Ctrl+C"),
                    MenuEntry::submenu("更多", vec![MenuEntry::action("deep", "深层")]),
                ],
            ),
        ];
        let mut ids = HashSet::new();
        collect_ids(&entries, &mut ids);
        assert_eq!(
            ids,
            ["open", "copy", "deep"]
                .into_iter()
                .map(String::from)
                .collect()
        );
    }

    /// muda 菜单构建不 panic、加速键坏串降级(warn)不炸。
    /// macOS 不跑:NSMenu 只准主线程碰,muda 在测试线程直接断言炸
    /// (platform_impl/macos)——运行期构建菜单都在主线程,不受影响;
    /// 且这里一炸还会串进 app::tests 的崩溃钩子测试目录,连坐一片。
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn build_menu_tolerates_bad_accelerator() {
        let entries = vec![
            MenuEntry::action_accel("a", "动作", "NotAKey+++"),
            MenuEntry::submenu("子", vec![MenuEntry::Separator]),
        ];
        let _menu = build_menu(&entries); // 不 panic 即过
    }
}
