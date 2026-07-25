<script>
// Arco Progress(A4:line 形态 + 右侧百分比文字;无 circle/steps 形态/无动画)。
//
// 组件级取值出处:assets/progress-token.less(@arco-design/web-react 2.66.16):
//   轨 fill-3(L1),条 primary-6 / success-6 / danger-6 / warning-6
//        (L2-L4/L57);条高 4(arco line strokeWidth 默认,视觉常量)
//   文字 body-1 12(L7)text-2(L17),距条 spacing-7 16(L14)
// percent 是普通 prop(建树定值);轨宽由 width 给,条宽 = width×percent/100
// 经 @attach 写入(style: 指令无法算带 prop 的乘式宽度)
$props {
    percent: f32,          // 0..=100
    status: String = String::from("default"), // default | success | error | warning
    width: f32 = 200.0,
}
</script>

<view class="row">
  <view class="track" style:width={width}>
    <view class="bar"
          class:bar-success={status == "success"}
          class:bar-error={status == "error"}
          class:bar-warning={status == "warning"}
          {@attach move |doc: &sv_ui::Doc, id: sv_ui::ViewId| {
              let w = (width * percent.clamp(0.0, 100.0) / 100.0).round();
              doc.update_style(id, |s| s.width = Some(w));
          }} />
  </view>
  <text class="pct">{format!("{}%", percent.round() as i32)}</text>
</view>

<style>
/*ARCO_TOKENS*/

.row { direction: row; align-items: center; gap: 16px; }

.track { height: 4px; radius: 2px; bg: var(--color-fill-3); }
.bar { height: 4px; radius: 2px; bg: var(--primary-6); }
.bar-success { bg: var(--success-6); }
.bar-error { bg: var(--danger-6); }
.bar-warning { bg: var(--warning-6); }

.pct { font-size: var(--font-size-body-1); fg: var(--color-text-2); }
</style>
