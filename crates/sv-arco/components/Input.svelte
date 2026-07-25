<script>
// Arco Input(A2:单行文本框,双向 bind + 三状态 × 四尺寸 × disabled;
// 无前后缀/无清空钮/无字数统计——图标位 A3)。
//
// 组件级取值出处:assets/input-token.less(@arco-design/web-react 2.66.16):
//   底色 bg fill-2(L6)→ hover fill-3(L7)→ **聚焦白底 bg-2 + primary-6
//        描边**(L8/L15;shadow 光晕画不了,降级只描边)
//   error:bg danger-light-1 → hover light-2 → 聚焦白底 + danger-6 边
//        (L37-L40);warning 同构 warning 系(L45-L48)
//   文本 text-1(L21),placeholder text-3(L22),禁用 text-4(L23)
//   尺寸 高 = size-mini/small/default/large 24/28/32/36(L56-L59),
//        横 padding = spacing-4/6/6/7 8/12/12/16(L105-L108),
//        字号 mini 12 其余 14(L73-L76);radius-small 2px(L52)
//   聚焦描边 1px:几何 +1px/侧(与 A1「1px 边框未补偿」同口径,亚感知)
$props {
    value: $bindable(String),
    placeholder: String = String::new(),
    size: String = String::from("default"),   // mini | small | default | large
    status: String = String::from("default"), // default | error | warning
    disabled: bool = false,
}
</script>

<input class="inp sz-default"
       class:sz-mini={size == "mini"}
       class:sz-small={size == "small"}
       class:sz-large={size == "large"}
       class:st-error={!disabled && status == "error"}
       class:st-warning={!disabled && status == "warning"}
       bind:value={value} placeholder={placeholder} disabled={disabled} />

<style>
/*ARCO_TOKENS*/

/* 常态:灰底 → hover 提亮 → 聚焦白底 + primary 描边;禁用走 :disabled
   伪类(A2 Phase 2 清账的首个真组件验收:跟随 disabled={表达式} 的镜像
   信号重算,垫最后盖过 hover/focus) */
.inp { radius: var(--border-radius-small);
  bg: var(--color-fill-2); fg: var(--color-text-1);
  &:hover { bg: var(--color-fill-3); }
  &:focus { bg: var(--color-bg-2); border: 1px solid var(--primary-6); }
  &:disabled { bg: var(--color-fill-2); fg: var(--color-text-4); cursor: not-allowed; } }

.sz-mini { height: var(--size-mini); padding: 0 8px; font-size: var(--font-size-body-1); }
.sz-small { height: var(--size-small); padding: 0 12px; font-size: var(--font-size-body-3); }
.sz-default { height: var(--size-default); padding: 0 12px; font-size: var(--font-size-body-3); }
.sz-large { height: var(--size-large); padding: 0 16px; font-size: var(--font-size-body-3); }

.st-error { bg: var(--danger-1);
  &:hover { bg: var(--danger-2); }
  &:focus { bg: var(--color-bg-2); border: 1px solid var(--danger-6); } }
.st-warning { bg: var(--warning-1);
  &:hover { bg: var(--warning-2); }
  &:focus { bg: var(--color-bg-2); border: 1px solid var(--warning-6); } }

</style>
