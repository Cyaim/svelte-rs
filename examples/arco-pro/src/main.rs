//! Arco Pro 风格中后台(sv-arco 组件库的**组合实证**,对标 arco.design/pro)。
//!
//! 组件橱窗(arco-gallery)证明的是"每个组件各自能用";这里证明的是
//! "32 个组件 + 框架原语能**组合**成一个真实形态的管理后台":
//! 登录页 → 顶栏 + 侧栏菜单 + 五个页面(工作台/数据分析/数据列表/表单页/
//! 个人中心),页面切换与登录态全部走 `if_block` 响应式重建。
//!
//! 运行:`cargo run -p arco-pro`
//! 离屏验证(不开窗):
//!   登录页  `cargo run -p arco-pro -- --png login.png`
//!   工作台  `cargo run -p arco-pro -- --png main.png --logged-in`
//!   其余页  `cargo run -p arco-pro -- --png list.png --logged-in --page 2`
//!
//! 视觉规范派生自 ByteDance Arco Design(MIT);本示例为非官方实现。

use std::rc::Rc;
use sv_arco::{
    AlertProps, BadgeProps, ButtonProps, CardProps, CheckboxProps, DatePickerProps, DividerProps,
    DropdownProps, GridColProps, GridRowProps, InputNumberProps, InputProps, LinkProps, ListProps,
    MenuProps, ModalProps, PaginationProps, PopconfirmProps, ProgressProps, RadioGroupProps,
    RadioProps, SelectProps, SkeletonProps, StepsProps, SwitchProps, TableProps, TabsProps,
    TagProps, TooltipProps, TreeProps, TypographyProps, alert, badge, button, card, checkbox,
    date_picker, divider, dropdown, grid_col, grid_row, input, input_number, link, list, menu,
    modal, pagination, popconfirm, progress, radio, radio_group, select, show_message, skeleton,
    steps, switch, table, tabs, tag, tooltip, tree, typography,
};
use sv_reactive::{Signal, state};
use sv_ui::{
    AlignItems, Border, Color, Direction, Doc, Edges, JustifyContent, Snippet, ViewId, if_block,
};

// ---- arco 令牌速查(手排布局用;组件内部自带令牌,这里只管壳层) ----
fn text_1() -> Color {
    Color::rgb(29, 33, 41)
}
fn text_2() -> Color {
    Color::rgb(78, 89, 105)
}
fn text_3() -> Color {
    Color::rgb(134, 144, 156)
}
fn primary_6() -> Color {
    Color::rgb(22, 93, 255)
}
fn primary_3() -> Color {
    Color::rgb(148, 191, 255)
}
fn fill_2() -> Color {
    Color::rgb(242, 243, 245)
}
fn line_3() -> Color {
    Color::rgb(229, 230, 235)
}

// ---- 小工具 ----
fn vbox(doc: &Doc, parent: ViewId) -> ViewId {
    let v = doc.create_view();
    doc.append(parent, v);
    v
}

fn hbox(doc: &Doc, parent: ViewId) -> ViewId {
    let v = vbox(doc, parent);
    doc.update_style(v, |s| {
        s.direction = Direction::Row;
        s.align_items = AlignItems::Center;
    });
    v
}

fn label(doc: &Doc, parent: ViewId, s: &str, size: f32, color: Color) -> ViewId {
    let t = doc.create_text(s);
    doc.append(parent, t);
    doc.update_style(t, move |st| {
        st.font_size = size;
        st.fg = Some(color);
    });
    t
}

/// 白底圆角卡壳(Card 组件负责"标题 + extra + 插槽"形态;纯容器场合用它)
fn panel(doc: &Doc, parent: ViewId) -> ViewId {
    let v = vbox(doc, parent);
    doc.update_style(v, |s| {
        s.bg = Some(Color::WHITE);
        s.corner_radius = 4.0;
        s.padding = Edges::all(20.0);
        s.gap = 16.0;
        s.align_items = AlignItems::Stretch;
    });
    v
}

// ================= 登录页 =================

