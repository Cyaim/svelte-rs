<script>
// Arco Skeleton(A4:文本行占位;无图占位/无闪动动画——动画是全局降级)。
//
// 组件级取值出处:assets/skeleton-token.less(@arco-design/web-react
// 2.66.16):行底 fill-2(L1),行高 size-4 16(L10),行距取 spacing-6 12
// (上游行距由 line-height 派生,取视觉常量);末行 60% 短行(上游惯例,
// 无百分比宽度 → 固定 160px 降级)。radius-small 圆角
$props {
    rows: i32 = 3,
    width: f32 = 320.0,
}
let idx: Vec<i32> = (0..rows).collect();
let count = rows;
</script>

<view class="sk">
  {#each idx as _r, i}
    <view class="bar"
          {@attach move |doc: &sv_ui::Doc, id: sv_ui::ViewId| {
              // 末行 60% 短行;其余整宽(无百分比宽度,按 prop 算)
              let last = (i as i32) == count - 1;
              let w = if last { (width * 0.6).round() } else { width };
              doc.update_style(id, |s| s.width = Some(w));
          }} />
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.sk { gap: 12px; }
.bar { height: 16px; radius: var(--border-radius-small); bg: var(--color-fill-2); }
</style>
