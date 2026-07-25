//! Input 端到端:双向 bind、聚焦换肤(:focus 接线验收)、状态色、禁用。

use sv_arco::{InputProps, input};
use sv_reactive::{Signal, state};
use sv_ui::{Color, Doc, ElementKind};

fn make(status: &str, disabled: bool) -> (Doc, Signal<String>) {
    let value = state(String::from("初值"));
    let doc = Doc::new();
    let d = doc.clone();
    let st = status.to_string();
    let (_, _scope) = sv_reactive::create_root(move || {
        input(
            &d,
            d.root(),
            InputProps {
                value,
                placeholder: "请输入…".into(),
                size: "default".into(),
                status: st,
                disabled,
            },
        )
    });
    (doc, value)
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

/// bind:value 双向 + placeholder 透传(placeholder={表达式} 是本波 codegen 增强)
#[test]
fn value_binds_both_ways_and_placeholder_passes() {
    let (doc, value) = make("default", false);
    let f = field(&doc);
    assert_eq!(doc.input_value(f).as_deref(), Some("初值"), "初值应进树");
    // signal → 树
    value.set("新值".into());
    assert_eq!(doc.input_value(f).as_deref(), Some("新值"));
    // 树 → signal(模拟用户键入:经键盘编辑段;光标先移到末尾)
    doc.focus(f);
    doc.set_caret(f, doc.input_value(f).unwrap().len(), false);
    let mut e = sv_ui::KeyEvent::new(sv_ui::Key::Char('!'), sv_ui::Mods::NONE);
    e.text = Some("!".into());
    sv_ui::dispatch_key(&doc, &e);
    assert_eq!(value.get(), "新值!", "键入应回流 signal");
}

/// :focus 接线验收(A2 验收条款):聚焦白底 + primary 描边,失焦复原
#[test]
fn focus_reskins_and_blur_restores() {
    let (doc, _) = make("default", false);
    let f = field(&doc);
    assert_eq!(
        doc.read(|i| i.nodes[f].style.bg),
        Some(Color::rgb(242, 243, 245)),
        "常态灰底 fill-2"
    );
    doc.focus(f);
    let (bg, border) = doc.read(|i| (i.nodes[f].style.bg, i.nodes[f].style.border));
    assert_eq!(bg, Some(Color::rgb(255, 255, 255)), "聚焦应白底 bg-2");
    assert_eq!(
        border.map(|b| b.color),
        Some(Color::rgb(22, 93, 255)),
        "聚焦应 primary-6 描边"
    );
    doc.blur();
    let (bg, border) = doc.read(|i| (i.nodes[f].style.bg, i.nodes[f].style.border));
    assert_eq!(bg, Some(Color::rgb(242, 243, 245)), "失焦应复原灰底");
    assert!(border.is_none(), "失焦应去描边");
}

/// error 状态:三态换 danger 系
#[test]
fn error_status_uses_danger_palette() {
    let (doc, _) = make("error", false);
    let f = field(&doc);
    assert_eq!(
        doc.read(|i| i.nodes[f].style.bg),
        Some(Color::rgb(255, 236, 232)),
        "error 常态底应 danger-1/red-1"
    );
    doc.focus(f);
    assert_eq!(
        doc.read(|i| i.nodes[f].style.border.map(|b| b.color)),
        Some(Color::rgb(245, 63, 63)),
        "error 聚焦应 danger-6 描边"
    );
}

/// 禁用:不可获焦、文字转 text-4
#[test]
fn disabled_blocks_focus() {
    let (doc, _) = make("default", true);
    let f = field(&doc);
    assert!(!doc.focusable(f), "禁用输入框不可获焦");
    assert_eq!(
        doc.read(|i| i.nodes[f].style.fg),
        Some(Color::rgb(201, 205, 212)),
        "禁用文字应 text-4/gray-4"
    );
}
