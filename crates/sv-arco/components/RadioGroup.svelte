<script>
// Arco Radio.Group(A2:横排选项组,互斥内置——`selected` 双向绑定选中下标)。
// 圈的画法与 Radio.svelte 同一份令牌(见彼处出处注释);组间距 =
// radio-group-margin-right = spacing-8 20px(radio-token.less L27)。
// 选项文案经 {#each},选中态 = 下标比对(keyed 无必要:选项表整体替换即可)
$props {
    options: Vec<String>,
    selected: $bindable(i32),
    disabled: bool = false,
}
</script>

<view class="group">
  {#each options as opt, i}
    <view class="row" class:row-off={disabled}
          onclick={move || if !disabled { selected = i as i32 }}>
      <view class="ring" class:on={selected == i as i32} class:ring-off={disabled}
            class:on-off={selected == i as i32 && disabled} aria-label={opt}>
        {#if selected == i as i32}
          <view class="dot" class:dot-off={disabled} />
        {/if}
      </view>
      <text class="lab" class:lab-off={disabled}>{opt}</text>
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.group { direction: row; align-items: center; gap: 20px; }

.row { direction: row; align-items: center; gap: 8px; cursor: pointer; }
.row-off { cursor: not-allowed; }

.ring { width: 14px; height: 14px; radius: 7px;
  bg: var(--color-bg-2); border: 2px solid var(--gray-3);
  align-items: center; justify-content: center; }
.on { bg: var(--primary-6); border: 2px solid var(--primary-6); }
.ring-off { bg: var(--color-fill-2); }
.on-off { bg: var(--primary-3); border: 2px solid var(--primary-3); }

.dot { width: 6px; height: 6px; radius: 3px; bg: var(--color-white); }
.dot-off { bg: var(--color-fill-2); }

.lab { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.lab-off { fg: var(--color-text-4); }
</style>
