//! A4 容器布局件端到端:每组件钉核心行为 + token 配色(真 Doc 离屏)。

use std::rc::Rc;
use sv_arco::*;
use sv_reactive::{create_root, state};
use sv_ui::{Color, Direction, Doc, ElementKind, ViewId};

fn build(f: impl FnOnce(&Doc, ViewId) + 'static) -> Doc {
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = create_root(move || f(&d, d.root()));
    doc
}

/// 全树找满足谓词的节点
fn find(doc: &Doc, pred: impl Fn(&sv_ui::ViewNode) -> bool) -> Vec<ViewId> {
    doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| pred(n))
            .map(|(id, _)| id)
            .collect()
    })
}

#[test]
fn card_has_header_divider_and_body() {
    let doc = build(|d, root| {
        card(
            d,
            root,
            CardProps {
                title: "卡片标题".into(),
                extra: "更多".into(),
                bordered: true,
                children: Rc::new(|d: &Doc, parent: ViewId| {
                    let t = d.create_text("内容");
                    d.append(parent, t);
                }) as sv_ui::Snippet,
            },
        );
    });
    let dump = doc.dump();
    assert!(dump.contains("卡片标题") && dump.contains("更多") && dump.contains("内容"));
    // 标题栏高 46 + 1px 分隔线
    assert!(
        !find(&doc, |n| n.style.height == Some(46.0)).is_empty(),
        "应有 46px 标题栏"
    );
    assert!(
        !find(&doc, |n| n.style.height == Some(1.0)
            && n.style.bg == Some(Color::rgb(229, 230, 235)))
        .is_empty(),
        "应有 gray-3 分隔线"
    );
}

#[test]
fn grid_cols_grow_by_span() {
    let doc = build(|d, root| {
        grid_row(
            d,
            root,
            GridRowProps {
                gutter: 16.0,
                children: Rc::new(|d: &Doc, parent: ViewId| {
                    grid_col(
                        d,
                        parent,
                        GridColProps {
                            span: 3,
                            children: Rc::new(|d: &Doc, p: ViewId| {
                                let t = d.create_text("A");
                                d.append(p, t);
                            }) as sv_ui::Snippet,
                        },
                    );
                    grid_col(
                        d,
                        parent,
                        GridColProps {
                            span: 1,
                            children: Rc::new(|d: &Doc, p: ViewId| {
                                let t = d.create_text("B");
                                d.append(p, t);
                            }) as sv_ui::Snippet,
                        },
                    );
                }) as sv_ui::Snippet,
            },
        );
    });
    let grows: Vec<f32> = doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| n.style.flex_grow > 0.0)
            .map(|(_, n)| n.style.flex_grow)
            .collect()
    });
    // 3 个带 grow 的节点:两列(3/1)+ 镜像块容器自身(Row 主轴填满,恒 1)
    assert_eq!(grows.len(), 3, "两列 + 镜像容器:{grows:?}");
    assert_eq!(
        grows.iter().filter(|g| **g == 3.0).count(),
        1,
        "span=3 列:{grows:?}"
    );
    assert_eq!(
        grows.iter().filter(|g| **g == 1.0).count(),
        2,
        "span=1 列 + 容器:{grows:?}"
    );
}

#[test]
fn list_renders_rows_with_dividers() {
    let doc = build(|d, root| {
        list(
            d,
            root,
            ListProps {
                header: "清单".into(),
                items: vec!["一".into(), "二".into(), "三".into()],
            },
        );
    });
    let dump = doc.dump();
    assert!(dump.contains("清单") && dump.contains("三"));
    // 分隔线:头下 1 + 行间 2(末行无)= 3
    let lines = find(&doc, |n| {
        n.style.height == Some(1.0) && n.style.bg == Some(Color::rgb(229, 230, 235))
    });
    assert_eq!(lines.len(), 3, "头下 1 + 行间 2");
}

#[test]
fn menu_selects_and_recolors() {
    let selected = state(0i32);
    let doc = build(move |d, root| {
        menu(
            d,
            root,
            MenuProps {
                items: vec!["首页".into(), "设置".into()],
                selected,
            },
        );
    });
    let items = find(&doc, |n| n.on_click.is_some());
    assert_eq!(items.len(), 2);
    doc.click_handler(items[1]).unwrap()();
    assert_eq!(selected.get(), 1, "点第二项应选中");
    // 选中项 bg fill-2 + 文字 primary-6
    assert_eq!(
        doc.read(|i| i.nodes[items[1]].style.bg),
        Some(Color::rgb(242, 243, 245)),
        "选中项应 fill-2 底"
    );
    let primary_text = find(&doc, |n| {
        n.kind == ElementKind::Text && n.style.fg == Some(Color::rgb(22, 93, 255))
    });
    assert_eq!(primary_text.len(), 1, "选中文字应恰一个 primary-6");
}

#[test]
fn tabs_switch_ink_bar() {
    let active = state(0i32);
    let doc = build(move |d, root| {
        tabs(
            d,
            root,
            TabsProps {
                titles: vec!["页签一".into(), "页签二".into()],
                active,
            },
        );
    });
    let clickable = find(&doc, |n| n.on_click.is_some());
    doc.click_handler(clickable[1]).unwrap()();
    assert_eq!(active.get(), 1);
    // 墨条:恰一条 2px primary-6
    let inks = find(&doc, |n| {
        n.style.height == Some(2.0) && n.style.bg == Some(Color::rgb(22, 93, 255))
    });
    assert_eq!(inks.len(), 1, "active 墨条应恰一条");
}

