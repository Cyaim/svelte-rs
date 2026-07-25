<script>
// Arco Tabs(A4:line 形态页签头,active 双向;内容区归调用方按 active 渲染
// ——无 card/capsule 形态/无滚动页签)。
//
// 组件级取值出处:assets/tabs-token.less(@arco-design/web-react 2.66.16):
//   default 头高 size-10 40(L28)、字号 body-3(L5)、title 横 padding
//        spacing-4 8(L50)
//   文字 text-2(L52),active primary-6(L53),disabled 无(v0 不做)
//   墨条 2px primary-6(L61/L62);头底线 1px neutral-3→gray-3(L59/L60)
$props {
    titles: Vec<String>,
    active: $bindable(i32),
}
</script>

<view>
  <view class="head">
    {#each titles as t, i}
      <view class="tab" onclick={move || active = i as i32}>
        <view class="tab-pad">
          <text class="tab-text" class:text-on={active == i as i32}>{t}</text>
        </view>
        <view class="ink" class:ink-on={active == i as i32} />
      </view>
    {/each}
  </view>
  <view class="baseline" />
</view>

<style>
/*ARCO_TOKENS*/

.head { direction: row; align-items: flex-end; gap: 20px; }

.tab { cursor: pointer; }
.tab-pad { height: 38px; padding: 0 8px; direction: row; align-items: center; }
.tab-text { font-size: var(--font-size-body-3); fg: var(--color-text-2); }
.text-on { fg: var(--primary-6); }

/* 墨条:占位恒在(透明),active 变 primary——切换不跳动 */
.ink { height: 2px; bg: var(--color-bg-2); }
.ink-on { bg: var(--primary-6); }

.baseline { height: 1px; bg: var(--gray-3); }
</style>
