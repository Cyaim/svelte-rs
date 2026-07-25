//! InputNumber 端到端:步进/钳制、手输解析回流、非法红字、禁用门。

use sv_arco::{InputNumberProps, input_number};
use sv_reactive::{Signal, state};
use sv_ui::{Color, Doc, ElementKind};

fn make(min: i32, max: i32, disabled: bool) -> (Doc, Signal<i32>) {
    let value = state(5i32);
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = sv_reactive::create_root(move || {
        input_number(
            &d,
            d.root(),
            InputNumberProps {
                value,
                step: 2,
                min,
                max,
                disabled,
            },
        )
    });
    (doc, value)
}

/// [减, 加] 两钮按文档序
fn buttons(doc: &Doc) -> Vec<sv_ui::ViewId> {
    let root = doc.root();
    let mut out = Vec::new();
    doc.read(|i| {
        fn walk(i: &sv_ui::DocumentInner, id: sv_ui::ViewId, out: &mut Vec<sv_ui::ViewId>) {
            if let Some(n) = i.nodes.get(id) {
                if n.kind == ElementKind::Button {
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

fn field(doc: &Doc) -> sv_ui::ViewId {
    doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| n.kind == ElementKind::TextInput)
            .map(|(id, _)| id)
            .expect("应有输入框")
    })
}

#[test]
fn steps_clamp_and_sync_text() {
    let (doc, value) = make(0, 8, false);
    let b = buttons(&doc);
    assert_eq!(b.len(), 2);
    doc.click_handler(b[1]).unwrap()(); // +2
    assert_eq!(value.get(), 7);
    assert_eq!(
        doc.input_value(field(&doc)).as_deref(),
        Some("7"),
        "文本应同步"
    );
    doc.click_handler(b[1]).unwrap()(); // +2 → 钳到 8
    assert_eq!(value.get(), 8, "上钳 max");
    doc.click_handler(b[0]).unwrap()(); // -2
    assert_eq!(value.get(), 6);
}

/// 手输合法 → 回流 value(钳制);非法 → value 保持 + 红字
#[test]
fn typing_parses_and_illegal_turns_red() {
    let (doc, value) = make(0, 100, false);
    let f = field(&doc);
    doc.focus(f);
    // 清空重输 "42":选全 + 键入(编辑段)
    doc.select_range(f, 0, doc.input_value(f).unwrap().len());
    for ch in ['4', '2'] {
        let mut e = sv_ui::KeyEvent::new(sv_ui::Key::Char(ch), sv_ui::Mods::NONE);
        e.text = Some(ch.to_string());
        sv_ui::dispatch_key(&doc, &e);
    }
    assert_eq!(value.get(), 42, "手输应解析回流");
    let normal_fg = doc.read(|i| i.nodes[f].style.fg);
    // 追打字母 → 非法:value 不动、文字转 danger-6
    let mut e = sv_ui::KeyEvent::new(sv_ui::Key::Char('x'), sv_ui::Mods::NONE);
    e.text = Some("x".into());
    sv_ui::dispatch_key(&doc, &e);
    assert_eq!(value.get(), 42, "非法输入 value 应保持");
    assert_eq!(
        doc.read(|i| i.nodes[f].style.fg),
        Some(Color::rgb(245, 63, 63)),
        "非法应红字 danger-6(此前 {normal_fg:?})"
    );
}

#[test]
fn disabled_gates_buttons() {
    let (doc, value) = make(0, 10, true);
    for b in buttons(&doc) {
        if let Some(h) = doc.click_handler(b) {
            h();
        }
    }
    assert_eq!(value.get(), 5, "禁用步进应短路");
}
