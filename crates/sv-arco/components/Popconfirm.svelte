<script>
// Arco Popconfirm(A5:点击触发确认气泡,OK/Cancel;无图标/无四向位置)。
//
// 组件级取值出处:assets/popconfirm-token.less(@arco-design/web-react
// 2.66.16):气泡 padding 16 全向(L4/L5 spacing-7),题字 body-3(L12)
// text-1(L13),题-钮距 16(L6),钮间距 8(L11 spacing-4);钮取 arco
// mini 尺寸(24 高)secondary/primary 外观
$props {
    label: String,          // 触发钮文案
    title: String,          // 气泡确认文案
    on_ok: std::rc::Rc<dyn Fn()>,
}
let open = $state(false);
</script>

<view>
  <view class="trigger" onclick={move || open = !open}>
    <text class="trigger-text">{label}</text>
  </view>
  <overlay open={open} anchor="below" gap="4" ondismiss={|| open = false}
           aria-label={title}
           style="padding:16; gap:16; bg:#ffffff; border:1px solid #e5e6eb; radius:4">
    <text class="title">{title}</text>
    <view class="btns">
      <view class="btn btn-cancel" onclick={|| open = false}>
        <text class="btn-cancel-text">取消</text>
      </view>
      <view class="btn btn-ok" onclick={move || { on_ok(); open = false; }}>
        <text class="btn-ok-text">确定</text>
      </view>
    </view>
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.trigger { height: var(--size-default); padding: 0 16px;
  radius: var(--border-radius-small); bg: var(--color-fill-2);
  direction: row; align-items: center; cursor: pointer;
  &:hover { bg: var(--color-fill-3); } }
.trigger-text { font-size: var(--font-size-body-3); fg: var(--color-text-2); }

.title { font-size: var(--font-size-body-3); fg: var(--color-text-1); }

.btns { direction: row; justify-content: flex-end; gap: 8px; }
.btn { height: var(--size-mini); padding: 0 12px;
  radius: var(--border-radius-small); cursor: pointer;
  direction: row; align-items: center; }
.btn-cancel { bg: var(--color-fill-2);
  &:hover { bg: var(--color-fill-3); } }
.btn-cancel-text { font-size: var(--font-size-body-1); fg: var(--color-text-2); }
.btn-ok { bg: var(--primary-6);
  &:hover { bg: var(--primary-5); } }
.btn-ok-text { font-size: var(--font-size-body-1); fg: var(--color-white); }
</style>
