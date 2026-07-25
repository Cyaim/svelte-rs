<script>
// Arco InputNumber(A2:button 形态 [−][输入框][+],i32 步进 + 手输解析;
// 无 embed 悬浮步进/无精度小数——v0 整数)。
//
// 组件级取值出处:assets/inputnumber-token.less(@arco-design/web-react
// 2.66.16):步进钮宽 = 同尺寸高(default 32,L8),钮底 fill-2 → hover
// fill-3 → active fill-4(L14-L16),钮文 text-2(L11)禁用 text-4(L12);
// radius-small(L3);**非法输入文本转 danger-6**(L21 illegal_value)。
// 输入框本体沿用 input-token 口径(高 32 / padding 12 / body-3)。
//
// 同步策略(防回显循环):文本是本组件的真源(bind:value);手输经 oninput
// 解析成功才写 `value`(钳 min..=max),**不回写文本**(光标不跳);
// 步进钮同时写 value 与文本(此时无输入焦点争用)。非法文案 = 解析失败,
// 红字提示,value 保持上一个合法值
$props {
    value: $bindable(i32),
    step: i32 = 1,
    min: i32 = i32::MIN,
    max: i32 = i32::MAX,
    disabled: bool = false,
}
let text = $state(format!("{}", value));
let illegal = $state(false);
</script>

<view class="wrap">
  <button class="stepbtn" class:btn-off={disabled} aria-label="减少"
          disabled={disabled}
          onclick={move || if !disabled {
              value = (value - step).clamp(min, max);
              text = format!("{}", value);
              illegal = false;
          }}>−</button>
  <input class="num" class:num-ill={illegal} class:num-off={disabled}
         bind:value={text} disabled={disabled}
         oninput={move |v: &str| {
             match v.trim().parse::<i32>() {
                 Ok(n) => { value = n.clamp(min, max); illegal = false; }
                 Err(_) => illegal = true,
             }
         }} />
  <button class="stepbtn" class:btn-off={disabled} aria-label="增加"
          disabled={disabled}
          onclick={move || if !disabled {
              value = (value + step).clamp(min, max);
              text = format!("{}", value);
              illegal = false;
          }}>+</button>
</view>

<style>
/*ARCO_TOKENS*/

.wrap { direction: row; align-items: center; }

/* 步进钮:32 见方(= default 高),灰阶三态 */
.stepbtn { width: var(--size-default); height: var(--size-default);
  radius: var(--border-radius-small);
  bg: var(--color-fill-2); fg: var(--color-text-2); cursor: pointer;
  align-items: center; justify-content: center;
  &:hover { bg: var(--color-fill-3); }
  &:active { bg: var(--color-fill-4); } }
.btn-off { bg: var(--color-fill-2); fg: var(--color-text-4); cursor: not-allowed; }

.num { height: var(--size-default); padding: 0 12px; width: 96px;
  font-size: var(--font-size-body-3); radius: var(--border-radius-small);
  bg: var(--color-fill-2); fg: var(--color-text-1);
  &:hover { bg: var(--color-fill-3); }
  &:focus { bg: var(--color-bg-2); border: 1px solid var(--primary-6); } }
.num-ill { fg: var(--danger-6); }
.num-off { fg: var(--color-text-4); cursor: not-allowed; }
</style>
