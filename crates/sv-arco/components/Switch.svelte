<script>
// Arco Switch(A2:circle 形态两尺寸;无 loading/无文案/无 line 形态)。
//
// 组件级取值出处:assets/switch-token.less(@arco-design/web-react 2.66.16):
//   default 轨 40×24(circle-default-width=size-10 L17 / switch-size-default=
//        size-6 L4),点 16(size-4,L9);small 轨 28×16(size-7 L18 /
//        size-4 L5),点 12px(L10);点白底(L37 dot-bg = bg-white)
//   开 = primary-6(L28),关 = fill-4(L29);禁用 开 primary-light-3(L30)
//        关 fill-2(L31);radius = 高/2 正圆端(上游 border-radius 由高派生)
//   点的贴边:上下左右 4px(default)/ 2px(small)= (轨高-点径)/2,
//        用 padding + justify-content 两态切换实现滑到左/右
$props {
    checked: $bindable(bool),
    disabled: bool = false,
    size: String = String::from("default"), // default | small
}
let small = size == "small";
</script>

<view class="track sz-default" class:sz-small={small}
      class:on={checked} class:track-off={disabled} class:on-off={checked && disabled}
      aria-label="开关"
      onclick={move || if !disabled { checked = !checked }}>
  <view class="dot dot-default" class:dot-small={small} />
</view>

<style>
/*ARCO_TOKENS*/

/* 轨:row 容器,点靠 justify-content 左/右两态滑 */
.track { direction: row; align-items: center; justify-content: flex-start;
  bg: var(--color-fill-4); cursor: pointer; }
.sz-default { width: 40px; height: 24px; radius: 12px; padding: 0 4px; }
.sz-small { width: 28px; height: 16px; radius: 8px; padding: 0 2px; }
.on { bg: var(--primary-6); justify-content: flex-end; }
.track-off { bg: var(--color-fill-2); cursor: not-allowed; }
.on-off { bg: var(--primary-3); }

.dot { bg: var(--color-bg-white); }
.dot-default { width: 16px; height: 16px; radius: 8px; }
.dot-small { width: 12px; height: 12px; radius: 6px; }
</style>
