# Sdable 双峰

在 [index.ts](index.ts) 调整取景和笔触。Projects 和引导页使用静态 SVG，侧栏使用预先渲染的透明 PNG。两份 README 共用一张带字标的横幅。

| 位置 | 参数 | 输出 |
| --- | --- | --- |
| README | `mountain` 和 [品牌组合](../lockup.ts) | `docs/assets/sdable.svg` |
| Projects 顶栏 | `projects`，420 × 112 | `apps/desktop/public/assets/brand/projects.svg` |
| 首次引导 | `guide`，292 × 280，窄窗口复用 Projects | `apps/desktop/public/assets/brand/guide.svg` |
| 侧栏 | `workspace`，248 × 60，D3 | `apps/desktop/public/assets/brand/workspace.svg` 和同目录的 `workspace@3x.png` |

侧栏直接裁切 README 的线稿。只改左上角时，调整 `workspace.centerX`、`centerY`、`scale` 和 `opacity`。中心点向右或向下增大，放大时提高 `scale`。预览中的倍率等于 `scale × 1380 / 248`。线稿不透明度为 0.408，保留 D3 原稿 60% 的强度。底色由 `projectNavigation.scss` 中的 `--desk-brand-paper` 控制。侧栏折叠后只保留底色和图标。

## 标志组合

在 [lockup.ts](../lockup.ts) 调整双峰路径、字标字体和各尺寸的间距。`lockups` 定义桌面端各尺寸，`display` 定义横幅及独立 SVG。图形可见部分在 256 单位画布的 y=64 至 220 之间，排版时去掉上下留白，使山脚与字标底边对齐。

应用内复用 [BrandLockup](../../../apps/desktop/src/components/ui/BrandLockup.tsx)，通过 `placement` 选择 `workspace`、`projects` 或 `guide`。窄屏引导自动切换紧凑尺寸。字标使用独立的系统字体栈，保留可读文字。跨系统时实际字形可能不同。

在黑色背景使用[渐变图标与白字](../sdable-lockup.svg)，在青色背景使用[全白版本](../sdable-lockup-white.svg)。两份文件均为透明底，保持原始宽高比缩放。工作区随主题切换，Projects 和 Guide 固定使用黑底版本。

`mountain` 控制公共山形和镜头。俯角和方位以度为单位，`sharpness` 控制峰尖，`heel` 控制坡脚。`seed` 固定青色短线的分布，`teal` 控制颜色。Projects 和 Guide 对笔触有单独的覆盖值。山体采样在 [geometry.ts](geometry.ts)，可见线条在 [mesh.mjs](mesh.mjs)，试笔和青色分布在 [pen.mjs](pen.mjs)。

在仓库根目录生成并核对 SVG。将源文件和生成结果一起提交。

```sh
node assets/brand/terrain/export-readme-banner.ts
node assets/brand/terrain/export-readme-banner.ts --check
```

导出会用 Chromium 将侧栏 SVG 渲染为 744 × 180 的透明贴图，并更新兼容版 `docs/assets/readme-banner.png`。仅调整侧栏时可加 `--workspace-only` 跳过 README 截图。侧栏收展时只改变贴图透明度和裁切范围，避免 WebKit 重绘线稿。

`--check` 核对四张主视觉、两份标志组合和深底图标的 SVG，并检查侧栏贴图的尺寸和颜色类型。它不会启动浏览器或比较 PNG 像素。看板截图需从桌面端重新截取。
