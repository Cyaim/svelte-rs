//! A5 弹层件端到端:开合/选择/回调/定时消失(真 Doc 离屏 + tasks 泵)。

use std::cell::Cell;
use std::rc::Rc;
use sv_arco::*;
use sv_reactive::{Signal, create_root, state};
use sv_ui::{Doc, ViewId};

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
fn dropdown_opens_selects_and_closes() {
    let picked = Rc::new(Cell::new(-1i32));
    let p = picked.clone();
    let doc = build(move |d, root| {
        dropdown(
            d,
            root,
            DropdownProps {
                label: "操作".into(),
                options: vec!["新建".into(), "打开".into()],
                on_select: Rc::new(move |i| p.set(i)),
            },
        );
    });
    assert!(!doc.dump().contains("新建"), "未开时选项不在树上");
    let trigger = clickables(&doc)[0];
    doc.click_handler(trigger).unwrap()();
    assert!(doc.dump().contains("新建"), "点开后选项应在树上");
    // 选第二项
    let opts: Vec<_> = clickables(&doc).into_iter().filter(|id| *id != trigger).collect();
    doc.click_handler(opts[1]).unwrap()();
    assert_eq!(picked.get(), 1, "应报选中下标");
    assert!(!doc.dump().contains("新建"), "选毕应关闭");
}

#[test]
fn select_binds_selected_and_shows_choice() {
    let selected: Signal<i32> = state(-1);
    let doc = build(move |d, root| {
        select(
            d,
            root,
            SelectProps {
                options: vec!["甲".into(), "乙".into()],
                selected,
                placeholder: "请选择".into(),
            },
        );
    });
    assert!(doc.dump().contains("请选择"), "未选应显示 placeholder");
    let trigger = clickables(&doc)[0];
    doc.click_handler(trigger).unwrap()();
    let opts: Vec<_> = clickables(&doc).into_iter().filter(|id| *id != trigger).collect();
    doc.click_handler(opts[1]).unwrap()();
    assert_eq!(selected.get(), 1);
    assert!(doc.dump().contains("乙"), "选框应显示选中项");
    assert!(!doc.dump().contains("请选择"), "placeholder 应让位");
}

#[test]
fn modal_ok_fires_and_closes() {
    let open = state(true);
    let fired = Rc::new(Cell::new(false));
    let f = fired.clone();
    let doc = build(move |d, root| {
        modal(
            d,
            root,
            ModalProps {
                open,
                title: "确认操作".into(),
                ok_text: "确定".into(),
                cancel_text: "取消".into(),
                on_ok: Rc::new(move || f.set(true)),
                children: Rc::new(|d: &Doc, p: ViewId| {
                    let t = d.create_text("内容体");
                    d.append(p, t);
                }) as sv_ui::Snippet,
            },
        );
    });
    let dump = doc.dump();
    assert!(dump.contains("确认操作") && dump.contains("内容体"), "\n{dump}");
    // 确定钮 = 文案「确定」所在可点项:两钮取后者(取消在前)
    let btns = clickables(&doc);
    doc.click_handler(btns[btns.len() - 1]).unwrap()();
    assert!(fired.get(), "确定应触发 on_ok");
    assert!(!open.get(), "确定应关闭");
    assert!(!doc.dump().contains("内容体"), "关闭后内容不在树上");
}

#[test]
fn popconfirm_confirms() {
    let fired = Rc::new(Cell::new(false));
    let f = fired.clone();
    let doc = build(move |d, root| {
        popconfirm(
            d,
            root,
            PopconfirmProps {
                label: "删除".into(),
                title: "确认删除吗?".into(),
                on_ok: Rc::new(move || f.set(true)),
            },
        );
    });
    let trigger = clickables(&doc)[0];
    doc.click_handler(trigger).unwrap()();
    assert!(doc.dump().contains("确认删除吗"), "气泡应打开");
    let btns = clickables(&doc);
    doc.click_handler(btns[btns.len() - 1]).unwrap()();
    assert!(fired.get() && !doc.dump().contains("确认删除吗"), "确定后回调 + 关闭");
}

#[test]
fn tooltip_wires_hover_primitive() {
    let doc = build(|d, root| {
        tooltip(
            d,
            root,
            TooltipProps {
                text: "提示内容".into(),
                label: "悬停我".into(),
            },
        );
    });
    assert!(doc.dump().contains("悬停我"));
    // tooltip 原语在触发节点挂了 enter/leave(400ms 延时开合的载体)
    let wired = doc.read(|i| {
        i.nodes
            .iter()
            .any(|(_, n)| n.on_pointer_enter.is_some() && n.on_pointer_leave.is_some())
    });
    assert!(wired, "触发节点应挂 hover 原语");
}

/// show_message:渲染即见,duration 后经 tasks 泵自动消失
#[test]
fn show_message_auto_dismisses() {
    let doc = build(|d, root| {
        show_message(d, root, "已保存", "success", 30);
    });
    assert!(doc.dump().contains("已保存"), "提示应立即可见");
    // 计时任务在工作线程睡;泵到消失或超时
    let t0 = std::time::Instant::now();
    while doc.dump().contains("已保存") {
        std::thread::sleep(std::time::Duration::from_millis(10));
        sv_ui::tasks::pump();
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(5),
            "5s 内应自动消失"
        );
    }
}