fn login_page(doc: &Doc, parent: ViewId, logged_in: Signal<bool>) {
    let canvas = hbox(doc, parent);
    doc.update_style(canvas, |s| {
        s.align_items = AlignItems::Stretch;
        s.min_height = Some(900.0);
        s.bg = Some(Color::WHITE);
    });

    // 左:品牌区(arcoblue 实底 + 标语 + 卖点)
    let brand = vbox(doc, canvas);
    doc.update_style(brand, |s| {
        s.width = Some(500.0);
        s.bg = Some(primary_6());
        s.padding = Edges::all(56.0);
        s.gap = 18.0;
        s.justify_content = JustifyContent::Center;
    });
    label(doc, brand, "Arco Pro", 34.0, Color::WHITE);
    label(
        doc,
        brand,
        "开箱即用的中后台 · sv-arco 组合实证",
        16.0,
        Color::rgb(210, 226, 255),
    );
    let sep = vbox(doc, brand);
    doc.update_style(sep, |s| s.height = Some(14.0));
    for line in [
        "· 32 个 arco.design 对齐组件",
        "· 响应式登录态与页面切换(if_block)",
        "· 纯 Rust 场景树,无 WebView",
    ] {
        label(doc, brand, line, 14.0, Color::rgb(190, 218, 255));
    }

    // 右:表单区(居中)
    let side = vbox(doc, canvas);
    doc.update_style(side, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Center;
        s.justify_content = JustifyContent::Center;
        s.gap = 0.0;
    });
    let form = vbox(doc, side);
    doc.update_style(form, |s| {
        s.width = Some(360.0);
        s.gap = 18.0;
        s.align_items = AlignItems::Stretch;
    });
    label(doc, form, "登录 Arco Pro", 24.0, text_1());
    label(
        doc,
        form,
        "使用演示账号即可进入(admin / 任意密码)",
        13.0,
        text_3(),
    );

    input(
        doc,
        form,
        InputProps {
            value: state(String::from("admin")),
            placeholder: "用户名".into(),
            size: "large".into(),
            status: "default".into(),
            disabled: false,
        },
    );
    input(
        doc,
        form,
        InputProps {
            value: state(String::from("········")),
            placeholder: "密码".into(),
            size: "large".into(),
            status: "default".into(),
            disabled: false,
        },
    );

    let row = hbox(doc, form);
    doc.update_style(row, |s| s.justify_content = JustifyContent::SpaceBetween);
    checkbox(
        doc,
        row,
        CheckboxProps {
            label: "记住密码".into(),
            checked: state(true),
            disabled: false,
        },
    );
    link(
        doc,
        row,
        LinkProps {
            label: "忘记密码?".into(),
            status: "default".into(),
            disabled: false,
            on_click: Rc::new(|| {}),
        },
    );

    button(
        doc,
        form,
        ButtonProps {
            label: "登  录".into(),
            variant: "primary".into(),
            status: "default".into(),
            size: "large".into(),
            disabled: false,
            on_click: Rc::new(move || logged_in.set(true)),
        },
    );

    divider(
        doc,
        form,
        DividerProps {
            text: "其他登录方式".into(),
            vertical: false,
        },
    );
    let row = hbox(doc, form);
    doc.update_style(row, |s| {
        s.gap = 24.0;
        s.justify_content = JustifyContent::Center;
    });
    for name in ["手机验证码", "扫码登录", "注册账号"] {
        link(
            doc,
            row,
            LinkProps {
                label: name.into(),
                status: "default".into(),
                disabled: false,
                on_click: Rc::new(|| {}),
            },
        );
    }
}

// ================= 主布局 =================

