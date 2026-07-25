<script>
// Arco Modal(A5:居中模态,标题 + 内容插槽 + 取消/确定;焦点陷阱/Esc/
// 点外关闭由 overlay 原语代付。无关闭 ✕ 图标/无 simple 形态/无阴影)。
//
// 组件级取值出处:assets/modal-token.less(@arco-design/web-react 2.66.16):
//   宽 520(L21 default-size-width → min-width 480 降级适配小窗),
//   横 padding spacing-8 20(L18),头高 size-12 48(L19),
//   头字 title-1 16 + 500(L10/L11,单字重降级)text-1(L8),
//   内容 纵 padding spacing-9 24(L20)body-3 text-1(L9/L12),
//   脚 纵 padding spacing-7 16(L21)右对齐(L15),钮距 spacing-6 12(L4)
//   头底/脚顶分隔线 neutral-3→gray-3(L5;border-width none 的 simple 除外)
$props {
    open: $bindable(bool),
    title: String,
    ok_text: String = String::from("确定"),
    cancel_text: String = String::from("取消"),
    on_ok: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(|| {}),
    children: sv_ui::Snippet,
}
</script>

<view>
  <overlay open={open} anchor="center" modal ondismiss={|| open = false}
           aria-label={title}
           style="bg:#ffffff; radius:4; min-width: 480">
    <view class="head"><text class="head-text">{title}</text></view>
    <view class="line" />
    <view class="content">
      {@render children()}
    </view>
    <view class="line" />
    <view class="foot">
      <view class="btn btn-cancel" onclick={|| open = false}>
        <text class="btn-cancel-text">{cancel_text}</text>
      </view>
      <view class="btn btn-ok" onclick={move || { on_ok(); open = false; }}>
        <text class="btn-ok-text">{ok_text}</text>
      </view>
    </view>
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.head { height: 48px; padding: 0 20px; align-items: center; justify-content: center; }
.head-text { font-size: var(--font-size-title-1); fg: var(--color-text-1); }
.line { height: 1px; bg: var(--gray-3); }

.content { padding: 24px 20px; }

.foot { padding: 16px 20px; direction: row; justify-content: flex-end; gap: 12px; }
.btn { height: var(--size-default); padding: 0 16px;
  radius: var(--border-radius-small); cursor: pointer;
  direction: row; align-items: center; }
.btn-cancel { bg: var(--color-fill-2);
  &:hover { bg: var(--color-fill-3); }
  &:active { bg: var(--color-fill-4); } }
.btn-cancel-text { font-size: var(--font-size-body-3); fg: var(--color-text-2); }
.btn-ok { bg: var(--primary-6);
  &:hover { bg: var(--primary-5); }
  &:active { bg: var(--primary-7); } }
.btn-ok-text { font-size: var(--font-size-body-3); fg: var(--color-white); }
</style>
