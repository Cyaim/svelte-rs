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
    <view class="head">
      <view class="head-pad" />
      <text class="head-text">{title}</text>
      <!-- ✕(A3 图标回填):点击关闭;左侧等宽垫片保标题光学居中 -->
      <view class="x" aria-label="关闭" onclick={|| open = false}
            {@attach |d: &sv_ui::Doc, id: sv_ui::ViewId| {
                crate::icons::mount_icon(d, id, crate::icons::close(), 14.0);
            }} />
    </view>
    <view class="line" />
    <view class="content">
      {@render children()}
    </view>
    <view class="line" />
    <view class="foot">
      <!-- 真 <button>:Tab 可达 + Enter/Space 激活(模态焦点陷阱要有可聚焦项,
           复核 #84 时发现 view 版键盘用户只能 Esc) -->
      <button class="btn btn-cancel" onclick={|| open = false}>{cancel_text}</button>
      <button class="btn btn-ok" onclick={move || { on_ok(); open = false; }}>{ok_text}</button>
    </view>
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.head { height: 48px; padding: 0 20px; direction: row;
  align-items: center; justify-content: space-between; }
.head-pad { width: 22px; }
.head-text { font-size: var(--font-size-title-1); fg: var(--color-text-1); }
.x { padding: 4px; radius: var(--border-radius-small); fg: var(--color-text-2);
  cursor: pointer;
  &:hover { bg: var(--color-fill-2); } }
.line { height: 1px; bg: var(--gray-3); }

.content { padding: 24px 20px; }

.foot { padding: 16px 20px; direction: row; justify-content: flex-end; gap: 12px; }
.btn { height: var(--size-default); padding: 0 16px; font-size: var(--font-size-body-3);
  radius: var(--border-radius-small); cursor: pointer; }
.btn-cancel { bg: var(--color-fill-2); fg: var(--color-text-2);
  &:hover { bg: var(--color-fill-3); }
  &:active { bg: var(--color-fill-4); } }
.btn-ok { bg: var(--primary-6); fg: var(--color-white);
  &:hover { bg: var(--primary-5); }
  &:active { bg: var(--primary-7); } }
</style>
