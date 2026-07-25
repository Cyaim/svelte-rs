//! sv-arco 组件橱窗(A1 静态件七件:Button/Tag/Badge/Divider/Alert/Typography/Link)。
//!
//! 组件库对外是 Rust 函数 API(跨 crate 没有 `<Button>` 标签,见 sv-arco
//! lib 文档),这里就用它 —— 也顺带验收这条消费路径。
//!
//! 运行:`cargo run -p arco-gallery`
//! 离屏验证:`cargo run -p arco-gallery -- --png arco-gallery.png`

use std::rc::Rc;
use sv_arco::{
    AlertProps, BadgeProps, ButtonProps, CardProps, CheckboxProps, DatePickerProps, DividerProps,
    DropdownProps, GridColProps, GridRowProps, InputNumberProps, InputProps, LinkProps, ListProps,
    MenuProps, ModalProps, PaginationProps, PopconfirmProps, ProgressProps, RadioGroupProps,
    SelectProps, SkeletonProps, StepsProps, SwitchProps, TableProps, TabsProps, TagProps,
    TooltipProps, TreeProps, TypographyProps, alert, badge, button, card, checkbox, date_picker,
    divider, dropdown, grid_col, grid_row, input, input_number, link, list, menu, modal,
    pagination, popconfirm, progress, radio_group, select, show_message, skeleton, steps, switch,
    table, tabs, tag, tooltip, tree, typography,
};
use sv_reactive::state;
use sv_ui::{AlignItems, Color, Direction, Doc, Edges, Style, ViewId};

fn btn(
    doc: &Doc,
    parent: ViewId,
    label: &str,
    variant: &str,
    status: &str,
    size: &str,
    disabled: bool,
) {
    button(
        doc,
        parent,
        ButtonProps {
            label: label.into(),
            variant: variant.into(),
            status: status.into(),
            size: size.into(),
            disabled,
            on_click: {
                let label = label.to_string();
                Rc::new(move || println!("点击:{label}"))
            },
        },
    );
}

fn section(doc: &Doc, parent: ViewId, title: &str) -> ViewId {
    let block = doc.create_view();
    doc.append(parent, block);
    doc.set_style(
        block,
        Style {
            gap: 10.0,
            ..Style::default()
        },
    );

    let t = doc.create_text(title);
    doc.append(block, t);
    doc.set_style(
        t,
        Style {
            font_size: 14.0,
            fg: Some(Color::rgb(29, 33, 41)), // color-text-1
            ..Style::default()
        },
    );

    let row = doc.create_view();
    doc.append(block, row);
    doc.set_style(
        row,
        Style {
            direction: Direction::Row,
            gap: 12.0,
            align_items: AlignItems::Center,
            ..Style::default()
        },
    );
    row
}

