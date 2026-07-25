//! A6 数据重件端到端:Table 结构/等分列、Tree 展开收起与选中、
//! DatePicker 历法正确性与月导航(真 Doc 离屏)。

use std::cell::Cell;
use std::rc::Rc;
use sv_arco::*;
use sv_reactive::create_root;
use sv_ui::{Color, Doc, ViewId};

fn build(f: impl FnOnce(&Doc, ViewId) + 'static) -> Doc {
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = create_root(move || f(&d, d.root()));
    doc
}

fn clickables(doc: &Doc) -> Vec<ViewId> {
    doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| n.on_click.is_some())
            .map(|(id, _)| id)
            .collect()
    })
}

#[test]
fn table_renders_header_rows_and_dividers() {
    let doc = build(|d, root| {
        table(
            d,
            root,
            TableProps {
                columns: vec!["姓名".into(), "年龄".into()],
                rows: vec![
                    vec!["甲".into(), "30".into()],
                    vec!["乙".into(), "25".into()],
                ],
            },
        );
    });
    let dump = doc.dump();
    for s in ["姓名", "年龄", "甲", "乙", "25"] {
        assert!(dump.contains(s), "{s} 应在树上:\n{dump}");
    }
    // 表头底 gray-2
    let header = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.style.bg == Some(Color::rgb(242, 243, 245)))
    });
    assert!(header, "表头应 gray-2 底");
    // 等分列:带 flex-grow 的单元格 = 表头 2 + 两行 × 2
    let cells = doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| n.style.flex_grow == 1.0 && n.style.padding.left == 16.0)
            .count()
    });
    assert_eq!(cells, 6, "2 列 × 3 行(含表头)应各带等分 grow");
    // 分隔线:表头下 1 + 行间 1(末行无)
    let lines = doc.read(|i| {
        i.nodes
            .iter()
            .filter(|(_, n)| {
                n.style.height == Some(1.0) && n.style.bg == Some(Color::rgb(229, 230, 235))
            })
            .count()
    });
    assert_eq!(lines, 2, "表头下 + 行间各一条");
}

#[test]
fn tree_expands_collapses_and_selects() {
    let picked = Rc::new(Cell::new((-1i32, -1i32)));
    let p = picked.clone();
    let doc = build(move |d, root| {
        tree(
            d,
            root,
            TreeProps {
                groups: vec![
                    ("组一".into(), vec!["叶A".into(), "叶B".into()]),
                    ("组二".into(), vec!["叶C".into()]),
                ],
                on_select: Rc::new(move |g, l| p.set((g, l))),
            },
        );
    });
    assert!(
        doc.dump().contains("叶A") && doc.dump().contains("叶C"),
        "全展开起步"
    );
    // 收起组一:叶A/B 消失,叶C 仍在
    let group1 = clickables(&doc)[0];
    doc.click_handler(group1).unwrap()();
    let dump = doc.dump();
    assert!(
        !dump.contains("叶A") && dump.contains("叶C"),
        "收起只影响本组:\n{dump}"
    );
    // 再展开 + 选叶B(slotmap 迭代非文档序,按行内文本定位可点行)
    doc.click_handler(group1).unwrap()();
    let leaf_b = doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| {
                n.on_click.is_some()
                    && n.children
                        .iter()
                        .any(|c| i.nodes.get(*c).is_some_and(|t| t.text == "叶B"))
            })
            .map(|(id, _)| id)
            .expect("应有叶B 行")
    });
    doc.click_handler(leaf_b).unwrap()();
    assert_eq!(picked.get(), (0, 1), "选叶B 应报 (组0, 叶1)");
    // 选中叶 primary-1 底
    let hl = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.style.bg == Some(Color::rgb(232, 243, 255)))
    });
    assert!(hl, "选中叶应 primary-1 底");
}

#[test]
fn datepicker_calendar_math_and_pick() {
    let picked = Rc::new(Cell::new((0i32, 0i32, 0i32)));
    let p = picked.clone();
    let doc = build(move |d, root| {
        date_picker(
            d,
            root,
            DatePickerProps {
                year: 2026,
                month: 7,
                on_pick: Rc::new(move |y, m, dd| p.set((y, m, dd))),
            },
        );
    });
    let dump = doc.dump();
    // 2026-07:31 天,7 月 1 日是周三(蔡勒验证:2026-07-01 = Wednesday)
    assert!(dump.contains("2026 年 7 月"));
    assert!(dump.contains("31"), "7 月应有 31 号");
    assert!(!dump.contains("32"), "不应有 32 号");
    // 点 15 号:可点项 = [‹][›] + 31 天;文档序 ‹ › 在前
    let days = clickables(&doc);
    assert_eq!(days.len(), 2 + 31, "两个导航钮 + 31 个日格");
    doc.click_handler(days[2 + 14]).unwrap()(); // 第 15 天
    assert_eq!(picked.get(), (2026, 7, 15), "应报 2026-07-15");
    // 月导航:‹ 到 6 月(30 天),历法重算
    doc.click_handler(days[0]).unwrap()();
    let dump = doc.dump();
    assert!(dump.contains("2026 年 6 月"));
    assert!(
        dump.contains("30") && !dump.contains("31"),
        "6 月 30 天:\n{dump}"
    );
    // 12 月边界:连点 › 七次 → 2027 年 1 月
    for _ in 0..7 {
        let nav = clickables(&doc);
        doc.click_handler(nav[1]).unwrap()();
    }
    assert!(doc.dump().contains("2027 年 1 月"), "跨年进位");
}
