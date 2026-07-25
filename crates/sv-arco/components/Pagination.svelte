<script>
// Arco Pagination(A4:全量页码 + 前后翻;无省略折叠/无 jumper/无 pageSize
// 切换——页数大时的折叠是后续)。
//
// 组件级取值出处:assets/pagination-token.less(@arco-design/web-react
// 2.66.16):页码项 32 见方(size-default,L13)radius-small(L5)间距
// spacing-4 8(L6);文字 text-2 body-3(L35/L18),hover bg fill-1(L32),
// **active:bg primary-light-1(--primary-1)+ 文字 primary-6**(L31/L37);
// 箭头同项样式,越界禁用 text-4(L52)。箭头字形 ‹ ›(无图标降级)
$props {
    pages: i32,
    current: $bindable(i32), // 0 基
}
let idx: Vec<i32> = (0..pages).collect();
</script>

<view class="pager">
  <view class="item" class:item-off={current == 0}
        onclick={move || if current > 0 { current = current - 1 }}>
    <text class="num" class:num-off={current == 0}>‹</text>
  </view>
  {#each idx as p, _i}
    <view class="item" class:on={current == p}
          onclick={move || current = p}>
      <text class="num" class:num-on={current == p}>{format!("{}", p + 1)}</text>
    </view>
  {/each}
  <view class="item" class:item-off={current >= pages - 1}
        onclick={move || if current < pages - 1 { current = current + 1 }}>
    <text class="num" class:num-off={current >= pages - 1}>›</text>
  </view>
</view>

<style>
/*ARCO_TOKENS*/

.pager { direction: row; align-items: center; gap: 8px; }

.item { width: 32px; height: 32px; radius: var(--border-radius-small);
  align-items: center; justify-content: center; cursor: pointer;
  &:hover { bg: var(--color-fill-1); } }
.on { bg: var(--primary-1); }
.item-off { cursor: not-allowed; }

.num { font-size: var(--font-size-body-3); fg: var(--color-text-2); }
.num-on { fg: var(--primary-6); }
.num-off { fg: var(--color-text-4); }
</style>