fn main_layout(doc: &Doc, parent: ViewId, page: Signal<i32>, logged_in: Signal<bool>) {
    let shell = vbox(doc, parent);
    doc.update_style(shell, |s| {
        s.align_items = AlignItems::Stretch;
        s.bg = Some(fill_2());
    });

    // ---- 顶栏 ----
    let header = hbox(doc, shell);
    doc.update_style(header, |s| {
        s.height = Some(56.0);
        s.padding = Edges {
            top: 0.0,
            right: 20.0,
            bottom: 0.0,
            left: 20.0,
        };
        s.gap = 12.0;
        s.bg = Some(Color::WHITE);
        s.border = Some(Border {
            width: 1.0,
            color: line_3(),
        });
    });
    let logo = vbox(doc, header);
    doc.update_style(logo, |s| {
        s.width = Some(26.0);
        s.height = Some(26.0);
        s.corner_radius = 6.0;
        s.bg = Some(primary_6());
        s.align_items = AlignItems::Center;
        s.justify_content = JustifyContent::Center;
    });
    label(doc, logo, "A", 15.0, Color::WHITE);
    label(doc, header, "Arco Pro", 17.0, text_1());
    tag(
        doc,
        header,
        TagProps {
            label: "sv-arco 实证".into(),
            color: "arcoblue".into(),
            size: "small".into(),
        },
    );
    let spacer = vbox(doc, header);
    doc.update_style(spacer, |s| s.flex_grow = 1.0);

    let search_host = vbox(doc, header);
    doc.update_style(search_host, |s| {
        s.width = Some(220.0);
        s.align_items = AlignItems::Stretch;
    });
    input(
        doc,
        search_host,
        InputProps {
            value: state(String::new()),
            placeholder: "搜索功能、页面…".into(),
            size: "small".into(),
            status: "default".into(),
            disabled: false,
        },
    );
    badge(
        doc,
        header,
        BadgeProps {
            count: 5,
            max_count: 99,
            dot: false,
            color: "danger".into(),
        },
    );
    label(doc, header, "Psyche", 14.0, text_2());
    link(
        doc,
        header,
        LinkProps {
            label: "退出".into(),
            status: "default".into(),
            disabled: false,
            on_click: Rc::new(move || logged_in.set(false)),
        },
    );

    // ---- 侧栏 + 内容 ----
    let body = hbox(doc, shell);
    doc.update_style(body, |s| {
        s.align_items = AlignItems::Stretch;
        s.min_height = Some(830.0);
    });

    let sidebar = vbox(doc, body);
    doc.update_style(sidebar, |s| {
        s.width = Some(200.0);
        s.bg = Some(Color::WHITE);
        s.padding = Edges {
            top: 12.0,
            right: 8.0,
            bottom: 12.0,
            left: 8.0,
        };
        s.gap = 8.0;
        s.align_items = AlignItems::Stretch;
    });
    menu(
        doc,
        sidebar,
        MenuProps {
            items: vec![
                "工作台".into(),
                "数据分析".into(),
                "数据列表".into(),
                "表单页".into(),
                "个人中心".into(),
            ],
            selected: page,
        },
    );
    divider(
        doc,
        sidebar,
        DividerProps {
            text: String::new(),
            vertical: false,
        },
    );
    label(doc, sidebar, "v0.1.0 · svelte-rs", 12.0, text_3());

    let content = vbox(doc, body);
    doc.update_style(content, |s| {
        s.flex_grow = 1.0;
        s.flex_shrink = 1.0;
        s.padding = Edges::all(16.0);
        s.gap = 12.0;
        s.align_items = AlignItems::Stretch;
    });

    // 面包屑(随页联动)
    let crumb_host = vbox(doc, content);
    doc.update_style(crumb_host, |s| s.align_items = AlignItems::Stretch);
    {
        let names = ["工作台", "数据分析", "数据列表", "表单页", "个人中心"];
        // 文本节点随 page 重建:用 if_block 的重建语义最省事——单分支恒真不行,
        // 这里直接给每页一个条件分支(链式)
        for (i, name) in names.iter().enumerate() {
            let i = i as i32;
            let name = format!("首页 / {name}");
            if_block(
                doc,
                crumb_host,
                move || page.get() == i,
                move |d, p| {
                    label(d, p, &name, 13.0, text_3());
                },
                |_, _| {},
            );
        }
    }

    // 页面区:if_block 链(page 切换时旧页整树回收,响应式作用域随之销毁)
    let page_host = vbox(doc, content);
    doc.update_style(page_host, |s| {
        s.align_items = AlignItems::Stretch;
        s.gap = 12.0;
    });
    // 消息气泡挂 shell(切页不回收)
    let msg_host = shell;
    if_block(
        doc,
        page_host,
        move || page.get() == 0,
        page_dashboard,
        move |d, p| {
            if_block(
                d,
                p,
                move || page.get() == 1,
                page_analysis,
                move |d, p| {
                    if_block(
                        d,
                        p,
                        move || page.get() == 2,
                        move |d, p| page_list(d, p, msg_host),
                        move |d, p| {
                            if_block(
                                d,
                                p,
                                move || page.get() == 3,
                                move |d, p| page_form(d, p, msg_host),
                                page_profile,
                            );
                        },
                    );
                },
            );
        },
    );

    let footer = hbox(doc, shell);
    doc.update_style(footer, |s| {
        s.justify_content = JustifyContent::Center;
        s.padding = Edges::all(10.0);
    });
    label(
        doc,
        footer,
        "© 2026 svelte-rs · sv-arco(非官方 Arco 实现)",
        12.0,
        text_3(),
    );
}

// ================= 页 0:工作台 =================