fn gallery(doc: &Doc, root: ViewId) {
    let page = doc.create_view();
    doc.append(root, page);
    doc.set_style(
        page,
        Style {
            padding: Edges::all(24.0),
            gap: 22.0,
            bg: Some(Color::rgb(255, 255, 255)),
            ..Style::default()
        },
    );

    let title = doc.create_text("sv-arco · A1–A6 全波次 32 组件(arco.design 对齐)");
    doc.append(page, title);
    doc.set_style(
        title,
        Style {
            font_size: 20.0,
            fg: Some(Color::rgb(29, 33, 41)),
            ..Style::default()
        },
    );

    let variants = ["primary", "secondary", "outline", "text"];
    let labels = ["Primary", "Secondary", "Outline", "Text"];

    let row = section(doc, page, "变体 × default");
    for (v, l) in variants.iter().zip(labels) {
        btn(doc, row, l, v, "default", "default", false);
    }

    let row = section(doc, page, "变体 × disabled");
    for (v, l) in variants.iter().zip(labels) {
        btn(doc, row, l, v, "default", "default", true);
    }

    for (status, zh) in [("warning", "警告"), ("danger", "危险"), ("success", "成功")] {
        let row = section(doc, page, &format!("状态色:{zh}({status})"));
        for (v, l) in variants.iter().zip(labels) {
            btn(doc, row, l, v, status, "default", false);
        }
    }

    let row = section(doc, page, "尺寸:mini / small / default / large");
    for size in ["mini", "small", "default", "large"] {
        btn(doc, row, size, "primary", "default", size, false);
    }

    // ---- Typography ----
    let row = section(doc, page, "Typography:字号阶梯 + 色档");
    for kind in [
        "display-1",
        "title-3",
        "title-2",
        "title-1",
        "body",
        "caption",
    ] {
        typography(
            doc,
            row,
            TypographyProps {
                text: kind.into(),
                kind: kind.into(),
            },
        );
    }
    let row = section(doc, page, "");
    for kind in ["secondary", "primary", "success", "warning", "danger"] {
        typography(
            doc,
            row,
            TypographyProps {
                text: kind.into(),
                kind: kind.into(),
            },
        );
    }

    // ---- Tag ----
    let row = section(doc, page, "Tag:14 色板");
    doc.set_style(
        row,
        Style {
            direction: Direction::Row,
            gap: 12.0,
            align_items: AlignItems::Center,
            flex_wrap: sv_ui::FlexWrap::Wrap,
            max_width: Some(560.0),
            ..Style::default()
        },
    );
    for color in [
        "gray",
        "red",
        "orangered",
        "orange",
        "gold",
        "yellow",
        "lime",
        "green",
        "cyan",
        "blue",
        "arcoblue",
        "purple",
        "pinkpurple",
        "magenta",
    ] {
        tag(
            doc,
            row,
            TagProps {
                label: color.into(),
                color: color.into(),
                size: "default".into(),
            },
        );
    }
    let row = section(doc, page, "Tag:四档尺寸");
    for size in ["small", "default", "medium", "large"] {
        tag(
            doc,
            row,
            TagProps {
                label: size.into(),
                color: "arcoblue".into(),
                size: size.into(),
            },
        );
    }

    // ---- Badge ----
    let row = section(doc, page, "Badge:count / 99+ / dot / 换色");
    badge(
        doc,
        row,
        BadgeProps {
            count: 5,
            max_count: 99,
            dot: false,
            color: "danger".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 42,
            max_count: 99,
            dot: false,
            color: "danger".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 100,
            max_count: 99,
            dot: false,
            color: "danger".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 7,
            max_count: 99,
            dot: false,
            color: "arcoblue".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 7,
            max_count: 99,
            dot: false,
            color: "green".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 7,
            max_count: 99,
            dot: false,
            color: "gray".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 0,
            max_count: 99,
            dot: true,
            color: "danger".into(),
        },
    );
    badge(
        doc,
        row,
        BadgeProps {
            count: 0,
            max_count: 99,
            dot: true,
            color: "arcoblue".into(),
        },
    );

    // ---- Divider(横向形态要吃满宽,放 stretch 容器)----
    let block = doc.create_view();
    doc.append(page, block);
    doc.set_style(
        block,
        Style {
            align_items: AlignItems::Stretch,
            width: Some(560.0),
            ..Style::default()
        },
    );
    let t = doc.create_text("Divider:纯线 / 带字 / 纵向");
    doc.append(block, t);
    doc.set_style(
        t,
        Style {
            font_size: 14.0,
            fg: Some(Color::rgb(29, 33, 41)),
            ..Style::default()
        },
    );
    typography(
        doc,
        block,
        TypographyProps {
            text: "上一段".into(),
            kind: "body".into(),
        },
    );
    divider(
        doc,
        block,
        DividerProps {
            text: String::new(),
            vertical: false,
        },
    );
    typography(
        doc,
        block,
        TypographyProps {
            text: "下一段".into(),
            kind: "body".into(),
        },
    );
    divider(
        doc,
        block,
        DividerProps {
            text: "分组标题".into(),
            vertical: false,
        },
    );
    let vrow = doc.create_view();
    doc.append(block, vrow);
    doc.set_style(
        vrow,
        Style {
            direction: Direction::Row,
            align_items: AlignItems::Center,
            ..Style::default()
        },
    );
    typography(
        doc,
        vrow,
        TypographyProps {
            text: "左".into(),
            kind: "body".into(),
        },
    );
    divider(
        doc,
        vrow,
        DividerProps {
            text: String::new(),
            vertical: true,
        },
    );
    typography(
        doc,
        vrow,
        TypographyProps {
            text: "右".into(),
            kind: "body".into(),
        },
    );

    // ---- Alert(同样吃满宽)----
    let block = doc.create_view();
    doc.append(page, block);
    doc.set_style(
        block,
        Style {
            align_items: AlignItems::Stretch,
            width: Some(560.0),
            gap: 10.0,
            ..Style::default()
        },
    );
    let t = doc.create_text("Alert:四状态 + 有/无标题");
    doc.append(block, t);
    doc.set_style(
        t,
        Style {
            font_size: 14.0,
            fg: Some(Color::rgb(29, 33, 41)),
            ..Style::default()
        },
    );
    alert(
        doc,
        block,
        AlertProps {
            title: String::new(),
            content: "info:这是一条无标题提示".into(),
            status: "info".into(),
        },
    );
    alert(
        doc,
        block,
        AlertProps {
            title: "成功".into(),
            content: "success:操作已完成,数据已保存。".into(),
            status: "success".into(),
        },
    );
    alert(
        doc,
        block,
        AlertProps {
            title: "注意".into(),
            content: "warning:磁盘空间不足 10%。".into(),
            status: "warning".into(),
        },
    );
    alert(
        doc,
        block,
        AlertProps {
            title: "出错了".into(),
            content: "error:网络连接失败,请稍后重试。".into(),
            status: "error".into(),
        },
    );

    // ---- Link ----
    let row = section(doc, page, "Link:四状态 + 禁用");
    for status in ["default", "success", "warning", "danger"] {
        link(
            doc,
            row,
            LinkProps {
                label: format!("链接-{status}"),
                status: status.into(),
                disabled: false,
                on_click: Rc::new(|| {}),
            },
        );
    }
    for status in ["default", "warning"] {
        link(
            doc,
            row,
            LinkProps {
                label: format!("禁用-{status}"),
                status: status.into(),
                disabled: true,
                on_click: Rc::new(|| {}),
            },
        );
    }

    // ==== A2 表单件 ====
    let row = section(doc, page, "Checkbox(点选切换 / 禁用)");
    for (label, checked, disabled) in [
        ("未选", false, false),
        ("已选", true, false),
        ("禁用", false, true),
        ("选中禁用", true, true),
    ] {
        checkbox(
            doc,
            row,
            CheckboxProps {
                label: label.into(),
                checked: state(checked),
                disabled,
            },
        );
    }

    let row = section(doc, page, "Radio.Group(互斥)");
    radio_group(
        doc,
        row,
        RadioGroupProps {
            options: vec!["甲".into(), "乙".into(), "丙".into()],
            selected: state(1i32),
            disabled: false,
        },
    );
    radio_group(
        doc,
        row,
        RadioGroupProps {
            options: vec!["禁用组".into(), "不可点".into()],
            selected: state(0i32),
            disabled: true,
        },
    );

    let row = section(doc, page, "Switch(两尺寸 / 禁用)");
    for (checked, disabled, size) in [
        (true, false, "default"),
        (false, false, "default"),
        (true, false, "small"),
        (true, true, "default"),
    ] {
        switch(
            doc,
            row,
            SwitchProps {
                checked: state(checked),
                disabled,
                size: size.into(),
            },
        );
    }

    let row = section(doc, page, "Input(状态 × 禁用;聚焦换肤)");
    for (status, disabled, text) in [
        ("default", false, "常规"),
        ("error", false, "错误态"),
        ("warning", false, "警告态"),
        ("default", true, "禁用"),
    ] {
        input(
            doc,
            row,
            InputProps {
                value: state(String::from(text)),
                placeholder: "请输入…".into(),
                size: "default".into(),
                status: status.into(),
                disabled,
            },
        );
    }

    let row = section(doc, page, "InputNumber(步进 / 钳制 0..=10)");
    input_number(
        doc,
        row,
        InputNumberProps {
            value: state(5i32),
            step: 1,
            min: 0,
            max: 10,
            disabled: false,
        },
    );
    input_number(
        doc,
        row,
        InputNumberProps {
            value: state(3i32),
            step: 1,
            min: 0,
            max: 10,
            disabled: true,
        },
    );

    // ==== A4 容器布局件 ====
    let row = section(doc, page, "Card(标题 + extra + 插槽)");
    card(
        doc,
        row,
        CardProps {
            title: "卡片标题".into(),
            extra: "更多".into(),
            bordered: true,
            children: Rc::new(|d: &Doc, p: ViewId| {
                let t = d.create_text("卡片内容区:任意子树经 children 插槽注入。");
                d.append(p, t);
            }) as sv_ui::Snippet,
        },
    );

    let row = section(doc, page, "Grid(span 比例列 3:1)");
    let grid_host = doc.create_view();
    doc.append(row, grid_host);
    doc.update_style(grid_host, |s| {
        s.width = Some(480.0);
        s.align_items = AlignItems::Stretch;
    });
    let row = grid_host;
    grid_row(
        doc,
        row,
        GridRowProps {
            gutter: 16.0,
            children: Rc::new(|d: &Doc, p: ViewId| {
                for (span, label, c) in [
                    (3, "span=3", Color::rgb(148, 191, 255)),
                    (1, "span=1", Color::rgb(190, 218, 255)),
                ] {
                    grid_col(
                        d,
                        p,
                        GridColProps {
                            span,
                            children: Rc::new(move |d: &Doc, p2: ViewId| {
                                let v = d.create_view();
                                d.append(p2, v);
                                d.update_style(v, move |s| {
                                    s.bg = Some(c);
                                    s.padding = Edges::all(10.0);
                                    s.corner_radius = 2.0;
                                });
                                let t = d.create_text(label);
                                d.append(v, t);
                            }) as sv_ui::Snippet,
                        },
                    );
                }
            }) as sv_ui::Snippet,
        },
    );

    let row = section(doc, page, "List(头 + 分隔行,hover 提亮)");
    list(
        doc,
        row,
        ListProps {
            header: "清单".into(),
            items: vec!["第一行".into(), "第二行".into(), "第三行".into()],
        },
    );

    let row = section(doc, page, "Menu(vertical 平铺,选中态)");
    menu(
        doc,
        row,
        MenuProps {
            items: vec!["首页".into(), "组件".into(), "设置".into()],
            selected: state(1i32),
        },
    );

    let row = section(doc, page, "Tabs(line 形态,墨条)");
    tabs(
        doc,
        row,
        TabsProps {
            titles: vec!["页签一".into(), "页签二".into(), "页签三".into()],
            active: state(0i32),
        },
    );

    let row = section(doc, page, "Progress(四状态)");
    {
        let col = doc.create_view();
        doc.append(row, col);
        doc.update_style(col, |s| s.gap = 10.0);
        for (pct, st) in [
            (35.0, "default"),
            (100.0, "success"),
            (60.0, "error"),
            (80.0, "warning"),
        ] {
            progress(
                doc,
                col,
                ProgressProps {
                    percent: pct,
                    status: st.into(),
                    width: 220.0,
                },
            );
        }
    }

    let row = section(doc, page, "Pagination(active + 越界钳)");
    pagination(
        doc,
        row,
        PaginationProps {
            pages: 5,
            current: state(2i32),
        },
    );

    let row = section(doc, page, "Steps(finish / process / wait)");
    steps(
        doc,
        row,
        StepsProps {
            titles: vec!["填写".into(), "确认".into(), "完成".into()],
            current: 1,
        },
    );

    let row = section(doc, page, "Skeleton(3 行,末行短)");
    skeleton(
        doc,
        row,
        SkeletonProps {
            rows: 3,
            width: 320.0,
        },
    );

    // ==== A5 弹层件(窗口化运行可交互;离屏显示触发器)====
    let row = section(
        doc,
        page,
        "弹层件:Dropdown / Select / Popconfirm / Tooltip / Modal / Message",
    );
    dropdown(
        doc,
        row,
        DropdownProps {
            label: "下拉菜单".into(),
            options: vec!["新建".into(), "打开".into(), "保存".into()],
            on_select: Rc::new(|i| println!("下拉选了 {i}")),
        },
    );
    select(
        doc,
        row,
        SelectProps {
            options: vec!["苹果".into(), "香蕉".into(), "樱桃".into()],
            selected: state(-1i32),
            placeholder: "选水果".into(),
        },
    );
    popconfirm(
        doc,
        row,
        PopconfirmProps {
            label: "删除".into(),
            title: "确认删除这一项吗?".into(),
            on_ok: Rc::new(|| println!("已确认删除")),
        },
    );
    tooltip(
        doc,
        row,
        TooltipProps {
            text: "这是 arco tooltip(400ms 延时)".into(),
            label: "悬停看提示".into(),
        },
    );
    {
        let modal_open = state(false);
        modal(
            doc,
            page,
            ModalProps {
                open: modal_open,
                title: "确认操作".into(),
                ok_text: "确定".into(),
                cancel_text: "取消".into(),
                on_ok: Rc::new(|| println!("Modal OK")),
                children: Rc::new(|d: &Doc, p: ViewId| {
                    let t =
                        d.create_text("模态内容:焦点陷阱 / Esc / 点外关闭由 overlay 原语代付。");
                    d.append(p, t);
                }) as sv_ui::Snippet,
            },
        );
        let btn_open = doc.create_button("打开 Modal");
        doc.append(row, btn_open);
        doc.update_style(btn_open, |s| {
            s.padding = Edges::all(8.0);
            s.corner_radius = 2.0;
            s.bg = Some(Color::rgb(22, 93, 255));
            s.fg = Some(Color::WHITE);
        });
        doc.set_on_click(btn_open, move || modal_open.set(true));
    }
    // ==== A3 图标 ====
    let row = section(doc, page, "Icons(A3 管线:线性描边系 + 填充系,fg 上色)");
    for (data, color) in [
        (sv_arco::icons::check(), Color::rgb(0, 180, 42)),
        (sv_arco::icons::close(), Color::rgb(245, 63, 63)),
        (sv_arco::icons::down(), Color::rgb(78, 89, 105)),
        (sv_arco::icons::loading(), Color::rgb(22, 93, 255)),
        (sv_arco::icons::info_circle_fill(), Color::rgb(22, 93, 255)),
        (sv_arco::icons::check_circle_fill(), Color::rgb(0, 180, 42)),
        (
            sv_arco::icons::exclamation_circle_fill(),
            Color::rgb(255, 125, 0),
        ),
        (sv_arco::icons::close_circle_fill(), Color::rgb(245, 63, 63)),
    ] {
        let holder = doc.create_view();
        doc.append(row, holder);
        doc.update_style(holder, move |s| s.fg = Some(color));
        sv_arco::icons::mount_icon(doc, holder, data, 24.0);
    }

    // ==== A6 数据重件 ====
    let row = section(doc, page, "Table(表头 + 等分列 + 行分隔)");
    {
        let host = doc.create_view();
        doc.append(row, host);
        doc.update_style(host, |s| {
            s.width = Some(420.0);
            s.align_items = AlignItems::Stretch;
        });
        table(
            doc,
            host,
            TableProps {
                columns: vec!["姓名".into(), "年龄".into(), "城市".into()],
                rows: vec![
                    vec!["甲".into(), "30".into(), "北京".into()],
                    vec!["乙".into(), "25".into(), "上海".into()],
                    vec!["丙".into(), "35".into(), "深圳".into()],
                ],
            },
        );
    }

    let row = section(doc, page, "Tree(两级,展开/收起 + 选中)");
    tree(
        doc,
        row,
        TreeProps {
            groups: vec![
                ("前端".into(), vec!["组件库".into(), "编译器".into()]),
                ("后端".into(), vec!["渲染壳".into()]),
            ],
            on_select: Rc::new(|g, l| println!("选了 组{g} 叶{l}")),
        },
    );

    let row = section(doc, page, "DatePicker(内联月面板,2026-07)");
    date_picker(
        doc,
        row,
        DatePickerProps {
            year: 2026,
            month: 7,
            on_pick: Rc::new(|y, m, d| println!("选了 {y}-{m:02}-{d:02}")),
        },
    );

    {
        let d2 = doc.clone();
        let btn_msg = doc.create_button("发 Message");
        doc.append(row, btn_msg);
        doc.update_style(btn_msg, |s| {
            s.padding = Edges::all(8.0);
            s.corner_radius = 2.0;
            s.bg = Some(Color::rgb(0, 180, 42));
            s.fg = Some(Color::WHITE);
        });
        let host = page;
        doc.set_on_click(btn_msg, move || {
            show_message(&d2, host, "操作成功(3s 后消失)", "success", 3000);
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--png") {
        let path = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| "arco-gallery.png".into());
        sv_shell::render_to_png(gallery, 1280, 8000, 2.0, &path).expect("离屏渲染失败");
        println!("已渲染到 {path}");
        return;
    }
    sv_shell::run_app("sv-arco 组件橱窗", gallery).expect("运行失败");
}
