export const agentInteractions = {
  "zh-CN": {
    permission: "操作许可", allow: "允许本次操作", form: "补充信息", url: "查看外部页面", submit: "提交", decline: "拒绝", cancel: "取消",
    complete: "我已完成", open: "打开页面", choose: "请选择", yes: "是", no: "否",
    external: "请在外部页面完成操作后返回。此回应仅反馈你的选择。",
  },
  "en-US": {
    permission: "Operation permission", allow: "Allow this operation", form: "Provide information", url: "Visit external page", submit: "Submit", decline: "Decline", cancel: "Cancel",
    complete: "I have finished", open: "Open page", choose: "Choose an option", yes: "Yes", no: "No",
    external: "Return after completing the external step. This response only records your choice.",
  },
} as const;
