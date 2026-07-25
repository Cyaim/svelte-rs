<script>
// Arco Table(A6 降级版:字符串单元格 + 等宽列;无排序/筛选/固定列/展开行/
// 选择列/分页联动——那些各是独立交互件,按需另加)。
//
// 组件级取值出处:assets/table-token.less(@arco-design/web-react 2.66.16):
//   单元格 padding 9/16(L3/L4 default),body-3(L12)
//   表头 bg neutral-2→gray-2(L35),字色 gray-10→text-1 实值(L34),
//        500 字重(单字重降级)
//   边框/行分隔 neutral-3→gray-3(L31),外框 radius-medium(L32)
//   行 hover bg fill-1(上游 body hover 惯例,同 List)
//   列宽:等分(flex-grow=1;无列宽配置,降级注明)
$props {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}
let row_count = rows.len() as i32;
</script>

<view class="table">
  <view class="hrow">
    {#each columns as c, _i}
      <view class="hcell"><text class="htext">{c}</text></view>
    {/each}
  </view>
  <view class="line" />
  {#each rows as r, ri}
    <view class="rwrap">
      <view class="brow">
        {#each r as cell, _ci}
          <view class="bcell"><text class="btext">{cell}</text></view>
        {/each}
      </view>
      {#if (ri as i32) < row_count - 1}
        <view class="line" />
      {/if}
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.table { border: 1px solid var(--gray-3); radius: var(--border-radius-medium);
  bg: var(--color-bg-2); align-items: stretch; }

.hrow { direction: row; align-items: stretch; bg: var(--gray-2); }
.hcell { padding: 9px 16px; flex-grow: 1; }
.htext { font-size: var(--font-size-body-3); fg: var(--color-text-1); }

.rwrap { align-items: stretch; }
.brow { direction: row; align-items: stretch;
  &:hover { bg: var(--color-fill-1); } }
.bcell { padding: 9px 16px; flex-grow: 1; }
.btext { font-size: var(--font-size-body-3); fg: var(--color-text-1); }

.line { height: 1px; bg: var(--gray-3); }
</style>