fn page_dashboard(doc: &Doc, parent: ViewId) {
    // 欢迎条(Typography:title-2 + secondary)
    let welcome = panel(doc, parent);
    doc.update_style(welcome, |s| s.gap = 6.0);
    typography(
        doc,
        welcome,
        TypographyProps {
            text: "欢迎回来,Psyche".into(),
            kind: "title-2".into(),
        },
    );
    typography(
        doc,
        welcome,
        TypographyProps {
            text: "今天是 2026-07-26,系统运行正常;以下数据为演示数据。".into(),
            kind: "secondary".into(),
        },
    );

    // 四张指标卡(Grid 等分四列)
    let stats_host = vbox(doc, parent);
    doc.update_style(stats_host, |s| s.align_items = AlignItems::Stretch);
    grid_row(
        doc,
        stats_host,
        GridRowProps {
            gutter: 12.0,
            children: Rc::new(|d: &Doc, p: ViewId| {
                for (title, value, delta, up) in [
                    ("总访问量", "128,932", "+12.5%", true),
                    ("内容生产量", "1,024", "+3.2%", true),
                    ("评论量", "8,462", "-1.8%", false),
                    ("用户增长", "2,315", "+9.7%", true),
                ] {
                    grid_col(
                        d,
                        p,
                        GridColProps {
                            span: 1,
                            children: Rc::new(move |d: &Doc, p2: ViewId| {
                                let tile = d.create_view();
                                d.append(p2, tile);
                                d.update_style(tile, |s| {
                                    s.bg = Some(Color::WHITE);
                                    s.corner_radius = 4.0;
                                    s.padding = Edges::all(20.0);
                                    s.gap = 8.0;
                                });
                                label(d, tile, title, 13.0, text_3());
                                label(d, tile, value, 26.0, text_1());
                                let row = hbox(d, tile);
                                d.update_style(row, |s| s.gap = 8.0);
                                tag(
                                    d,
                                    row,
                                    TagProps {
                                        label: delta.into(),
                                        color: if up { "green" } else { "red" }.into(),
                                        size: "small".into(),
                                    },
                                );
                                label(d, row, "较上周", 12.0, text_3());
                            }) as Snippet,
                        },
                    );
                }
            }) as Snippet,
        },
    );

    // 内容数据(柱状图)+ 快捷操作
    let row = hbox(doc, parent);
    doc.update_style(row, |s| {
        s.gap = 12.0;
        s.align_items = AlignItems::Stretch;
    });

    let chart_host = vbox(doc, row);
    doc.update_style(chart_host, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        chart_host,
        CardProps {
            title: "内容数据(近 12 周)".into(),
            extra: "详情".into(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                bar_chart(
                    d,
                    p,
                    &[
                        ("W27", 46.0),
                        ("W28", 62.0),
                        ("W29", 55.0),
                        ("W30", 78.0),
                        ("W31", 70.0),
                        ("W32", 92.0),
                        ("W33", 84.0),
                        ("W34", 110.0),
                        ("W35", 96.0),
                        ("W36", 120.0),
                        ("W37", 105.0),
                        ("W38", 132.0),
                    ],
                );
            }) as Snippet,
        },
    );

    let quick_host = vbox(doc, row);
    doc.update_style(quick_host, |s| {
        s.width = Some(320.0);
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        quick_host,
        CardProps {
            title: "快捷操作".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                let grid = d.create_view();
                d.append(p, grid);
                d.update_style(grid, |s| {
                    s.direction = Direction::Row;
                    s.flex_wrap = sv_ui::FlexWrap::Wrap;
                    s.gap = 10.0;
                });
                for name in ["新建内容", "审批", "发布", "统计", "用户", "设置"] {
                    button(
                        d,
                        grid,
                        ButtonProps {
                            label: name.into(),
                            variant: "secondary".into(),
                            status: "default".into(),
                            size: "default".into(),
                            disabled: false,
                            on_click: Rc::new(|| {}),
                        },
                    );
                }
                divider(
                    d,
                    p,
                    DividerProps {
                        text: String::new(),
                        vertical: false,
                    },
                );
                progress(
                    d,
                    p,
                    ProgressProps {
                        percent: 72.0,
                        status: "default".into(),
                        width: 260.0,
                    },
                );
                let t = d.create_text("本月配额已用 72%");
                d.append(p, t);
                d.update_style(t, |s| {
                    s.font_size = 12.0;
                    s.fg = Some(Color::rgb(134, 144, 156));
                });
            }) as Snippet,
        },
    );

    // 动态 + 审批流
    let row = hbox(doc, parent);
    doc.update_style(row, |s| {
        s.gap = 12.0;
        s.align_items = AlignItems::Stretch;
    });
    let feed_host = vbox(doc, row);
    doc.update_style(feed_host, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        feed_host,
        CardProps {
            title: "最近动态".into(),
            extra: "全部".into(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                list(
                    d,
                    p,
                    ListProps {
                        header: String::new(),
                        items: vec![
                            "10:24 Psyche 发布了《调研 31 · 商用距离复核》".into(),
                            "09:58 CI 全绿:PR #72 已合并进 main".into(),
                            "09:12 sv-arco 组件库 D 轨道 A0–A6 完结".into(),
                            "昨天  Electron 对标 R1–R9 API 面对齐".into(),
                        ],
                    },
                );
            }) as Snippet,
        },
    );
    let flow_host = vbox(doc, row);
    doc.update_style(flow_host, |s| {
        s.width = Some(420.0);
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        flow_host,
        CardProps {
            title: "发布流程".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                steps(
                    d,
                    p,
                    StepsProps {
                        titles: vec!["创作".into(), "审核".into(), "发布".into()],
                        current: 1,
                    },
                );
                alert(
                    d,
                    p,
                    AlertProps {
                        title: String::new(),
                        content: "2 篇内容待审核,预计今日 18:00 前完成。".into(),
                        status: "info".into(),
                    },
                );
            }) as Snippet,
        },
    );
}

