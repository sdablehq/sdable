# safari-16-4-6dc385ed4f4b

全局通知遵循 Safari 16.4 前端兼容基线。现有封装依赖 Safari 17.0 引入的原生 Popover，导致基线环境中的通知展示可能中断整个页面。统一使用 Base UI Toast 普通 Portal，让用户在页面和活动模态框中都能阅读、展开、复制和关闭原始错误。
