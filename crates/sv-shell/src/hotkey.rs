//! 全局快捷键(Electron `globalShortcut` 对标;feature `global-hotkey`)。
//!
//! **窗口无焦点也触发**(区别于应用内 shortcuts 层——那个要窗口获焦)。
//! 平台面:win / mac / linux-x11;**wayland 不支持**(平台现实,注册失败
//! 返回 false + warn)。事件与菜单同模式:OS 把热键消息投进事件循环,
//! `about_to_wait` 批末统一泵出(`pump_hotkey_events`,crate 内部),按 id 路由。
//!
//! 快捷键语法与菜单加速键一致(如 `"Ctrl+Shift+K"`、`"CmdOrCtrl+Q"`)。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::str::FromStr;

use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::HotKey;

/// 一条注册:热键本体(注销要用)+ 回调
type HotkeyReg = (HotKey, Rc<dyn Fn()>);

thread_local! {
    /// 管理器(持有权 = 注册存活;懒建,首次注册时创建)
    static MANAGER: RefCell<Option<GlobalHotKeyManager>> = const { RefCell::new(None) };
    /// 热键 id → 注册
    static HANDLERS: RefCell<HashMap<u32, HotkeyReg>> = RefCell::new(HashMap::new());
}

/// 注册全局快捷键(Electron `globalShortcut.register`)。
/// 语法坏 / 平台拒绝(被占用、wayland)→ false + warn。
/// 同一快捷键重复注册 = 替换回调。
pub fn register_global_hotkey(accel: &str, on_press: impl Fn() + 'static) -> bool {
    let hotkey = match HotKey::from_str(accel) {
        Ok(h) => h,
        Err(e) => {
            log::warn!("全局快捷键 `{accel}` 解析失败:{e}");
            return false;
        }
    };
    let ok = MANAGER.with(|m| {
        let mut m = m.borrow_mut();
        if m.is_none() {
            match GlobalHotKeyManager::new() {
                Ok(mgr) => *m = Some(mgr),
                Err(e) => {
                    log::warn!("全局快捷键管理器创建失败:{e}");
                    return false;
                }
            }
        }
        let mgr = m.as_ref().expect("上面刚建好");
        // 替换语义:已注册同键先注销(平台注册是排他的)
        let existed = HANDLERS.with(|h| h.borrow().contains_key(&hotkey.id()));
        if existed {
            let _ = mgr.unregister(hotkey);
        }
        match mgr.register(hotkey) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("全局快捷键 `{accel}` 注册失败(被占用/平台不支持?):{e}");
                false
            }
        }
    });
    if ok {
        HANDLERS.with(|h| {
            h.borrow_mut()
                .insert(hotkey.id(), (hotkey, Rc::new(on_press)))
        });
    }
    ok
}

/// 注销全局快捷键(Electron `globalShortcut.unregister`)。没注册过返回 false
pub fn unregister_global_hotkey(accel: &str) -> bool {
    let Ok(hotkey) = HotKey::from_str(accel) else {
        return false;
    };
    let removed = HANDLERS.with(|h| h.borrow_mut().remove(&hotkey.id()));
    if let Some((hk, _)) = removed {
        MANAGER.with(|m| {
            if let Some(mgr) = &*m.borrow()
                && let Err(e) = mgr.unregister(hk)
            {
                log::warn!("全局快捷键注销失败:{e}");
            }
        });
        true
    } else {
        false
    }
}

/// 热键事件泵(`about_to_wait` 批末调;只派发按下相,松开忽略——
/// Electron globalShortcut 同语义)
pub(crate) fn pump_hotkey_events() {
    while let Ok(ev) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
        if ev.state != global_hotkey::HotKeyState::Pressed {
            continue;
        }
        // clone 出借用再调(回调里可能再注册/注销)
        let cb = HANDLERS.with(|h| h.borrow().get(&ev.id).map(|(_, cb)| cb.clone()));
        if let Some(cb) = cb {
            cb();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 坏语法不 panic、注销未注册返回 false(注册本身要 OS 服务,单测不碰)
    #[test]
    fn bad_accel_and_unknown_unregister_are_graceful() {
        assert!(!register_global_hotkey("Not+A+Key+++", || {}));
        assert!(!unregister_global_hotkey("Ctrl+Shift+F24"));
    }
}