/// 手排柱状图:框架自由度的顺带展示(组件库之外,视图原语直接可用)
fn bar_chart(doc: &Doc, parent: ViewId, points: &[(&str, f32)]) {
    let chart = hbox(doc, parent);
    doc.update_style(chart, |s| {
        s.gap = 18.0;
        s.align_items = AlignItems::End;
        s.height = Some(170.0);
        s.padding = Edges {
            top: 8.0,
            right: 4.0,
            bottom: 8.0,
            left: 4.0,
        };
    });
    let max = points.iter().map(|(_, v)| *v).fold(1.0_f32, f32::max);
    for (i, (name, v)) in points.iter().enumerate() {
        let col = vbox(doc, chart);
        doc.update_style(col, |s| {
            s.gap = 6.0;
            s.align_items = AlignItems::Center;
        });
        let bar = vbox(doc, col);
        let h = (v / max) * 130.0;
        let c = if i % 2 == 0 { primary_6() } else { primary_3() };
        doc.update_style(bar, move |s| {
            s.width = Some(22.0);
            s.height = Some(h);
            s.bg = Some(c);
            s.corner_radius = 2.0;
        });
        label(doc, col, name, 11.0, text_3());
    }
}

// ================= 页 1:数据分析 =================

fn page_analysis(doc: &Doc, parent: ViewId) {
    let head = panel(doc, parent);
    doc.update_style(head, |s| s.gap = 12.0);
    tabs(
        doc,
        head,
        TabsProps {
            titles: vec!["流量概览".into(), "转化明细".into(), "留存".into()],
            active: state(0i32),
        },
    );
    bar_chart(
        doc,
        head,
        &[
            ("周一", 320.0),
            ("周二", 410.0),
            ("周三", 380.0),
            ("周四", 505.0),
            ("周五", 462.0),
            ("周六", 610.0),
            ("周日", 690.0),
        ],
    );

    let row = hbox(doc, parent);
    doc.update_style(row, |s| {
        s.gap = 12.0;
        s.align_items = AlignItems::Stretch;
    });
    let conv_host = vbox(doc, row);
    doc.update_style(conv_host, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        conv_host,
        CardProps {
            title: "渠道转化率".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                let col = d.create_view();
                d.append(p, col);
                d.update_style(col, |s| s.gap = 14.0);
                let p = col;
                for (name, pct, st) in [
                    ("自然搜索", 82.0, "success"),
                    ("社交媒体", 64.0, "default"),
                    ("外链投放", 47.0, "warning"),
                    ("邮件召回", 23.0, "error"),
                ] {
                    let row = d.create_view();
                    d.append(p, row);
                    d.update_style(row, |s| {
                        s.direction = Direction::Row;
                        s.align_items = AlignItems::Center;
                        s.gap = 12.0;
                    });
                    let t = d.create_text(name);
                    d.append(row, t);
                    d.update_style(t, |s| {
                        s.font_size = 13.0;
                        s.fg = Some(Color::rgb(78, 89, 105));
                        s.width = Some(70.0);
                    });
                    progress(
                        d,
                        row,
                        ProgressProps {
                            percent: pct,
                            status: st.into(),
                            width: 300.0,
                        },
                    );
                }
            }) as Snippet,
        },
    );
    let dist_host = vbox(doc, row);
    doc.update_style(dist_host, |s| {
        s.width = Some(380.0);
        s.align_items = AlignItems::Stretch;
        s.gap = 12.0;
    });
    card(
        doc,
        dist_host,
        CardProps {
            title: "客户端分布".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                table(
                    d,
                    p,
                    TableProps {
                        columns: vec!["平台".into(), "占比".into(), "周环比".into()],
                        rows: vec![
                            vec!["Windows".into(), "48%".into(), "+2.1%".into()],
                            vec!["macOS".into(), "31%".into(), "+0.8%".into()],
                            vec!["Linux".into(), "14%".into(), "-0.6%".into()],
                            vec!["其他".into(), "7%".into(), "+0.2%".into()],
                        ],
                    },
                );
            }) as Snippet,
        },
    );
    card(
        doc,
        dist_host,
        CardProps {
            title: "实时明细(拉取中)".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                skeleton(
                    d,
                    p,
                    SkeletonProps {
                        rows: 3,
                        width: 320.0,
                    },
                );
            }) as Snippet,
        },
    );
}

// ================= 页 2:数据列表 =================

