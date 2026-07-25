//! Radio / RadioGroup 端到端:互斥选择、双向 selected、禁用门、配色。

use std::cell::Cell;
use std::rc::Rc;
use sv_arco::{RadioGroupProps, RadioProps, radio, radio_group};
use sv_reactive::{Signal, state};
use sv_ui::{Color, Doc};

fn group(disabled: bool) -> (Doc, Signal<i32>) {
    let selected = state(0i32);
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = sv_reactive::create_root(move || {
        radio_group(
            &d,
            d.root(),
            RadioGroupProps {
                options: vec!["甲".into(), "乙".into(), "丙".into()],
                selected,
                disabled,
            },
        )
    });
    (doc, selected)
}

/// 可点行(带 on_click 的 view)按文档序收集
fn rows(doc: &Doc) -> Vec<sv_ui::ViewId> {
    let root = doc.root();
    let mut out = Vec::new();
    doc.read(|i| {
        fn walk(i: &sv_ui::DocumentInner, id: sv_ui::ViewId, out: &mut Vec<sv_ui::ViewId>) {
            if let Some(n) = i.nodes.get(id) {
                if n.on_click.is_some() {
                    out.push(id);
                }
                for c in &n.children {
                    walk(i, *c, out);
                }
            }
        }
        walk(i, root, &mut out);
    });
    out
}

#[test]
fn selecting_moves_exclusively() {
    let (doc, selected) = group(false);
    let rows = rows(&doc);
    assert_eq!(rows.len(), 3, "三个选项都应可点");
    doc.click_handler(rows[2]).unwrap()();
    assert_eq!(selected.get(), 2, "点丙应选丙");
    doc.click_handler(rows[1]).unwrap()();
    assert_eq!(selected.get(), 1, "点乙应移到乙(互斥)");
    // 树上白点应恰有一个(6×6 白圆)
    let dots = doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| {
                n.style.bg == Some(Color::rgb(255, 255, 255)) && n.style.width == Some(6.0)
            })
            .count()
    });
    assert_eq!(dots, 1, "选中点应恰有一个");
}

#[test]
fn disabled_group_ignores_clicks() {
    let (doc, selected) = group(true);
    for r in rows(&doc) {
        doc.click_handler(r).unwrap()();
    }
    assert_eq!(selected.get(), 0, "禁用组点击全部短路");
}

/// 单枚受控 Radio:点选报回调、选中配色 primary-6
#[test]
fn single_radio_reports_select() {
    let fired = Rc::new(Cell::new(false));
    let doc = Doc::new();
    let d = doc.clone();
    let f = fired.clone();
    let (_, _scope) = sv_reactive::create_root(move || {
        radio(
            &d,
            d.root(),
            RadioProps {
                label: "单选".into(),
                checked: true,
                disabled: false,
                on_select: Rc::new(move || f.set(true)),
            },
        )
    });
    let rows = rows(&doc);
    doc.click_handler(rows[0]).unwrap()();
    assert!(fired.get(), "点选应报 on_select");
    // 选中圈 = primary-6 底
    let ring = doc.read(|i| {
        i.nodes.iter().any(|(_, n)| {
            n.style.bg == Some(Color::rgb(22, 93, 255)) && n.style.width == Some(14.0)
        })
    });
    assert!(ring, "选中圈应 arcoblue-6 底");
}
