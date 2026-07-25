<script>
// Arco List(A4:字符串行 + 可选头;无 meta/actions/分页联动)。
//
// 组件级取值出处:assets/list-token.less(@arco-design/web-react 2.66.16):
//   容器 border 1px neutral-3→gray-3(L3/L4)、radius-medium 4(L5)
//   头 padding 12/20(default,L26/L27)title-1 16(L13)500→单字重降级
//        text-1(L12)
//   行 padding 13/20(L28/L29)body-3(L8)text-1(L7),hover bg fill-1
//        (L14);行间 1px 分隔线(上游 border-bottom,画成线视图,末行不画)
$props {
    header: String = String::new(),
    items: Vec<String>,
}
let has_header = !header.is_empty();
let count = items.len() as i32;
</script>

<view class="list">
  {#if has_header}
    <view class="head"><text class="head-text">{header}</text></view>
    <view class="line" />
  {/if}
  {#each items as it, i}
    <view class="item-wrap">
      <view class="item"><text class="item-text">{it}</text></view>
      {#if (i as i32) < count - 1}
        <view class="line" />
      {/if}
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.list { border: 1px solid var(--gray-3); radius: var(--border-radius-medium);
  bg: var(--color-bg-2); }

.head { padding: 12px 20px; }
.head-text { font-size: var(--font-size-title-1); fg: var(--color-text-1); }

.item-wrap { }
.item { padding: 13px 20px;
  &:hover { bg: var(--color-fill-1); } }
.item-text { font-size: var(--font-size-body-3); fg: var(--color-text-1); }

.line { height: 1px; bg: var(--gray-3); }
</style>
