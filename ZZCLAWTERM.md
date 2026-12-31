# ZzClawTerm 的 GPUI Kit 补丁队列

`jackfahdinfork/gpui-kit` 的 `main` 跟踪 `longbridge/gpui-kit`，`zzclawterm` 保存产品补丁。首次建队列时没有旧产品分支。

- 上游：`75fa82633b75e4daf4e931979d81c8b4953c0ebc`，Kit 1.1.0。与参考起点相比多 81 个提交。
- 参考：NyaTerm v2.1.7 使用的 `nyakang/gpui-kit`，`ac69073c389c36ab5d86dd6e1125f2d70dc49832..8182b6dc545d200e68d59df420492fd64d47946e`。
- 34 条参考提交中，采用 12 条，适配 16 条。6 条仅更新中间 GPUI 版本的提交已被最终固定版本覆盖，跳过 `99d63d3c`、`60ffda74`、`b658a617`、`c010deac`、`15f2b14a`、`493fbcd3`。保留原仓的开发规范和文档。19 个功能、构建和测试提交按关注点拆分，正文标注对应的参考 SHA。

## 依赖与调用约定

先发布 `jackfahdinfork/xim-rs` 的 `b2eebcf9a7615570f14a7152ad755e8a6eb020a1`，再发布 `jackfahdinfork/gpui` 的 `6b8fd6c8729a8f56e4df5c3adaf056225e347d42`，最后发布本队列。应用中直接依赖的 GPUI 和 Kit 内部的 GPUI 必须使用同一 URL 和完整 revision；应用的 gpui-base、gpui-kit、gpui-kit-assets 也应同时固定到同一个 Kit 提交。

| 范围 | 维护要点 |
| --- | --- |
| 运行时 | 默认特性沿用 gpui-pre 的名称。六个包固定到组织 GPUI，Bun 脚本检查版本、仓库和 revision。可选 Fast 固定 0.1.22，0.1.23 和 0.1.24 的 links 与独立 GPUI 冲突。两个后端均仅有行和像素滚动事件，移除了只适用于新版 Fast 的按页分支及两项专属用例。升级时先复查 links、字体标签、滚轮和 Windows 清单。 |
| 宏 | 保留 1.1.0 的 Kit 派生宏转发。独立 GPUI 的异步测试使用自身的会话执行器；只依赖 Kit 的测试在 crate 根声明 `extern crate gpui_kit as gpui;`，见 tests/fixtures/kit-only。Fast 继续使用快照测试宏。 |
| 菜单与滚动 | 按视口命中显示悬停滚动条。菜单外观可继承，长菜单按当前窗口限高并保持行高，列表可选右键捕获；保留首尾与前缀导航、默认 1 像素分隔线和窗口菜单。分段标签仅补自然宽度测试。 |
| 浮层与辅助功能 | 通知位于内容浮层上方。原生子窗口按模态、区域、被动三种策略分发输入；退场动画不延长逻辑生命周期。数字控件将焦点交给编辑器，两后端分别处理从 1 开始的序号到 AccessKit 下标的转换。 |
| 编辑器与 Markdown | 原子编辑保留前后选区，可订阅视口变化，临时只读可选保留历史。代码块装饰复用正文布局；源码追踪默认关闭，仅暴露已提交解析结果。保留 1.1.0 的测量配置、解析器身份、链接定义和脚注整篇重解析。 |
| 性能监视器 | `b857e474` 为 `gpui-fps` 增加 `fps_panel` 嵌入式模式。它将 FPS 内容作为普通 in-flow 元素渲染，填充宿主面板并保留宿主背景，避免右侧面板继续显示绝对定位的黑色 HUD。已在 `gpui-fps` crate 通过 37 项单元测试，并完成 ZzClawTerm 应用锁定构建。 |

## 嵌入式帧率面板的字体

原面板在主题配色之外仍强制使用浮动 HUD 的等宽字体和固定字号。
现在 `fps_panel` 继承宿主字体、回退字体、字号和行高，主读数按窗口 rem
缩放。空间不足时按指标换行，由宿主提供滚动；浮动 HUD 保留独立的等宽样式。

Linux x86_64：`cargo test --locked -p gpui-fps --lib` 通过 37 项，
`cargo clippy --locked --no-deps -p gpui-fps --lib --tests`、
`cargo check --locked -p gpui-fps --no-default-features --features gpui-fast`
和 `cargo fmt -p gpui-fps -- --check` 通过。Xvfb 中用应用侧栏样式检查了
12、16、24px 界面字号，覆盖深浅色主题、窄栏换行、滚动、收起和读数切换。

## 嵌入式帧率面板的点击行为

侧栏曾复用浮动 HUD 的左键折叠操作，点击任意读数都会只剩一行 FPS。
现在仅浮动 HUD 响应左键折叠，侧栏始终展开，右键仍可切换 MAX 和实际帧率。
同一窗口在两种模式间切换时，侧栏不读取或改写浮窗的折叠偏好。

