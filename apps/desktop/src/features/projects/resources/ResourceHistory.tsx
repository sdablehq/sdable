import { useState } from "react";
import { timeline } from "./history";
import { bytes, clock, identity, percent } from "./model";

export function ResourceHistory({ zh, now }: { zh: boolean; now: number }) {
  const [minutes, setMinutes] = useState(15);
  const [filter, setFilter] = useState("");
  const { buckets, groups, processes } = timeline(minutes, filter, now);
  const maxCpu = Math.max(0.01, ...buckets.map((b) => b.peak));
  const maxIo = Math.max(1, ...buckets.flatMap((b) => [b.read ?? 0, b.write ?? 0]));
  return (
    <>
      <div className="rm-controls">
        <select aria-label={zh ? "历史范围" : "History scope"} value={filter} onChange={(e) => setFilter(e.target.value)}>
          <option value="">{zh ? "全部观测进程" : "All tracked processes"}</option>
          <option value="backend">{zh ? "主进程与后代" : "Host and descendants"}</option>
          <option value="host">{zh ? "仅主进程" : "Host only"}</option>
          {[...groups].map(([key, name]) => (
            <option key={key} value={key}>
              {name}
            </option>
          ))}
          {filter.startsWith("[") && !groups.has(filter) && (
            <option value={filter}>{zh ? "窗口内无记录" : "Outside window"}</option>
          )}
        </select>
        {[5, 15, 30, 60].map((m) => (
          <button type="button" key={m} aria-pressed={minutes === m} onClick={() => setMinutes(m)}>
            {m}
            {zh ? " 分钟" : " min"}
          </button>
        ))}
      </div>
      <p>
        {zh
          ? "仅保留本窗口最近一小时内的实测样本。空白表示没有样本，历史末值不代表仍在运行。"
          : "Measured samples from this window, up to one hour. Gaps mean no samples. Last seen does not imply running."}
      </p>
      <div className="rm-legend">
        <strong>CPU</strong>
        <span>{zh ? "读取" : "Read"}</span>
        <em>{zh ? "写入" : "Write"}</em>
      </div>
      <div className="rm-bars">
        {buckets.map((b) => (
          <div
            key={b.at}
            title={
              b.count
                ? `${clock(b.at)} · CPU Ø ${percent(b.cpu / b.count)} ↑ ${percent(b.peak)} · RSS ↑ ${bytes(b.rss)} · PID × ${b.processes} · ↓ ${bytes(b.read)} ↑ ${bytes(b.write)}`
                : clock(b.at)
            }
          >
            {!!b.count && (
              <>
                <i style={{ height: percent(b.cpu / b.count / maxCpu) }} />
                {b.read != null && <i style={{ height: percent(b.read / maxIo) }} />}
                {b.write != null && <i style={{ height: percent(b.write / maxIo) }} />}
              </>
            )}
          </div>
        ))}
      </div>
      <div className="rm-axis">
        <span>{clock(now - minutes * 60000)}</span>
        <span>{clock(now)}</span>
      </div>
      <h3>{zh ? "按观测 CPU 时间排序" : "By observed CPU time"}</h3>
      {!processes.length ? (
        <p>{zh ? "此时间段没有样本" : "No samples in this period"}</p>
      ) : (
        <div className="rm-table">
          <table>
            <thead>
              <tr>
                {(zh
                  ? [
                      "进程与工作",
                      "首见 / 末见",
                      "样本",
                      "CPU 末值 / 均值 / 峰值",
                      "CPU 时间",
                      "RSS 末值 / 峰值",
                      "读取 / 写入",
                    ]
                  : [
                      "Process and work",
                      "First / last",
                      "Samples",
                      "CPU last / avg / peak",
                      "CPU time",
                      "RSS last / peak",
                      "Read / write",
                    ]
                ).map((h) => (
                  <th key={h}>{h}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {processes.map((p) => (
                <tr key={identity(p.row) + p.first}>
                  <td>
                    {p.row.name} · {p.row.pid}
                    <small>{p.work}</small>
                  </td>
                  <td>
                    {clock(p.first)}
                    <small>{clock(p.last)}</small>
                  </td>
                  <td>{p.count}</td>
                  <td>
                    {percent(p.row.cpu)} / {percent(p.cpu / p.count)} / {percent(p.peak)}
                  </td>
                  <td>{p.cpuMs == null ? "—" : (p.cpuMs / 1000).toFixed(2) + " s"}</td>
                  <td>
                    {bytes(p.row.rss)}
                    <small>{bytes(p.rss)}</small>
                  </td>
                  <td>
                    {bytes(p.read)}
                    <small>{bytes(p.write)}</small>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
