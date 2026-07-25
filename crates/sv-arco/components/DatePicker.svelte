<script>
// Arco DatePicker(A6 降级版:**内联月面板**——月导航 + 星期头 + 日格,
// 点日经 on_pick(y, m, d) 报出;无输入框触发弹出/无范围选择/无时间/
// 无今天高亮。历法为纯算术(蔡勒公civil 星期),无系统时钟依赖)。
//
// 组件级取值出处:assets/datepicker-token.less(@arco-design/web-react
// 2.66.16):日格圆 24 高(cell-circle-height)配 32 宽格位(time-cell-width
// 同宽度阶),纵 padding 4;在月内文字 text-1、月外空位不渲染(500 字重
// 降级);选中 = primary-6 底白字(上游 selected 惯例);hover fill-2;
// 头部导航 = text-2 箭头钮,月题 title-1 16
$props {
    year: i32 = 2026,
    month: i32 = 1, // 1..=12
    on_pick: std::rc::Rc<dyn Fn(i32, i32, i32)>,
}
let y = $state(year);
let m = $state(month.clamp(1, 12));
let sel = $state((0i32, 0i32, 0i32)); // 选中 (y, m, d);d=0 未选

// 纯算术历法:m 月天数与首日星期(0=周一)。y/m 是响应式,派生随导航重算
let cells = $derived({
    let (yy, mm) = (y, m);
    let leap = (yy % 4 == 0 && yy % 100 != 0) || yy % 400 == 0;
    let days = match mm {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if leap { 29 } else { 28 },
    };
    // 蔡勒:1..=12 月,把 1/2 月折到上一年 13/14 月
    let (zy, zm) = if mm <= 2 { (yy - 1, mm + 12) } else { (yy, mm) };
    let (k, j) = (zy % 100, zy / 100);
    let h = (1 + (13 * (zm + 1)) / 5 + k + k / 4 + j / 4 + 5 * j) % 7; // 0=周六
    let first_weekday = ((h + 5) % 7) as i32; // 0=周一
    let mut v: Vec<i32> = vec![0; first_weekday as usize];
    v.extend(1..=days);
    while v.len() % 7 != 0 { v.push(0); }
    v
});
</script>

<view class="panel">
  <view class="nav">
    <button class="navbtn" aria-label="上一月"
            onclick={move || if m == 1 { m = 12; y = y - 1; } else { m = m - 1 }}>‹</button>
    <text class="navtitle">{format!("{} 年 {} 月", y, m)}</text>
    <button class="navbtn" aria-label="下一月"
            onclick={move || if m == 12 { m = 1; y = y + 1; } else { m = m + 1 }}>›</button>
  </view>
  <view class="week">
    {#each vec!["一","二","三","四","五","六","日"] as w, _wi}
      <view class="cell"><text class="wtext">{w}</text></view>
    {/each}
  </view>
  <view class="grid">
    {#each cells as d, _di}
      {#if d > 0}
        <view class="cell day" class:day-on={sel == (y, m, d)}
              onclick={move || { sel = (y, m, d); on_pick(y, m, d); }}>
          <text class="dtext" class:dtext-on={sel == (y, m, d)}>{format!("{d}")}</text>
        </view>
      {:else}
        <view class="cell" />
      {/if}
    {/each}
  </view>
</view>

<style>
/*ARCO_TOKENS*/

.panel { bg: var(--color-bg-2); border: 1px solid var(--gray-3);
  radius: var(--border-radius-medium); padding: 8px; gap: 4px; }

.nav { direction: row; align-items: center; justify-content: space-between; }
.navbtn { width: 24px; height: 24px; radius: var(--border-radius-small);
  bg: var(--color-bg-2); fg: var(--color-text-2); cursor: pointer;
  font-size: var(--font-size-body-3);
  &:hover { bg: var(--color-fill-2); } }
.navtitle { font-size: var(--font-size-title-1); fg: var(--color-text-1); }

.week { direction: row; }
.grid { direction: row; flex-wrap: wrap; width: 224px; }

/* 7 × 32 = 224 网格;日圆 24 高居中 */
.cell { width: 32px; height: 28px; align-items: center; justify-content: center; }
.wtext { font-size: var(--font-size-body-1); fg: var(--color-text-3); }
.day { radius: 12px; cursor: pointer;
  &:hover { bg: var(--color-fill-2); } }
.day-on { bg: var(--primary-6); }
.dtext { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.dtext-on { fg: var(--color-white); }
</style>
