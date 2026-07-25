<script>
// Arco Dropdown(A5:点击触发下拉菜单;无 hover 触发/无嵌套子菜单/无图标)。
//
// 组件级取值出处:assets/dropdown-token.less(@arco-design/web-react 2.66.16):
//   弹层 bg-popup(亮主题 = bg-2 白)、border fill-3、radius-medium 4、
//        纵 padding 4(spacing-2);阴影 shadow2 无(全局降级)
//   选项 高 36(size-9)、横 padding 12(spacing-6)、body-3;hover bg
//        fill-2;文本 text-1(选中 500 字重 → 单字重降级不做)
//   触发钮 = arco secondary 钮外观(fill-2 → hover fill-3)
$props {
    label: String,
    options: Vec<String>,
    on_select: std::rc::Rc<dyn Fn(i32)>,
}
let open = $state(false);
</script>

<view>
  <!-- 真 <button>:键盘可开;选项也是 button → 弹层开自动落焦第一项 +
       Tab/方向键可走(框架 #49 行为,要求 focusable。复核 #84 时改) -->
  <button class="trigger" onclick={move || open = !open}>{label} ▾</button>
  <overlay open={open} anchor="below" gap="4" ondismiss={|| open = false}
           aria-label={label}
           style="padding:4 0; bg:#ffffff; border:1px solid #e5e6eb; radius:4; min-width: 120; box-shadow: 0 4px 10px rgba(0, 0, 0, 0.1)">
    {#each options as opt, i}
      <button class="opt" onclick={move || { on_select(i as i32); open = false; }}>{opt}</button>
    {/each}
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.trigger { height: var(--size-default); padding: 0 16px; font-size: var(--font-size-body-3);
  radius: var(--border-radius-small); bg: var(--color-fill-2); fg: var(--color-text-2);
  cursor: pointer;
  &:hover { bg: var(--color-fill-3); }
  &:active { bg: var(--color-fill-4); } }

.opt { height: 36px; padding: 0 12px; font-size: var(--font-size-body-3);
  bg: var(--color-bg-2); fg: var(--color-text-1); cursor: pointer;
  &:hover { bg: var(--color-fill-2); }
  &:focus { bg: var(--color-fill-2); } }
</style>