fn page_list(doc: &Doc, parent: ViewId, msg_host: ViewId) {
    let wrap = panel(doc, parent);

    // 筛选行
    let filters = hbox(doc, wrap);
    doc.update_style(filters, |s| s.gap = 12.0);
    let kw_host = vbox(doc, filters);
    doc.update_style(kw_host, |s| {
        s.width = Some(220.0);
        s.align_items = AlignItems::Stretch;
    });
    input(
        doc,
        kw_host,
        InputProps {
            value: state(String::new()),
            placeholder: "订单号 / 客户名".into(),
            size: "default".into(),
            status: "default".into(),
            disabled: false,
        },
    );
    select(
        doc,
        filters,
        SelectProps {
            options: vec![
                "全部状态".into(),
                "已上线".into(),
                "审核中".into(),
                "已下线".into(),
            ],
            selected: state(0i32),
            placeholder: "状态".into(),
        },
    );
    button(
        doc,
        filters,
        ButtonProps {
            label: "查询".into(),
            variant: "primary".into(),
            status: "default".into(),
            size: "default".into(),
            disabled: false,
            on_click: Rc::new(|| {}),
        },
    );
    button(
        doc,
        filters,
        ButtonProps {
            label: "重置".into(),
            variant: "secondary".into(),
            status: "default".into(),
            size: "default".into(),
            disabled: false,
            on_click: Rc::new(|| {}),
        },
    );
    let spacer = vbox(doc, filters);
    doc.update_style(spacer, |s| s.flex_grow = 1.0);

    // 工具组:新建(Modal)/批量(Dropdown)/清空(Popconfirm)/帮助(Tooltip)
    {
        let modal_open = state(false);
        // 挂 parent 而非 wrap:overlay 锚点是零高占位,放进 gap 布局的
        // 卡片中段会顶出一条空白带
        modal(
            doc,
            parent,
            ModalProps {
                open: modal_open,
                title: "新建内容".into(),
                ok_text: "创建".into(),
                cancel_text: "取消".into(),
                on_ok: {
                    let d2 = doc.clone();
                    Rc::new(move || show_message(&d2, msg_host, "已创建(演示)", "success", 2500))
                },
                children: Rc::new(|d: &Doc, p: ViewId| {
                    let col = d.create_view();
                    d.append(p, col);
                    d.update_style(col, |s| {
                        s.gap = 10.0;
                        s.align_items = AlignItems::Stretch;
                        s.width = Some(320.0);
                    });
                    input(
                        d,
                        col,
                        InputProps {
                            value: state(String::new()),
                            placeholder: "标题".into(),
                            size: "default".into(),
                            status: "default".into(),
                            disabled: false,
                        },
                    );
                    select(
                        d,
                        col,
                        SelectProps {
                            options: vec!["图文".into(), "视频".into(), "专栏".into()],
                            selected: state(-1i32),
                            placeholder: "内容形态".into(),
                        },
                    );
                }) as Snippet,
            },
        );
        button(
            doc,
            filters,
            ButtonProps {
                label: "+ 新建".into(),
                variant: "primary".into(),
                status: "default".into(),
                size: "default".into(),
                disabled: false,
                on_click: Rc::new(move || modal_open.set(true)),
            },
        );
    }
    dropdown(
        doc,
        filters,
        DropdownProps {
            label: "批量操作".into(),
            options: vec!["批量上线".into(), "批量下线".into(), "导出 CSV".into()],
            on_select: Rc::new(|i| println!("批量操作 {i}")),
        },
    );
    {
        let d2 = doc.clone();
        popconfirm(
            doc,
            filters,
            PopconfirmProps {
                label: "清空".into(),
                title: "确认清空当前筛选结果吗?".into(),
                on_ok: Rc::new(move || {
                    show_message(&d2, msg_host, "已清空(演示)", "warning", 2500)
                }),
            },
        );
    }
    tooltip(
        doc,
        filters,
        TooltipProps {
            text: "列表数据为演示数据,操作不会真正生效".into(),
            label: "?".into(),
        },
    );

    table(
        doc,
        wrap,
        TableProps {
            columns: vec![
                "内容标题".into(),
                "作者".into(),
                "形态".into(),
                "状态".into(),
                "发布时间".into(),
            ],
            rows: vec![
                vec![
                    "调研 31 · 商用距离复核".into(),
                    "Psyche".into(),
                    "图文".into(),
                    "已上线".into(),
                    "2026-07-26".into(),
                ],
                vec![
                    "Electron 对标完成实录".into(),
                    "Psyche".into(),
                    "图文".into(),
                    "已上线".into(),
                    "2026-07-25".into(),
                ],
                vec![
                    "sv-arco A6 数据重件".into(),
                    "Claude".into(),
                    "专栏".into(),
                    "已上线".into(),
                    "2026-07-25".into(),
                ],
                vec![
                    "box-shadow 双轨渲染".into(),
                    "Claude".into(),
                    "图文".into(),
                    "审核中".into(),
                    "2026-07-25".into(),
                ],
                vec![
                    "SVG 图标管线".into(),
                    "Claude".into(),
                    "图文".into(),
                    "已上线".into(),
                    "2026-07-25".into(),
                ],
                vec![
                    "单实例与深链".into(),
                    "Psyche".into(),
                    "视频".into(),
                    "审核中".into(),
                    "2026-07-24".into(),
                ],
                vec![
                    "帧对齐调度 ADR-6".into(),
                    "Psyche".into(),
                    "专栏".into(),
                    "已下线".into(),
                    "2026-07-23".into(),
                ],
            ],
        },
    );

    let foot = hbox(doc, wrap);
    doc.update_style(foot, |s| {
        s.justify_content = JustifyContent::SpaceBetween;
    });
    label(doc, foot, "共 46 条 · 每页 7 条", 12.0, text_3());
    pagination(
        doc,
        foot,
        PaginationProps {
            pages: 7,
            current: state(0i32),
        },
    );
}

// ================= 页 3:表单页 =================

