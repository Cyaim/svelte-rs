//! Checkbox 端到端行为:建真 Doc、双向 bind、点击行/框都可切换、禁用门。

use sv_arco::{CheckboxProps, checkbox};
use sv_reactive::{Signal, state};
use sv_ui::{Color, Doc, ElementKind};

fn make(disabled: bool) -> (Doc, Signal<bool>) {
    let checked = state(false);
    let doc = Doc::new();
    let d = doc.clone();
    let (_, _scope) = sv_reactive::create_root(move || {
        checkbox(
            &d,
            d.root(),
            CheckboxProps {
                label: "同意条款".into(),
                checked,
                disabled,
            },
        )
    });
    (doc, checked)
}

fn box_of(doc: &Doc) -> sv_ui::ViewId {
    doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| n.kind == ElementKind::Checkbox)
            .map(|(id, _)| id)
            .expect("应有 checkbox 节点")
    })
}

/// 框自身点击(bind:checked 的原生切换)与选中态配色
#[test]
fn box_click_toggles_and_recolors() {
    let (doc, checked) = make(false);
    let b = box_of(&doc);
    // 未选:白底(bg-2)
    assert_eq!(
        doc.read(|i| i.nodes[b].style.bg),
        Some(Color::rgb(255, 255, 255)),
        "未选应白底"
    );
    doc.click_handler(b).expect("框应可点")();
    assert!(checked.get(), "点框应切换 bind 信号");
    // 选中:primary-6 底
    assert_eq!(
        doc.read(|i| i.nodes[b].style.bg),
        Some(Color::rgb(22, 93, 255)),
        "选中应 arcoblue-6 底"
    );
    assert!(doc.read(|i| i.nodes[b].checked), "树上勾选态应同步");
}

/// 行(标签区)点击同样切换——单点派发不双触发
#[test]
fn row_click_toggles_once() {
    let (doc, checked) = make(false);
    let row = doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| n.kind == ElementKind::View && n.on_click.is_some())
            .map(|(id, _)| id)
            .expect("应有可点行")
    });
    doc.click_handler(row).unwrap()();
    assert!(checked.get());
    doc.click_handler(row).unwrap()();
    assert!(!checked.get(), "再点应切回");
}

/// 禁用:框与行都不响应,配色转禁用档
#[test]
fn disabled_gates_and_recolors() {
    let (doc, checked) = make(true);
    let b = box_of(&doc);
    assert!(doc.click_handler(b).is_none(), "禁用框不应有点击回调");
    // 行回调仍在(装了守卫),调用被内部 !disabled 短路
    let row = doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| n.kind == ElementKind::View && n.on_click.is_some())
            .map(|(id, _)| id)
            .unwrap()
    });
    doc.click_handler(row).unwrap()();
    assert!(!checked.get(), "禁用行点击应被短路");
    assert_eq!(
        doc.read(|i| i.nodes[b].style.bg),
        Some(Color::rgb(242, 243, 245)),
        "禁用未选应 fill-2 底"
    );
}
