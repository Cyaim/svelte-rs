//! Switch 端到端:切换、轨/点几何两尺寸、justify 两态滑、禁用门。

use sv_arco::{SwitchProps, switch};
use sv_reactive::{Signal, state};
use sv_ui::{Color, Doc, JustifyContent};

fn make(size: &str, disabled: bool) -> (Doc, Signal<bool>) {
    let checked = state(false);
    let doc = Doc::new();
    let d = doc.clone();
    let s = size.to_string();
    let (_, _scope) = sv_reactive::create_root(move || {
        switch(
            &d,
            d.root(),
            SwitchProps {
                checked,
                disabled,
                size: s,
            },
        )
    });
    (doc, checked)
}

fn track(doc: &Doc) -> sv_ui::ViewId {
    doc.read(|i| {
        i.nodes
            .iter()
            .find(|(_, n)| n.on_click.is_some())
            .map(|(id, _)| id)
            .expect("应有可点轨")
    })
}

#[test]
fn toggle_recolors_and_slides() {
    let (doc, checked) = make("default", false);
    let t = track(&doc);
    let (bg, w, h, jc) = doc.read(|i| {
        let s = &i.nodes[t].style;
        (s.bg, s.width, s.height, s.justify_content)
    });
    assert_eq!(
        bg,
        Some(Color::rgb(201, 205, 212)),
        "关态轨应 fill-4/gray-4"
    );
    assert_eq!((w, h), (Some(40.0), Some(24.0)), "default 轨 40×24");
    assert_eq!(jc, JustifyContent::Start, "关态点在左");

    doc.click_handler(t).unwrap()();
    assert!(checked.get());
    let (bg, jc) = doc.read(|i| (i.nodes[t].style.bg, i.nodes[t].style.justify_content));
    assert_eq!(bg, Some(Color::rgb(22, 93, 255)), "开态轨应 arcoblue-6");
    assert_eq!(jc, JustifyContent::End, "开态点滑到右");
}

#[test]
fn small_size_geometry() {
    let (doc, _) = make("small", false);
    let t = track(&doc);
    let (w, h) = doc.read(|i| (i.nodes[t].style.width, i.nodes[t].style.height));
    assert_eq!((w, h), (Some(28.0), Some(16.0)), "small 轨 28×16");
    // 点 12×12
    let dot = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.style.width == Some(12.0) && n.style.height == Some(12.0))
    });
    assert!(dot, "small 点应 12×12");
}

#[test]
fn disabled_swallows_toggle() {
    let (doc, checked) = make("default", true);
    let t = track(&doc);
    doc.click_handler(t).unwrap()();
    assert!(!checked.get(), "禁用切换应短路");
    assert_eq!(
        doc.read(|i| i.nodes[t].style.bg),
        Some(Color::rgb(242, 243, 245)),
        "禁用关态轨应 fill-2"
    );
}