Linux x86_64：新增的 GPUI 点击测试在修复前复现问题，修复后
`xvfb-run -a cargo test --locked -p gpui-fps --lib` 全部 38 项通过。
Clippy、rustfmt 和 `gpui-fast` 编译检查通过。在 Xvfb 窗口以应用侧栏布局
验证了左键点击后保留完整读数、右键来回切换帧率。

## 原生子窗口上方的多级菜单

嵌入式浏览器打开菜单时，独立延迟绘制的子菜单也需要处于原生窗口上方。
在 `8695d1a0` 之后追加区域浮层开关，默认关闭。根菜单和子菜单的命中区域
使用同一策略；异步重建、先建子菜单再配置根菜单以及运行时切换均沿用此策略，
保留菜单实体和焦点。Fast 后端继续使用普通 GPUI 元素。GPUI 仍固定在 `6b8fd6c8`。

Linux x86_64：Xvfb 下 `gpui-component` 1259 项、`gpui-fps` 38 项库测试通过，
含多级键盘导航、焦点返回、重建和帧率面板的点击行为。组件的 Fast 编译、
Clippy（lib、tests、no-deps）及 rustfmt 检查通过，仍有既有弃用提示。
Windows 原生 WebView2 的实际遮挡和输入分发需在桌面环境复核。

## 1.1.0 运行时补丁

在 `decb33ab` 上仅将 6 个独立 GPUI 包统一固定到 `6b8fd6c8`，更新同一来源的
锁文件条目，保持 Kit 的版本、组件和 Base 层不变。窗口恢复、输入法隔离、
原生对话框及滚轮处理来自该运行时。应用负责为敏感输入框标记焦点。

Linux x86_64：`bun script/check-gpui-pin.ts` 和
`cargo check --locked -p gpui-kit -p gpui-component -p gpui-fps` 通过。
Xvfb 下的 Base、Component、Kit 库、integration 及 ui 测试合计 4154 项通过、
3 项默认忽略。已有的弃用 API 与清单依赖提示仍存在。

## 验证

Linux x86_64，构建和测试使用 Rust 1.100.1，Clippy、rustfmt 及交叉检查使用 stable 1.100.0。发布前仅在命令级映射本地 Git 对象；清单与锁文件使用组织地址。发布后可直接运行：

```sh
bun script/check-gpui-pin.ts
cargo build --locked -p gpui-kit -p gpui-component -p gpui-base -p gpui-kit-assets
cargo check --locked -p gpui-kit --no-default-features --features gpui-fast,component,assets,x11
xvfb-run -a cargo test --locked --no-fail-fast -p gpui-base -p gpui-component -p gpui-kit --lib --test integration --test ui --features gpui-kit/test-support -- --test-threads=6
cargo test --manifest-path tests/fixtures/kit-only/Cargo.toml --lib
cargo test --manifest-path tests/fixtures/kit-only/Cargo.toml --lib --no-default-features --features fast
cargo clippy --locked -p gpui-base -p gpui-component -p gpui-kit --lib --tests --features gpui-kit/test-support --no-deps
cargo check --locked -p gpui-kit --features test-support --target x86_64-pc-windows-gnu --test native_popup_menu
cargo check --locked -p gpui-kit --features test-support --target x86_64-apple-darwin --lib
```

- 默认后端通过 4154 项（Base 2338、Component 单测 1258 与集成 52、Kit 集成 505 与 UI 1），上游默认忽略 3 项性能测试。纯 Kit 示例两种后端各通过 3 项，覆盖同步和异步调度。Fast 未跑全套组件测试。
- 版本校验通过，故意改动单个 revision 的反例被拒绝。Clippy 通过，仍有上游弃用警告。变更的 Rust 文件格式通过；全仓 `cargo fmt --all -- --check` 仅报告与基线一致的 `crates/shell/tests/integration/public_host.rs:275`。
- 临时 NyaTerm v2.1.7 副本使用组织 GPUI 固定版本和本地 Kit 三个包，`cargo check --locked --offline -p nyaterm-app` 通过，无需改动应用源码。
- Windows 与 macOS 仅完成交叉检查。仍须在 Windows 桌面执行 `cargo test -p gpui-kit --features test-support --test native_popup_menu`，检查最大化和还原，另在真机验证原生子窗口覆盖层、输入与焦点。

## 后续同步

1. 记录上次基线、产品分支和远端产品分支的完整 SHA。核对远端没有新增工作后，先用备份分支或标签保存旧队列，再快进 main。
2. 在 zzclawterm 上用 `git rebase --onto <新基线> <旧基线>` 逐条重放，删除上游已覆盖的补丁。用 `git range-diff <旧基线>..<备份> <新基线>..zzclawterm` 对照，复核按键、焦点、异步测试和依赖变化。
3. 更新固定 revision、锁文件与本文的基线、验证记录。运行上述检查和下游联编。首次发布正常推送；已发布分支改写后用 `git push --force-with-lease=refs/heads/zzclawterm:<核对过的远端旧SHA> origin zzclawterm`。若租约失败先核对远端变动。
4. 确认新 SHA 可从组织仓获取，再更新消费方固定版本和锁文件。保留备份，直至旧版本不再依赖原提交。