#[test]
fn progress_bar_width_follows_percent() {
    let doc = build(|d, root| {
        progress(
            d,
            root,
            ProgressProps {
                percent: 25.0,
                status: "default".into(),
                width: 200.0,
            },
        );
    });
    // 轨 200,条 50(25%)
    assert!(
        !find(&doc, |n| n.style.width == Some(200.0)).is_empty(),
        "轨应 200 宽"
    );
    let bars = find(&doc, |n| {
        n.style.width == Some(50.0) && n.style.bg == Some(Color::rgb(22, 93, 255))
    });
    assert_eq!(bars.len(), 1, "25% 条应 50 宽 primary-6");
    assert!(doc.dump().contains("25%"), "应显示百分比文字");
}

#[test]
fn pagination_navigates_and_clamps() {
    let current = state(0i32);
    let doc = build(move |d, root| {
        pagination(d, root, PaginationProps { pages: 3, current });
    });
    let items = find(&doc, |n| n.on_click.is_some());
    // [‹][1][2][3][›] = 5 个可点项
    assert_eq!(items.len(), 5);
    doc.click_handler(items[0]).unwrap()(); // ‹ 越界
    assert_eq!(current.get(), 0, "首页再前翻应钳住");
    doc.click_handler(items[4]).unwrap()(); // ›
    assert_eq!(current.get(), 1);
    doc.click_handler(items[3]).unwrap()(); // 页码 3
    assert_eq!(current.get(), 2);
    doc.click_handler(items[4]).unwrap()(); // › 越界
    assert_eq!(current.get(), 2, "末页再后翻应钳住");
    // active 项 bg primary-1
    assert_eq!(
        doc.read(|i| i.nodes[items[3]].style.bg),
        Some(Color::rgb(232, 243, 255)),
        "active 页码应 primary-1 底"
    );
}

#[test]
fn steps_three_states() {
    let doc = build(|d, root| {
        steps(
            d,
            root,
            StepsProps {
                titles: vec!["填写".into(), "确认".into(), "完成".into()],
                current: 1,
            },
        );
    });
    // finish 圈 primary-1、process 圈 primary-6、wait 圈 fill-2
    for (color, label) in [
        (Color::rgb(232, 243, 255), "finish 圈"),
        (Color::rgb(22, 93, 255), "process 圈"),
        (Color::rgb(242, 243, 245), "wait 圈"),
    ] {
        assert!(
            !find(&doc, |n| n.style.width == Some(28.0)
                && n.style.bg == Some(color))
            .is_empty(),
            "{label}缺失"
        );
    }
    // 连线 2 段:第一段已完成 primary-6
    let done_tails = find(&doc, |n| {
        n.style.height == Some(1.0) && n.style.bg == Some(Color::rgb(22, 93, 255))
    });
    assert_eq!(done_tails.len(), 1, "已完成连线应恰一段");
}

#[test]
fn skeleton_rows_with_short_tail() {
    let doc = build(|d, root| {
        skeleton(
            d,
            root,
            SkeletonProps {
                rows: 3,
                width: 300.0,
            },
        );
    });
    let bars = find(&doc, |n| {
        n.style.height == Some(16.0) && n.style.bg == Some(Color::rgb(242, 243, 245))
    });
    assert_eq!(bars.len(), 3);
    let short = find(&doc, |n| n.style.width == Some(180.0));
    assert_eq!(short.len(), 1, "末行应 60% 短行(180)");
    assert_eq!(
        find(&doc, |n| n.style.width == Some(300.0)).len(),
        2,
        "其余两行整宽"
    );
}

/// 布局落地冒烟:A4 全家桶一屏排版 + 命中(证明 taffy 布局无 NaN/塌陷)
#[test]
fn a4_family_lays_out_offscreen() {
    let doc = build(|d, root| {
        d.update_style(root, |s| {
            s.padding = sv_ui::Edges::all(16.0);
            s.gap = 12.0;
            s.direction = Direction::Column;
        });
        list(
            d,
            root,
            ListProps {
                header: String::new(),
                items: vec!["x".into()],
            },
        );
        progress(
            d,
            root,
            ProgressProps {
                percent: 50.0,
                status: "success".into(),
                width: 100.0,
            },
        );
        skeleton(
            d,
            root,
            SkeletonProps {
                rows: 2,
                width: 100.0,
            },
        );
    });
    let png = std::env::temp_dir().join("sv-arco-a4-smoke.png");
    sv_shell::render_doc_to_png(&doc, 400, 300, 1.0, png.to_str().unwrap())
        .expect("离屏渲染不应失败");
    let _ = std::fs::remove_file(png);
}

/// 复核探针:GridRow 的行容器方向必须是 Row(gallery 里两列竖排的疑点)
#[test]
fn grid_row_container_is_row() {
    let doc = build(|d, root| {
        grid_row(
            d,
            root,
            GridRowProps {
                gutter: 16.0,
                children: Rc::new(|d: &Doc, p: ViewId| {
                    grid_col(
                        d,
                        p,
                        GridColProps {
                            span: 1,
                            children: Rc::new(|d: &Doc, p2: ViewId| {
                                let t = d.create_text("x");
                                d.append(p2, t);
                            }) as sv_ui::Snippet,
                        },
                    );
                }) as sv_ui::Snippet,
            },
        );
    });
    // 直接断言真正要的性质:span 列包装器的**父节点**是 Row(修前 {@render}
    // 的 key_block 容器恒竖排,列被它隔开;镜像修复后该容器随 .grow 转 Row)
    let wrapper = find(&doc, |n| n.style.flex_grow == 1.0)[0];
    let parent_is_row = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.children.contains(&wrapper) && n.style.direction == Direction::Row)
    });
    assert!(parent_is_row, "列包装器的父容器应是 Row(块容器镜像)");
}
