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
        </view>
        <text style(move |s| {
            s.fg = Some(if hover.get() { Color::rgb(0, 180, 42) } else { Color::rgb(120, 120, 130) });
        })>{if hover.get() { String::from("松手放下文件…") } else { dropped.get() }}</text>
        <text style(|s| s.fg = Some(Color::rgb(120, 120, 130)))>"系统主题: " {theme.get()}</text>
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
        let path = args.get(i + 1).cloned().unwrap_or_else(|| "window-ctl.png".into());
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
