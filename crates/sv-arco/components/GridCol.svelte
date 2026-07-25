<script>
// Arco Grid.Col(A4:配 GridRow;`span` 是 24 栅格语义的**比例降级**——
// 无百分比宽度,用 flex-grow=span 等效分配。span 相加不必等于 24,
// 比例即所占份额)。@attach 把 span 写进 flex-grow(style: 指令无该键)
$props {
    span: i32 = 1,
    children: sv_ui::Snippet,
}
</script>

<view class="col" {@attach move |doc: &sv_ui::Doc, id: sv_ui::ViewId| {
    doc.update_style(id, |s| s.flex_grow = span as f32);
}}>
  {@render children()}
</view>

<style>
/* 列内容横向撑满列宽(列是 flex-grow 比例项,内容不该缩水) */
.col { align-items: stretch; }
</style>
