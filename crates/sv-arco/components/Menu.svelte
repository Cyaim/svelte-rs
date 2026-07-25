<script>
// Arco Menu(A4:vertical 平铺,无嵌套子菜单/无折叠/无图标;light 主题)。
//
// 组件级取值出处:assets/menu-token.less(@arco-design/web-react 2.66.16):
//   字号 14(L3),radius-small(L5);item 间隙 spacing-2 4(L14)
//   light:item 默认 text-2(L33),hover/选中 bg fill-2(L30/L31),
//        选中文字 primary-6 + 500 字重(L7/L35,单字重降级)
//   item 高 40(上游 line-height 布局,取 arco 视觉常量)、横 padding 12
$props {
    items: Vec<String>,
    selected: $bindable(i32),
}
</script>

<view class="menu">
  {#each items as it, i}
    <view class="item" class:on={selected == i as i32}
          onclick={move || selected = i as i32}>
      <text class="item-text" class:text-on={selected == i as i32}>{it}</text>
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.menu { gap: 4px; }

.item { height: 40px; padding: 0 12px; radius: var(--border-radius-small);
  direction: row; align-items: center; cursor: pointer;
  &:hover { bg: var(--color-fill-2); } }
.on { bg: var(--color-fill-2); }

.item-text { font-size: 14px; fg: var(--color-text-2); }
.text-on { fg: var(--primary-6); }
</style>
