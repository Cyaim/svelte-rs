<script>
$props {
    // 非 Copy 的 String prop —— 同时进 if 条件 / await future / key / each list
    // 与各分支/body。修复前每种都 E0382,本 crate 编不过即证明修复回退。
    label: String = String::new(),
}
let items = $state(vec![String::from("a")]);
</script>

<view>
  {#if label.is_empty()}
    <text>{label}</text>
  {:else if label.len() > 3}
    <text>{label}</text>
  {:else}
    <text>{label}</text>
  {/if}

  {#await load(label.clone())}
    <text>{label}</text>
  {:then _v}
    <text>{label}</text>
  {:catch _e}
    <text>{label}</text>
  {/await}

  {#key label.len()}
    <text>{label}</text>
  {/key}

  {#each make(label.clone()) as it}
    <text>{it}: {label}</text>
  {/each}

  <!-- 元素级:同一非 Copy 的 `label` 喂同级多个 move 闭包(每个 effect/
       bind_style_patch 都按值捕获)。修复前第二个起 E0382,故本段专测元素层。
       站点齐活:value / aria-label / style: / checked / @attach。 -->
  <input value={label} aria-label={label}
         style:width={(label.len() * 8) as f32}
         oninput={|_v: &str| { let _ = label.len(); }} />
  <checkbox checked={!label.is_empty()} aria-label={label} />
  <view aria-label={label}
        onclick={|| { let _ = label.len(); }}
        {@attach |doc: &sv_ui::Doc, id: sv_ui::ViewId| {
            let _keep = label.len();
            let _ = (doc, id);
        }}></view>

  <!-- onpointerdown/up 直设路径(无 :active,走 with_captured_plain):同级两个
       move 处理器各按值捕获非 Copy 的 label,修复前第二个 E0382。
       ondblclick/onwheel 同款存储型 move 处理器,一并钉住捕获份。 -->
  <view onpointerdown={|| { let _ = label.len(); }}
        onpointerup={|| { let _ = label.len(); }}
        ondblclick={|_x: f32, _y: f32| { let _ = label.len(); }}
        onwheel={|_dx: f32, _dy: f32| { let _ = label.len(); false }}></view>

  <!-- onpointerdown/up 与 :active 合成路径:合成闭包 `move || { __ac.set(true);
       __ud(); }` 里 __ud/__uu 各按值吞 label,与同块的 bind_style/aria 争所有权
       —— 借用安全靠外层捕获份,本段真编译即证。 -->
  <view class="p" aria-label={label}
        onpointerdown={|| { let _ = label.len(); }}
        onpointerup={|| { let _ = label.len(); }}></view>

  <!-- 孪生路径核对::hover 与 onpointerenter/leave 的合成(__ue/__ul)同构于
       :active + onpointerdown/up —— 两个 move handler 各吞非 Copy 的 label,
       同样需各自捕获份。本段真编译即证孪生路径也不 E0382。 -->
  <view class="h" aria-label={label}
        onpointerenter={|| { let _ = label.len(); }}
        onpointerleave={|| { let _ = label.len(); }}></view>

  <!-- 空体 {#each} 特判路径(早退分支不走 list_cl 内层捕获):语句级外层捕获份
       (每个块节点一份)是它不 E0382 的唯一防线,两个空体 each 共享 label 钉住它。 -->
  {#each make(label.clone()) as _e1}{/each}
  {#each make(label.clone()) as _e2}{/each}
</view>

<style>
  .p:active { opacity: 0.5; }
  .h:hover { opacity: 0.5; }
</style>
