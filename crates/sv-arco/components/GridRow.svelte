<script>
// Arco Grid.Row(A4:横排容器 + gutter;24 栅格语义见 GridCol——无独立
// token 文件,上游 Grid 只吃全局 spacing,gutter 由调用方给)。
// 列宽按 GridCol.span 的 flex-grow 比例分(无百分比宽度,降级注明)
$props {
    gutter: f32 = 16.0,
    children: sv_ui::Snippet,
}
</script>

<view class="grow" style:gap={gutter}>
  {@render children()}
</view>

<style>
.grow { direction: row; align-items: stretch; }
</style>
