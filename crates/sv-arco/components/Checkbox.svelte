<script>
// Arco Checkbox(A2:框 + 文本标签,双向 bind;无 indeterminate/无 Group 组件
// ——组标签由调用方排布,group spacing 令牌在注释里)。
//
// 组件级取值出处:assets/checkbox-token.less(@arco-design/web-react 2.66.16):
//   框 14×14(L9 mask-height),radius-small 2px(L7),border-2 2px(L5)
//   未选 bg = bg-2 白(L13),border fill-3(L18),hover border fill-4(L19)
//   选中 bg = primary-6、border 透明(L14/L20)→ 框元素原生绘制吃 bg/fg,
//        对勾色 = white(L33 check-icon)
//   禁用 bg fill-2 / 选中禁用 primary-light-3(L15/L16),文本 text-4(L25)
//   文本 body-3 14px(L28)text-1(L24);框-文本间距 spacing-4 8px(L27)
//   (组间距 = spacing-7 16px,L26——调用方排布用)
$props {
    label: String,
    checked: $bindable(bool),
    disabled: bool = false,
}
</script>

<view class="row" class:row-off={disabled}
      onclick={move || if !disabled { checked = !checked }}>
  <checkbox class="box" class:on={checked} class:box-off={disabled}
            class:on-off={checked && disabled}
            bind:checked={checked} disabled={disabled} aria-label={label} />
  <text class="lab" class:lab-off={disabled}>{label}</text>
</view>

<style>
/*ARCO_TOKENS*/

.row { direction: row; align-items: center; gap: 8px; cursor: pointer; }
.row-off { cursor: not-allowed; }

/* 未选:白底 + fill-3 边(hover 提亮到 fill-4);选中:primary-6 底白勾 */
.box { width: 14px; height: 14px; radius: var(--border-radius-small);
  bg: var(--color-bg-2); fg: var(--color-white);
  border: 2px solid var(--color-fill-3);
  &:hover { border: 2px solid var(--color-fill-4); } }
.on { bg: var(--primary-6); border: 2px solid var(--primary-6); }
.box-off { bg: var(--color-fill-2); border: 2px solid var(--color-fill-3); }
.on-off { bg: var(--primary-3); border: 2px solid var(--primary-3); }

.lab { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.lab-off { fg: var(--color-text-4); }
</style>
