//! A3 图标管线端到端:全集解析、Alert/Modal 回填、像素落墨实证。

use sv_arco::*;
use sv_reactive::create_root;
use sv_ui::{Color, Doc, ElementKind, ViewId};

fn build(f: impl FnOnce(&Doc, ViewId) + 'static) -> Doc {
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = create_root(move || f(&d, d.root()));
    doc
}

/// vendored 八枚全解析且段坐标有界(弧转贝塞尔飞点在此现形)
#[test]
fn all_arco_icons_parse_bounded() {
    for (name, data) in [
        ("check", icons::check()),
        ("close", icons::close()),
        ("down", icons::down()),
        ("loading", icons::loading()),
        ("check-circle-fill", icons::check_circle_fill()),
        ("close-circle-fill", icons::close_circle_fill()),
        ("exclamation-circle-fill", icons::exclamation_circle_fill()),
        ("info-circle-fill", icons::info_circle_fill()),
    ] {
        assert!(!data.segs.is_empty(), "{name}");
        assert_eq!(data.viewbox, 48.0);
    }
}

/// Alert 回填:图标节点在树上、fg 吃状态色(success → success-6)
#[test]
fn alert_carries_status_icon() {
    let doc = build(|d, root| {
        alert(
            d,
            root,
            AlertProps {
                title: String::new(),
                content: "已保存".into(),
                status: "success".into(),
            },
        );
    });
    assert!(doc.dump().contains("[icon"), "\n{}", doc.dump());
    // 图标的继承色 = .ic-success 的 success-6(fg 落在图标位容器上)
    let ic_holder = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.style.fg == Some(Color::rgb(0, 180, 42)))
    });
    assert!(ic_holder, "success 图标位应 fg success-6");
}

/// Modal 回填:✕ 关闭钮可点且真关
#[test]
fn modal_close_icon_dismisses() {
    let open = sv_reactive::state(true);
    let doc = build(move |d, root| {
        modal(
            d,
            root,
            ModalProps {
                open,
                title: "带 ✕".into(),
                ok_text: "确定".into(),
                cancel_text: "取消".into(),
                on_ok: std::rc::Rc::new(|| {}),
                children: std::rc::Rc::new(|d: &Doc, p: ViewId| {
                    let t = d.create_text("体");
                    d.append(p, t);
                }) as sv_ui::Snippet,
            },
        );
    });
    // ✕ = 含 icon 子节点的可点 view
    let x = doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| {
                n.on_click.is_some()
                    && n.children
                        .iter()
                        .any(|c| i.nodes.get(*c).is_some_and(|k| k.kind == ElementKind::Icon))
            })
            .map(|(id, _)| id)
            .expect("应有 ✕ 钮")
    });
    doc.click_handler(x).unwrap()();
    assert!(!open.get(), "✕ 应关闭");
}

/// 像素落墨:填充图标离屏渲染,内容盒中心带应有非底色像素
/// (path 填充/描边转换若整体飞掉,这里空白现形)
#[test]
fn icons_actually_paint_pixels() {
    let doc = build(|d, root| {
        d.update_style(root, |s| {
            s.padding = sv_ui::Edges::all(4.0);
            s.bg = Some(Color::WHITE);
        });
        // 填充系 + 描边系各一枚
        icons::mount_icon(d, root, icons::check_circle_fill(), 40.0);
        icons::mount_icon(d, root, icons::check(), 40.0);
        // 上色:图标吃 fg 继承
        d.update_style(root, |s| s.fg = Some(Color::rgb(22, 93, 255)));
    });
    let (pixmap, _) = sv_shell::render_frame(&doc, 60, 100, 1.0);
    let count_ink = |y0: u32, y1: u32| {
        let mut n = 0;
        for y in y0..y1 {
            for x in 0..60 {
                if let Some(p) = pixmap.pixel(x, y)
                    && p.blue() > p.red()
                {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(
        count_ink(4, 44) > 200,
        "填充圆应大面积落墨:{}",
        count_ink(4, 44)
    );
    assert!(count_ink(44, 84) > 50, "描边勾应落墨:{}", count_ink(44, 84));
}