fn page_form(doc: &Doc, parent: ViewId, msg_host: ViewId) {
    let wrap = panel(doc, parent);
    doc.update_style(wrap, |s| s.gap = 24.0);
    steps(
        doc,
        wrap,
        StepsProps {
            titles: vec!["基本信息".into(), "渠道配置".into(), "完成创建".into()],
            current: 0,
        },
    );

    let form = vbox(doc, wrap);
    doc.update_style(form, |s| {
        s.gap = 16.0;
        s.width = Some(620.0);
        s.align_items = AlignItems::Stretch;
    });

    fn form_row(doc: &Doc, parent: ViewId, name: &str) -> ViewId {
        let row = hbox(doc, parent);
        doc.update_style(row, |s| s.gap = 16.0);
        let t = doc.create_text(name);
        doc.append(row, t);
        doc.update_style(t, |s| {
            s.font_size = 14.0;
            s.fg = Some(Color::rgb(78, 89, 105));
            s.width = Some(96.0);
            s.text_align = sv_ui::TextAlign::Right;
        });
        row
    }

    let r = form_row(doc, form, "活动名称");
    let host = vbox(doc, r);
    doc.update_style(host, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Stretch;
    });
    input(
        doc,
        host,
        InputProps {
            value: state(String::from("盛夏内容季")),
            placeholder: "请输入活动名称".into(),
            size: "default".into(),
            status: "default".into(),
            disabled: false,
        },
    );

    let r = form_row(doc, form, "投放渠道");
    select(
        doc,
        r,
        SelectProps {
            options: vec!["站内推荐".into(), "开屏".into(), "推送".into()],
            selected: state(0i32),
            placeholder: "选择渠道".into(),
        },
    );

    let r = form_row(doc, form, "内容形态");
    radio_group(
        doc,
        r,
        RadioGroupProps {
            options: vec!["图文".into(), "视频".into(), "直播".into()],
            selected: state(0i32),
            disabled: false,
        },
    );

    let r = form_row(doc, form, "起始日期");
    date_picker(
        doc,
        r,
        DatePickerProps {
            year: 2026,
            month: 8,
            on_pick: Rc::new(|y, m, d| println!("起始日期 {y}-{m:02}-{d:02}")),
        },
    );

    let r = form_row(doc, form, "每日限额");
    input_number(
        doc,
        r,
        InputNumberProps {
            value: state(50i32),
            step: 10,
            min: 0,
            max: 500,
            disabled: false,
        },
    );
    label(doc, r, "篇 / 日", 13.0, text_3());

    let r = form_row(doc, form, "通知方式");
    {
        // Radio 是受控单枚(checked 普通 bool):互斥不在组件里,由调用方
        // 持 signal + if_block 重建表达——正好把"受控"这条消费路径也验上
        let notify = state(0i32);
        let pair = move |d: &Doc, p: ViewId, sel: i32| {
            for (i, name) in ["站内信", "邮件"].iter().enumerate() {
                let i = i as i32;
                radio(
                    d,
                    p,
                    RadioProps {
                        label: (*name).into(),
                        checked: sel == i,
                        disabled: false,
                        on_select: Rc::new(move || notify.set(i)),
                    },
                );
            }
        };
        if_block(
            doc,
            r,
            move || notify.get() == 0,
            move |d, p| pair(d, p, 0),
            move |d, p| pair(d, p, 1),
        );
    }

    let r = form_row(doc, form, "自动续期");
    switch(
        doc,
        r,
        SwitchProps {
            checked: state(true),
            disabled: false,
            size: "default".into(),
        },
    );
    checkbox(
        doc,
        r,
        CheckboxProps {
            label: "到期短信提醒".into(),
            checked: state(false),
            disabled: false,
        },
    );

    let r = form_row(doc, form, "");
    let d2 = doc.clone();
    button(
        doc,
        r,
        ButtonProps {
            label: "提交".into(),
            variant: "primary".into(),
            status: "default".into(),
            size: "default".into(),
            disabled: false,
            on_click: Rc::new(move || {
                show_message(&d2, msg_host, "表单已提交(演示)", "success", 2500)
            }),
        },
    );
    button(
        doc,
        r,
        ButtonProps {
            label: "重置".into(),
            variant: "secondary".into(),
            status: "default".into(),
            size: "default".into(),
            disabled: false,
            on_click: Rc::new(|| {}),
        },
    );
}

// ================= 页 4:个人中心 =================

