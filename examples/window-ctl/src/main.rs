//! 窗口属性控制面示例(报告 29 §1.1 填补的演示):
//! 创建时 `WindowOptions`(标题/尺寸/最小尺寸约束)+ 运行期 `WindowCtl`
//! (改标题/置顶/全屏/改尺寸/最小化/关窗)+ OS 文件拖入 + 系统主题。
//!
//! 运行(需显示器):`cargo run -p window-ctl`
//! 离屏验证一帧:`cargo run -p window-ctl -- --png out.png`
//! (离屏无窗:`window_of` 恒 None,按钮回调自然短路,树照常渲染)

use sv_macro::view;
use sv_reactive::state;
use sv_ui::{Color, Direction, Doc, Style, ViewId};

fn build(doc: &Doc, root: ViewId) {
    doc.update_style(root, |s| {
        s.padding = 20.0.into();
        s.gap = 10.0;
    });

    // 系统主题(当前值 + 变化跟随)
    let theme = state(String::from("(未知)"));
    if let Some(ctl) = sv_shell::window_of(doc) {
        if let Some(t) = ctl.theme() {
            theme.set(format!("{t:?}"));
        }
    }
    sv_shell::set_on_theme_change(doc, move |t| theme.set(format!("{t:?}")));

    // OS 文件拖入:悬停提示 + 落下记录(窗口级,无光标坐标)
    let hover = state(false);
    let dropped = state(String::from("(把文件拖进窗口试试)"));
    sv_shell::set_on_file_drop(doc, move |ev| match ev {
        sv_shell::FileDropEvent::Hovered(_) => hover.set(true),
        sv_shell::FileDropEvent::HoveredCancelled => hover.set(false),
        sv_shell::FileDropEvent::Dropped(path) => {
            hover.set(false);
            dropped.set(format!("拖入:{}", path.display()));
        }
    });

    let pinned = state(false);
    let renames = state(0i32);
    let d = doc.clone();
    let btn = |s: &mut Style| {
        s.padding = 8.0.into();
        s.corner_radius = 6.0;
        s.bg = Some(Color::rgb(60, 120, 255));
        s.fg = Some(Color::WHITE);
    };
    view! { doc, root =>
        <text style(|s| s.font_size = 22.0)>"窗口控制(Electron BrowserWindow 对标)"</text>
        <view style(|s| { s.direction = Direction::Row; s.gap = 8.0; })>
            <button style(btn) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) {
                    renames.update(|n| *n += 1);
                    c.set_title(&format!("改了 {} 次标题", renames.get()));
                }
            })>"改标题"</button>
            <button style(btn) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) {
                    pinned.update(|p| *p = !*p);
                    c.set_always_on_top(pinned.get());
                }
            })>{if pinned.get() { "取消置顶" } else { "置顶" }}</button>
            <button style(btn) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) {
                    c.set_fullscreen(!c.is_fullscreen());
                }
            })>"全屏切换"</button>
        </view>
        <view style(|s| { s.direction = Direction::Row; s.gap = 8.0; })>
            <button style(btn) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) { c.set_inner_size(800.0, 600.0); }
            })>"800×600"</button>
            <button style(btn) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) { c.set_minimized(true); }
            })>"最小化"</button>
            <button style(move |s| { btn(s); s.bg = Some(Color::rgb(245, 63, 63)); }) on_click({
                let d = d.clone();
                move || if let Some(c) = sv_shell::window_of(&d) { c.close(); }
            })>"关闭窗口"</button>
            <button style(btn) on_click(|| {
                // 运行期动态开窗:回调里随时开,新窗共享同一响应式运行时
                sv_shell::open_window(
                    sv_shell::WindowOptions {
                        title: "动态开的窗".into(),
                        inner_size: Some((360.0, 200.0)),
                        ..Default::default()
                    },
                    |doc, root| {
                        doc.update_style(root, |s| s.padding = 20.0.into());
                        let t = doc.create_text("这是运行期 open_window 开出来的窗");
                        doc.append(root, t);
                    },
                );
            })>"开新窗"</button>
        </view>
        <text style(move |s| {
            s.fg = Some(if hover.get() { Color::rgb(0, 180, 42) } else { Color::rgb(120, 120, 130) });
        })>{if hover.get() { String::from("松手放下文件…") } else { dropped.get() }}</text>
        <text style(|s| s.fg = Some(Color::rgb(120, 120, 130)))>"系统主题: " {theme.get()}</text>
    }

    // 原生集成(--features native):对话框 / 通知 / 外链
    #[cfg(feature = "native")]
    {
        let picked = state(String::from("(未选择)"));
        let btn2 = |s: &mut Style| {
            s.padding = 8.0.into();
            s.corner_radius = 6.0;
            s.bg = Some(Color::rgb(0, 180, 42));
            s.fg = Some(Color::WHITE);
        };
        view! { doc, root =>
            <view style(|s| { s.direction = Direction::Row; s.gap = 8.0; })>
                <button style(btn2) on_click(move || {
                    let opts = sv_shell::native::FileDialogOptions {
                        title: Some("选个文件".into()),
                        ..Default::default()
                    };
                    if let Some(p) = sv_shell::native::pick_file(&opts) {
                        picked.set(format!("选中:{}", p.display()));
                    }
                })>"打开文件…"</button>
                <button style(btn2) on_click(|| {
                    sv_shell::native::notify("svelte-rs", "一条系统通知(Electron Notification 对标)");
                })>"发通知"</button>
                <button style(btn2) on_click(|| {
                    sv_shell::native::open_external("https://github.com");
                })>"开外链"</button>
                <button style(btn2) on_click(|| {
                    if sv_shell::native::confirm("确认框", "OK/Cancel 二选一?") {
                        sv_shell::native::message(
                            "消息框",
                            "你点了 OK",
                            sv_shell::native::MessageLevel::Info,
                        );
                    }
                })>"消息框"</button>
            </view>
            <text style(|s| s.fg = Some(Color::rgb(120, 120, 130)))>{picked.get()}</text>
        }

        // 原生菜单栏 + 系统托盘 + 原生右键菜单(win/mac;linux warn + false)
        use sv_shell::menu::MenuEntry;
        let menu_msg = state(String::from("(菜单未点)"));
        {
            let d = doc.clone();
            sv_shell::menu::set_app_menu(
                doc,
                &[
                    MenuEntry::submenu(
                        "文件",
                        vec![
                            MenuEntry::action_accel("open", "打开…", "Ctrl+O"),
                            MenuEntry::Separator,
                            MenuEntry::action("quit", "退出"),
                        ],
                    ),
                    MenuEntry::submenu("帮助", vec![MenuEntry::action("about", "关于")]),
                ],
                move |id| match id {
                    "quit" => {
                        if let Some(c) = sv_shell::window_of(&d) {
                            c.close();
                        }
                    }
                    other => menu_msg.set(format!("菜单:{other}")),
                },
            );
        }
        {
            // 16×16 纯色托盘图标(演示用;真应用给真图)
            let icon: Vec<u8> = (0..16 * 16).flat_map(|_| [60u8, 120, 255, 255]).collect();
            let d = doc.clone();
            sv_shell::tray::set_tray(
                &sv_shell::tray::TrayOptions {
                    icon_rgba: (icon, 16, 16),
                    tooltip: Some("svelte-rs 托盘".into()),
                    menu: vec![
                        MenuEntry::action("tray-hello", "来自托盘的问候"),
                        MenuEntry::Separator,
                        MenuEntry::action("tray-quit", "退出"),
                    ],
                },
                move |id| match id {
                    "tray-quit" => {
                        if let Some(c) = sv_shell::window_of(&d) {
                            c.close();
                        }
                    }
                    other => menu_msg.set(format!("托盘:{other}")),
                },
            );
        }
        {
            // 原生右键菜单:在下面这行字上右键(oncontextmenu 事件 → 原生弹出)
            let area = doc.create_text("右键这行字 → 原生上下文菜单");
            doc.append(root, area);
            let d = doc.clone();
            doc.set_on_context_menu(area, move |x, y| {
                let d2 = d.clone();
                sv_shell::menu::show_context_menu(
                    &d,
                    &[
                        MenuEntry::action("ctx-copy", "复制(演示)"),
                        MenuEntry::Separator,
                        MenuEntry::action("ctx-close", "关闭窗口"),
                    ],
                    move |id| match id {
                        "ctx-close" => {
                            if let Some(c) = sv_shell::window_of(&d2) {
                                c.close();
                            }
                        }
                        other => menu_msg.set(format!("右键:{other}")),
                    },
                    Some((x as f64, y as f64)),
                );
            });
        }
        // 全局快捷键:Ctrl+Shift+K 抢焦点回本窗(窗口无焦点也触发)
        {
            let d = doc.clone();
            let ok = sv_shell::hotkey::register_global_hotkey("Ctrl+Shift+K", move || {
                if let Some(c) = sv_shell::window_of(&d) {
                    c.set_minimized(false);
                    c.focus();
                }
            });
            if !ok {
                println!("全局快捷键注册失败(被占用/平台不支持)");
            }
        }
        view! { doc, root =>
            <text style(|s| s.fg = Some(Color::rgb(120, 120, 130)))>{menu_msg.get()}</text>
            <text style(|s| s.fg = Some(Color::rgb(120, 120, 130)))>"全局快捷键 Ctrl+Shift+K:唤回本窗"</text>
        }
    }

    // 显示器信息打到 stdout(离屏无窗则跳过)
    if let Some(ctl) = sv_shell::window_of(doc) {
        for (i, m) in ctl.monitors().iter().enumerate() {
            println!(
                "显示器{i}: {:?} {}x{} @({},{}) scale={}",
                m.name, m.size.0, m.size.1, m.position.0, m.position.1, m.scale_factor
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--png") {
        let path = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "window-ctl.png".into());
        sv_shell::render_to_png(build, 960, 700, 2.0, &path).expect("离屏渲染失败");
        println!("已渲染到 {path}");
        return;
    }
    sv_shell::run_app_with(
        sv_shell::WindowOptions {
            title: "窗口控制演示".into(),
            inner_size: Some((520.0, 420.0)),
            min_inner_size: Some((360.0, 300.0)),
            ..Default::default()
        },
        build,
    )
    .expect("运行失败");
}
