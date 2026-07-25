<script>
// Arco Select(A5:单选下拉;无搜索/无多选/无清空)。
//
// 组件级取值出处:assets/select-token.less(@arco-design/web-react 2.66.16):
//   选框 高 size-default 32、横 padding spacing-6 12、body-3、radius-small;
//        bg 同 Input(fill-2 → hover fill-3;弹开时白底 primary 描边,
//        与 Input 聚焦同构)
//   弹层/选项:同 dropdown 口径(popup 白底 fill-3 边 radius-medium,
//        选项 36 高 hover fill-2);选中项文字 primary-6(500 字重降级)
$props {
    options: Vec<String>,
    selected: $bindable(i32), // -1 = 未选(显示 placeholder)
    placeholder: String = String::from("请选择"),
}
let open = $state(false);
</script>

<view>
  <view class="box" class:box-open={open} onclick={move || open = !open}>
    <text class="box-text" class:box-empty={selected < 0}>
      {if selected >= 0 { options.get(selected as usize).cloned().unwrap_or_default() } else { placeholder.clone() }} ▾
    </text>
  </view>
  <overlay open={open} anchor="below" gap="4" ondismiss={|| open = false}
           aria-label="选择器"
           style="padding:4 0; bg:#ffffff; border:1px solid #e5e6eb; radius:4; min-width: 160">
    {#each options as opt, i}
      <view class="opt" onclick={move || { selected = i as i32; open = false; }}>
        <text class="opt-text" class:opt-on={selected == i as i32}>{opt}</text>
      </view>
    {/each}
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.box { height: var(--size-default); padding: 0 12px; min-width: 160px;
  radius: var(--border-radius-small); bg: var(--color-fill-2);
  direction: row; align-items: center; cursor: pointer;
  &:hover { bg: var(--color-fill-3); } }
.box-open { bg: var(--color-bg-2); border: 1px solid var(--primary-6); }
.box-text { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.box-empty { fg: var(--color-text-3); }

.opt { height: 36px; padding: 0 12px; direction: row; align-items: center;
  cursor: pointer;
  &:hover { bg: var(--color-fill-2); } }
.opt-text { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.opt-on { fg: var(--primary-6); }
</style>
