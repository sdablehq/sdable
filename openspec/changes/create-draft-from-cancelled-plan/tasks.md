## 1. 创建事务

- [x] 接纳精确 Cancelled 方案，原子写入新 Draft、创建事件和原命令回执。
- [x] 验证原记录隔离、重复提交、过期请求、移除竞争与事务失败。

## 2. Desktop 入口

- [x] 在 Cancelled 详情接入创建命令、重试和成功导航。
- [x] 验证 OpenSpec、Scenario coverage 和受影响实现。

## 3. 初始化新草稿的 Git 材料

- [x] 验证新建、Git 失败后重试、原回执重放及与 Git 摘要、启动预检的一致性。
