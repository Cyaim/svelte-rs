# arco-pro 实机问题清单(2026-07-26 真机驱动实测)

> 方法:Win32 驱动真实鼠标/键盘 + 逐步截屏,在 2880×1694@1.5x 窗口上遍历
> 登录 → 五页面 → 全部弹层/表单交互 → 退出。截图存会话 scratchpad
> (shot-00..15)。**这份清单是「与 arco.design 对齐」轨道的输入**;
> 修一条勾一条,新发现追加。

## A. 框架级(sv-ui / sv-shell)

- [ ] **A1 🔴 焦点环三连**:① 焦点环是红橙色粗框(应 arco primary 系);
  ② 不分键盘/指针来源——鼠标点击后常驻(应 focus-visible 语义:仅键盘
  导航显示);③ 启动即自动聚焦首个 focusable(顶栏搜索框),点击空白
  不清焦。实测:每张截图都有一个红框挂在某控件上。
- [ ] **A2 🔴 指针命中错位一族**(待代码级定位,现象已复现两轮):
  ① Switch 命中区向上溢出盖住上一行(点 Radio 行坐标 y=932 与 Switch
  行 y=986 都切换了 Switch);② 受控单枚 Radio(if_block 重建形态)
  点击从未切换成功;③ InputNumber 的 +/- 点击无效(离屏 click_handler
  直调是过的——窗口指针路径问题);④ Select 点选选项不回流(选「推送」
  触发器仍显示旧值)。疑似同根:if_block/弹层容器的命中几何 vs 视觉几何。
- [ ] **A3 Menu 行命中区与视觉不一致**:x=67(logical,行文字内)点击
  未响应,x=47 命中;arco 整行可点。
- [ ] **A4 缺字形 tofu 一片**:Select/Dropdown 触发器箭头、Tree 展开三角
  等全部渲染为方框——图标字符走字体回退失败。修法:改用 sv-arco 的
  SVG 图标管线(icons 已有 down/…),别再用字符。
- [ ] **A5 ICU4X 噪音**:stderr 持续刷
  `ICU4X data error: No segmentation model for language: ja`。
- [ ] **A6 弹层视口避让缺失**:Popconfirm 面板被窗口右缘裁切(无翻转/
  收敛);Tooltip 紧贴边无 margin。arco 弹层有 viewport 约束 + 自动调位。
- [ ] **A7 Message 顶锚遮住顶栏**:全局提示压在 header 搜索框上——应从
  内容区顶部(或带 offset)起算;且无状态图标(arco Message 有)。
- [ ] **A8 Modal 无遮罩层**:背景不变暗、可视混乱;面板排版与 arco 不符
  (标题栏无分隔线、底部按钮未右对齐)。
- [ ] **A9 弹层阴影过弱**:Select 面板与下方白底日历几乎无界;box-shadow
  管线已在,弹层件的阴影 token 未吃到位。

## B. 组件样式/布局对齐(sv-arco ↔ arco.design)

- [ ] **B1 Card extra 未右对齐**:extra 紧贴标题(「内容数据(近 12 周)详情」
  连排);arco 是标题行两端布局。
- [ ] **B2 布局不满窗**:主布局 body 写死 min_height,窗口更高时底部大片
  空白;登录页画布同(900 写死,1129 窗高时右表单不居中于整窗)。
  应用侧改 flex 满窗;顺带需要内容区 overflow 滚动(窗口矮时目前直接裁)。
- [ ] **B3 Checkbox 与 Switch 同行重叠**:「到期短信提醒」勾选框被挤压
  几乎不可见。
- [ ] **B4 Input 值文本垂直偏上**(登录页两框、活动名称框都贴顶)。
- [ ] **B5 Popconfirm/Tooltip 无指向箭头**(arco 有小三角)。
- [ ] **B6 Input 无 password 形态**(arco Input.Password:遮罩 + 眼睛切换)
  ——组件缺口,归入补缺清单。

## C. 判定为系统侧(不计)

- 屏幕右缘中央的绿/红小胶囊浮标:登录页与所有页面同位置、窗口内容无关,
  判定为系统级悬浮件(截屏连带),非应用渲染。

## 组件缺口(对照 arco.design 全量,补缺轨道的第一层清单)

已有 32:Button/Tag/Badge/Divider/Alert/Typography/Link/Checkbox/Radio(+Group)/
Switch/Input/InputNumber/Card/GridRow/GridCol/List/Menu/Tabs/Progress/
Pagination/Steps/Skeleton/Tooltip/Dropdown/Select/Modal/Message/Popconfirm/
Table/Tree/DatePicker + icons。

arco.design 尚缺(按使用频度排):Form(表单容器/校验)、Drawer、Notification、
Breadcrumb、Empty、Spin、Result、Statistic、Timeline、Collapse、Avatar、
Rate、Slider、Upload、Transfer、Cascader、TreeSelect、TimePicker、
Calendar、Carousel、Descriptions、Image、InputTag、Mentions、PageHeader、
AutoComplete、BackTop、Affix、Anchor、ResizeBox、Trigger、Space/Layout
(布局原语可由 Style 直表达,低优)。
