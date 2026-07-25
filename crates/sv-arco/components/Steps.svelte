<script>
// Arco Steps(A4:horizontal circle 形态;无 description/无 dot·arrow 形态/
// 无 error 态)。`current` 0 基:i<current 已完成,i==current 进行中,其余等待。
//
// 组件级取值出处:assets/steps-token.less(@arco-design/web-react 2.66.16):
//   圈 default 28(size-7,L4)正圆(L23),号码 16(L9)
//   wait:bg fill-2 号码 text-2 标题 text-2(L33-L37)
//   process:bg primary-6 白号 标题 text-1 + 500(L40-L45,单字重降级)
//   finish:bg primary-light-1(--primary-1)号码 primary-6(L48-L50)
//   连线 border-1 1px(L20):完成段 primary-6 / 未达段 neutral-3→gray-3
//        (L36/L43);圈-题距 12(L21),题字 title-1 16(L10)
$props {
    titles: Vec<String>,
    current: i32,
}
let count = titles.len() as i32;
</script>

<view class="steps">
  {#each titles as t, i}
    <view class="step">
      <view class="circle"
            class:c-process={i as i32 == current}
            class:c-finish={(i as i32) < current}>
        <text class="num"
              class:n-process={i as i32 == current}
              class:n-finish={(i as i32) < current}>{format!("{}", i + 1)}</text>
      </view>
      <text class="title" class:t-on={(i as i32) <= current}>{t}</text>
      {#if (i as i32) < count - 1}
        <view class="tail" class:tail-done={(i as i32) < current} />
      {/if}
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.steps { direction: row; align-items: center; gap: 12px; }
.step { direction: row; align-items: center; gap: 12px; }

.circle { width: 28px; height: 28px; radius: 14px; bg: var(--color-fill-2);
  align-items: center; justify-content: center; }
.c-process { bg: var(--primary-6); }
.c-finish { bg: var(--primary-1); }

.num { font-size: 16px; fg: var(--color-text-2); }
.n-process { fg: var(--color-white); }
.n-finish { fg: var(--primary-6); }

.title { font-size: var(--font-size-title-1); fg: var(--color-text-2); }
.t-on { fg: var(--color-text-1); }

.tail { width: 32px; height: 1px; bg: var(--gray-3); }
.tail-done { bg: var(--primary-6); }
</style>
