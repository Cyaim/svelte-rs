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
</script>

<!-- extra 恒渲染(空串零宽不可见):包 {#if} 会引入块容器,它在 Row 父里
     镜像 grow=1 占满剩余宽,extra 变成贴着标题左对齐——head 的
     space-between 就废了(if_block 包装参与布局,open-issues 有案) -->
<view class="card" class:card-borderless={!bordered}>
  <view class="head">
    <text class="title">{title}</text>
    <text class="extra">{extra}</text>
  </view>
  <view class="headline" />
  <view class="body">
    {@render children()}
  </view>
</view>

<style>
/*ARCO_TOKENS*/

/* stretch 是承重的:head 的 space-between 要有整行余量才成立,headline
   1px 分隔线要满宽才可见——缺它俩就退化成"extra 贴标题、无分隔线"
   (2026-07-26 实机清单 B1 的根因) */
.card { bg: var(--color-bg-2); radius: var(--border-radius-small);
  border: 1px solid var(--gray-3); align-items: stretch; }
.card-borderless { radius: 0px; border: 1px solid var(--color-bg-2); }

.head { height: 46px; padding: 0 16px; direction: row;
  align-items: center; justify-content: space-between; }
.title { font-size: var(--font-size-title-1); fg: var(--color-text-1); }
.extra { font-size: var(--font-size-body-3); fg: var(--primary-6); }
.headline { height: 1px; bg: var(--gray-3); }

.body { padding: 16px; }
</style>
