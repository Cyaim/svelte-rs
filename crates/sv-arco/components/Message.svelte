<script>
// Arco Message(A5:全局提示气泡的**视觉件**——定时消失的编排在
// `sv_arco::show_message`(await_block 计时,主线程回落信号);无关闭钮/
// 无图标。**锚点降级**:overlay 无窗口顶部锚,居中显示,已记 open-issues)。
//
// 组件级取值出处:assets/message-token.less(@arco-design/web-react 2.66.16):
//   padding 10/16(L3-L6 spacing-5/7),radius-small(L8),体字 body-3(L10)
//   1px 边框(L13)+ 状态底色:上游 message 白底黑字带图标;无图标降级
//   取 Alert 的状态浅底口径(状态-1 底 + text-1 字,视觉可辨状态)
$props {
    open: $bindable(bool),
    text: String,
    status: String = String::from("info"), // info | success | warning | error
}
</script>

<view>
  <overlay open={open} anchor="center" ondismiss={|| open = false}
           aria-label="全局提示"
           style="radius:2">
    <view class="msg st-info"
          class:st-success={status == "success"}
          class:st-warning={status == "warning"}
          class:st-error={status == "error"}>
      <text class="msg-text">{text}</text>
    </view>
  </overlay>
</view>

<style>
/*ARCO_TOKENS*/

.msg { padding: 10px 16px; radius: var(--border-radius-small);
  bg: var(--color-bg-2); border: 1px solid var(--gray-3);
  box-shadow: 0 4px 10px rgba(0, 0, 0, 0.1); }
.st-info { bg: var(--primary-1); border: 1px solid var(--primary-3); }
.st-success { bg: var(--success-1); border: 1px solid var(--success-3); }
.st-warning { bg: var(--warning-1); border: 1px solid var(--warning-3); }
.st-error { bg: var(--danger-1); border: 1px solid var(--danger-3); }

.msg-text { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
</style>
