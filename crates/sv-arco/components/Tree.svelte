<script>
// Arco Tree(A6 降级版:**两级**树——组可展开/收起,叶可选中;无任意深度
// 递归(组件不能自引用)/无勾选/无拖拽/无连接线。展开态是 u64 位掩码,
// **组数上限 64**,超出的组恒展开,降级注明)。
//
// 组件级取值出处:assets/tree-token.less(@arco-design/web-react 2.66.16):
//   节点行 hover bg fill-2(L8),选中(active)文字 primary-6(L5),
//   选中底 primary-light-1(L9 highlight)、radius-small(L18)
//   switcher 箭头字形 ▶/▼(无图标降级;U+25B6/25BC 是 CJK 字体必含档,
//   小三角 U+25B8/25BE 在 Windows 字体链缺字形画 tofu——实机清单 A4),
//   color text-2(L16),距题 10
//        (L20 spacing-5);叶缩进 = switcher 位宽 24
//   题字 body-3 text-1(L3),行高 32(上游 line-height 布局取视觉常量)
$props {
    groups: Vec<(String, Vec<String>)>,
    on_select: std::rc::Rc<dyn Fn(i32, i32)>, // (组下标, 叶下标)
}
let expanded = $state(u64::MAX); // 全展开起步
let picked = $state((-1i32, -1i32));
</script>

<view class="tree">
  {#each groups as g, gi}
    <view class="grp">
      <view class="node" onclick={move || expanded = expanded ^ (1u64 << (gi as u32 & 63))}>
        <text class="switcher">{if (expanded >> (gi as u32 & 63)) & 1 == 1 { "▼" } else { "▶" }}</text>
        <text class="title">{g.0.clone()}</text>
      </view>
      {#if (expanded >> (gi as u32 & 63)) & 1 == 1}
        <view class="kids">
          {#each g.1.clone() as leaf, li}
            <view class="node leaf" class:on={picked == (gi as i32, li as i32)}
                  onclick={move || { picked = (gi as i32, li as i32); on_select(gi as i32, li as i32); }}>
              <text class="title" class:title-on={picked == (gi as i32, li as i32)}>{leaf}</text>
            </view>
          {/each}
        </view>
      {/if}
    </view>
  {/each}
</view>

<style>
/*ARCO_TOKENS*/

.tree { gap: 2px; }
.grp { gap: 2px; }

.node { height: 32px; padding: 0 8px; direction: row; align-items: center;
  gap: 10px; radius: var(--border-radius-small); cursor: pointer;
  &:hover { bg: var(--color-fill-2); } }
.on { bg: var(--primary-1); }

.switcher { font-size: 12px; fg: var(--color-text-2); }
.title { font-size: var(--font-size-body-3); fg: var(--color-text-1); }
.title-on { fg: var(--primary-6); }

/* 叶层缩进 = switcher 位宽 */
.kids { padding: 0 0 0 24px; gap: 2px; }
.leaf { }
</style>
