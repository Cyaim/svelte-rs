<script>
// Arco Tooltip(A5:悬停气泡,框架 tooltip 原语代付 400ms 延时/防抖/
// 不可命中/a11y 描述;无四向箭头/无受控 visible)。
//
// 组件级取值出处:assets/tooltip-token.less(@arco-design/web-react 2.66.16):
//   padding 8/12(L4/L3 spacing-4/6),radius-small(L11),白字(L13)
//   底色 = --color-tooltip-bg(本 :root 未导出该别名,取 arco 亮主题实值
//   text-1 色 #1D2129——tooltip-bg 即深灰,出处注释即据)body-3 字号(L10)
$props {
    text: String,
    label: String, // 触发区文案(v0 触发区是文本;任意子树触发待 children 版)
}
</script>

<text class="trigger" {@attach move |doc: &sv_ui::Doc, id: sv_ui::ViewId| {
    let tip = text.clone();
    sv_ui::tooltip(doc, id, 400, &tip.clone(), move |d, root| {
        d.update_style(root, |s| {
            s.padding = sv_ui::Edges { top: 8.0, right: 12.0, bottom: 8.0, left: 12.0 };
            s.bg = Some(sv_ui::Color::rgb(29, 33, 41));
            s.corner_radius = 2.0;
        });
        let t = d.create_text(&tip);
        d.append(root, t);
        d.update_style(t, |s| {
            s.fg = Some(sv_ui::Color::WHITE);
            s.font_size = 14.0;
        });
    });
}}>{label}</text>

<style>
/*ARCO_TOKENS*/
.trigger { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
</style>
