const fields: Record<string, [string, string]> = {
  ref: ["读取范围", "Reference"], version: ["版本", "Version"], offset: ["起始位置", "Offset"],
  count: ["数量", "Count"], items: ["条目", "Items"], hasMore: ["还有后续内容", "More available"],
  nextOffset: ["下一页位置", "Next offset"], error: ["错误", "Error"], code: ["错误码", "Code"],
  message: ["说明", "Message"], title: ["标题", "Title"], action: ["操作", "Action"], partStatus: ["原始状态", "Original status"],
};
export const toolDetailCopy = {
  "zh-CN": { toolDetailField: (key: string) => fields[key]?.[0] ?? key, toolDetailInput: "输入", toolDetailOutput: "结果", toolDetailRaw: "原始数据", toolDetailItems: "项", toolDetailProviderContent: "Agent 报告内容", toolDetailLocations: "关联位置", toolDetailReportedDiff: "Agent 报告的差异", toolDetailTruncated: "内容已截断", toolDetailPartialRange: (shown: string, total: string) => `仅显示前 ${shown} / ${total} 字节`, toolDetailAutoReading: "正在自动读取完整内容…", toolDetailUnavailable: "当前会话不可用", toolDetailUpstreamTruncated: "Provider 已截断该内容，完整值不可用" },
  "en-US": { toolDetailField: (key: string) => fields[key]?.[1] ?? key, toolDetailInput: "Input", toolDetailOutput: "Result", toolDetailRaw: "Raw data", toolDetailItems: "items", toolDetailProviderContent: "Agent reported content", toolDetailLocations: "Locations", toolDetailReportedDiff: "Agent reported diff", toolDetailTruncated: "Content truncated", toolDetailPartialRange: (shown: string, total: string) => `Showing the first ${shown} of ${total} bytes`, toolDetailAutoReading: "Reading the full content automatically…", toolDetailUnavailable: "This conversation is unavailable", toolDetailUpstreamTruncated: "The Provider truncated this content; the full value is unavailable" },
};
export type ToolDetailCopy = typeof toolDetailCopy["zh-CN"];
