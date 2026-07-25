<script>
// Arco Radio(A2:受控单选项——互斥归 RadioGroup/调用方,本组件只画态 + 报点选。
// 无 button 形态)。
//
// 组件级取值出处:assets/radio-token.less(@arco-design/web-react 2.66.16):
//   圈 14×14(L5 layout-height),border-2 2px(L4),radius-circle 正圆(L9)
//   未选 bg = bg-2(L8),border neutral-3(L3;hover 同色 L6——arco 亮色
//        主题 hover 不变圈色,变的是外圈 mask,降级不做)
//   选中 bg = primary-6(L9)+ 白点(内点 = 视觉近似 6px,上游用 ::after
//        transform 缩放无常量,取几何中点尺寸,注释即出处)
//   禁用 bg fill-2 / 选中禁用 primary-light-3(L11/L12),点转 fill-2(L13)
//   文本 body-3(L18)text-1(L15)/ 禁用 text-4(L16);圈-文间距 spacing-4(L23)
$props {
    label: String,
    checked: bool = false,
    disabled: bool = false,
    on_select: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(|| {}),
}
</script>

<view class="row" class:row-off={disabled}
      onclick={move || if !disabled { on_select() }}>
  <view class="ring" class:on={checked} class:ring-off={disabled}
        class:on-off={checked && disabled} aria-label={label}>
    {#if checked}
      <view class="dot" class:dot-off={disabled} />
    {/if}
  </view>
  <text class="lab" class:lab-off={disabled}>{label}</text>
</view>

<style>
/*ARCO_TOKENS*/

.row { direction: row; align-items: center; gap: 8px; cursor: pointer; }
.row-off { cursor: not-allowed; }

/* 圈:14×14 正圆,内容居中(白点) */
.ring { width: 14px; height: 14px; radius: 7px;
  bg: var(--color-bg-2); border: 2px solid var(--gray-3);
  align-items: center; justify-content: center; }
.on { bg: var(--primary-6); border: 2px solid var(--primary-6); }
.ring-off { bg: var(--color-fill-2); }
.on-off { bg: var(--primary-3); border: 2px solid var(--primary-3); }

.dot { width: 6px; height: 6px; radius: 3px; bg: var(--color-white); }
.dot-off { bg: var(--color-fill-2); }

.lab { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.lab-off { fg: var(--color-text-4); }
</style>
