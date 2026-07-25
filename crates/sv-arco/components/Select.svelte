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
  <!-- 真 <button> 选框与选项(键盘可开/可选,开即落焦;复核 #84 时改)。
       button 文本是单行 label,选中文案经插值 -->
  <button class="box" class:box-open={open} class:box-empty={selected < 0}
          onclick={move || open = !open}>
    {if selected >= 0 { options.get(selected as usize).cloned().unwrap_or_default() } else { placeholder.clone() }} ▾
  </button>
  <overlay open={open} anchor="below" gap="4" ondismiss={|| open = false}
           aria-label="选择器"
           style="padding:4 0; bg:#ffffff; border:1px solid #e5e6eb; radius:4; min-width: 160; box-shadow: 0 4px 10px rgba(0, 0, 0, 0.1)">
    {#each options as opt, i}
      <button class="opt" class:opt-on={selected == i as i32}
              onclick={move || { selected = i as i32; open = false; }}>{opt}</button>
    {/each}
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.box { height: var(--size-default); padding: 0 12px; min-width: 160px;
  font-size: var(--font-size-body-3);
  radius: var(--border-radius-small); bg: var(--color-fill-2); fg: var(--color-text-1);
  cursor: pointer;
  &:hover { bg: var(--color-fill-3); } }
.box-open { bg: var(--color-bg-2); border: 1px solid var(--primary-6); }
.box-empty { fg: var(--color-text-3); }

.opt { height: 36px; padding: 0 12px; font-size: var(--font-size-body-3);
  bg: var(--color-bg-2); fg: var(--color-text-1); cursor: pointer;
  &:hover { bg: var(--color-fill-2); }
  &:focus { bg: var(--color-fill-2); } }
.opt-on { fg: var(--primary-6); }
</style>
