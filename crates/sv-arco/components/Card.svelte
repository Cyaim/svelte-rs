<script>
// Arco Card(A4:标题栏 + extra + 内容插槽;无 meta/actions/阴影——无阴影
// 是 A3 前的全局降级)。
//
// 组件级取值出处:assets/card-token.less(@arco-design/web-react 2.66.16):
//   容器 bg-2 白底(L25)、border-1 1px neutral-3→gray-3(L26/L36)、
//        radius-small(L38)
//   标题栏 高 46px(L12)、横 padding spacing-7 16(L16)、title-1 16px(L13)
//        500 字重(L22,单字重降级)text-1(L27);extra primary-6 body-3
//        (L28/L14);栏底 border-1 分隔(L37,画成 1px 线视图)
//   内容 padding 16 全向(L17/L18),body-3 text-2(L15/L29)
$props {
    title: String,
    extra: String = String::new(),
    bordered: bool = true,
    children: sv_ui::Snippet,
}
let has_extra = !extra.is_empty();
</script>

<view class="card" class:card-borderless={!bordered}>
  <view class="head">
    <text class="title">{title}</text>
    {#if has_extra}
      <text class="extra">{extra}</text>
    {/if}
  </view>
  <view class="headline" />
  <view class="body">
    {@render children()}
  </view>
</view>

<style>
/*ARCO_TOKENS*/

.card { bg: var(--color-bg-2); radius: var(--border-radius-small);
  border: 1px solid var(--gray-3); }
.card-borderless { radius: 0px; border: 1px solid var(--color-bg-2); }

.head { height: 46px; padding: 0 16px; direction: row;
  align-items: center; justify-content: space-between; }
.title { font-size: var(--font-size-title-1); fg: var(--color-text-1); }
.extra { font-size: var(--font-size-body-3); fg: var(--primary-6); }
.headline { height: 1px; bg: var(--gray-3); }

.body { padding: 16px; }
</style>