fn page_profile(doc: &Doc, parent: ViewId) {
    let row = hbox(doc, parent);
    doc.update_style(row, |s| {
        s.gap = 12.0;
        s.align_items = AlignItems::Stretch;
    });

    let info_host = vbox(doc, row);
    doc.update_style(info_host, |s| {
        s.width = Some(420.0);
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        info_host,
        CardProps {
            title: "个人信息".into(),
            extra: "编辑".into(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                let col = d.create_view();
                d.append(p, col);
                d.update_style(col, |s| {
                    s.gap = 14.0;
                    s.align_items = AlignItems::Stretch;
                });
                let p = col;
                let tags = d.create_view();
                d.append(p, tags);
                d.update_style(tags, |s| {
                    s.direction = Direction::Row;
                    s.gap = 8.0;
                });
                for (t, c) in [
                    ("管理员", "arcoblue"),
                    ("内容组", "green"),
                    ("2FA 已开", "cyan"),
                ] {
                    tag(
                        d,
                        tags,
                        TagProps {
                            label: t.into(),
                            color: c.into(),
                            size: "small".into(),
                        },
                    );
                }
                table(
                    d,
                    p,
                    TableProps {
                        columns: vec!["字段".into(), "值".into()],
                        rows: vec![
                            vec!["用户名".into(), "Psyche".into()],
                            vec!["邮箱".into(), "dereck@example.com".into()],
                            vec!["部门".into(), "内容平台部".into()],
                            vec!["入职".into(), "2024-03-11".into()],
                        ],
                    },
                );
                alert(
                    d,
                    p,
                    AlertProps {
                        title: String::new(),
                        content: "上次登录:2026-07-26 09:41(本机)".into(),
                        status: "info".into(),
                    },
                );
            }) as Snippet,
        },
    );

    let perm_host = vbox(doc, row);
    doc.update_style(perm_host, |s| {
        s.flex_grow = 1.0;
        s.align_items = AlignItems::Stretch;
    });
    card(
        doc,
        perm_host,
        CardProps {
            title: "权限树".into(),
            extra: String::new(),
            bordered: false,
            children: Rc::new(|d: &Doc, p: ViewId| {
                tree(
                    d,
                    p,
                    TreeProps {
                        groups: vec![
                            (
                                "内容管理".into(),
                                vec!["发布".into(), "审核".into(), "下线".into()],
                            ),
                            ("数据分析".into(), vec!["查看".into(), "导出".into()]),
                            ("系统设置".into(), vec!["用户管理".into()]),
                        ],
                        on_select: Rc::new(|g, l| println!("权限 组{g} 叶{l}")),
                    },
                );
            }) as Snippet,
        },
    );
}

// ================= 入口 =================

fn app(doc: &Doc, root: ViewId, start_logged_in: bool, start_page: i32) {
    doc.update_style(root, |s| s.align_items = AlignItems::Stretch);
    let logged_in = state(start_logged_in);
    let page = state(start_page);
    if_block(
        doc,
        root,
        move || logged_in.get(),
        move |d, p| main_layout(d, p, page, logged_in),
        move |d, p| login_page(d, p, logged_in),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let logged_in = args.iter().any(|a| a == "--logged-in");
    let page = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);
    // --flow:离屏交互流验证——从登录页起步,**真点**"登 录"按钮(找
    // primary 底色的可点节点),响应式 if_block 切到主布局后出图。
    // 证明的是登录态切换这条端到端链路,不只是静态渲染。
    if let Some(i) = args.iter().position(|a| a == "--flow") {
        let path = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "arco-pro-flow.png".into());
        let doc = sv_ui::Doc::new();
        let d = doc.clone();
        let (_, _scope) = sv_reactive::create_root(move || app(&d, d.root(), false, 0));
        let before = doc.read(|i| i.nodes.len());
        let login_btn = doc
            .read(|i| {
                i.nodes
                    .iter()
                    // primary 底色的可点节点有两个:勾选态 Checkbox 的 14px 方块
                    // 也命中——按"无固定宽"排除它,剩下的就是登录钮
                    .find(|(_, n)| {
                        n.on_click.is_some()
                            && n.style.bg == Some(primary_6())
                            && n.style.width.is_none()
                    })
                    .map(|(id, _)| id)
            })
            .expect("登录页应有 primary 登录钮");
        doc.click_handler(login_btn).expect("登录钮应可点")();
        let after = doc.read(|i| i.nodes.len());
        assert!(
            after > before * 2,
            "点击登录后应切到主布局(节点 {before} → {after})"
        );
        sv_shell::render_doc_to_png(&doc, 2880, 1800, 2.0, &path).expect("离屏渲染失败");
        println!(
            "交互流通过:登录页 {before} 节点 → 点击登录 → 主布局 {after} 节点,已渲染到 {path}"
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--png") {
        let path = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "arco-pro.png".into());
        sv_shell::render_to_png(
            move |d, r| app(d, r, logged_in, page),
            2880,
            1800,
            2.0,
            &path,
        )
        .expect("离屏渲染失败");
        println!("已渲染到 {path}");
        return;
    }
    let mut opts = sv_shell::WindowOptions::titled("Arco Pro · sv-arco 组合实证");
    opts.inner_size = Some((1440.0, 900.0));
    // 窗口模式从登录页进(体验完整流程);离屏出图用 --logged-in 直达各页
    sv_shell::run_app_with(opts, move |d, r| app(d, r, false, 0)).expect("运行失败");
}
