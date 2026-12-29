# Git 修复记录与适用范围

按工作树、条件配置、钩子、提交、状态、路径、LFS 和回收等关键词查询三个仓库的提交历史，逐项核对下列提交说明、补丁或随提交加入的测试。链接固定到提交，括号内为上游 PR 编号。本清单是与 Sdable 调用方式相关的样本，未运行三个产品的桌面应用。下文的“实测”仅指本地随包工具的隔离实验。

优先采用同一问题的原生解法。已经有等价实现时补回归即可。案例里特有的缓存、快速检出、交互界面和清理权限不自动成为 Sdable 的需求。H01 至 H11 同时标识[验证计划](verification.md)中的回归组。

## 工作树和项目配置

### H01 分支条件会改变实际文件

[Orca #72346 · df7ea0ad](https://github.com/stablyai/orca/commit/df7ea0add7f180832b1cee098100f448207438b1) 在 detached HEAD 下预制检出，之后才接入目标分支。`includeIf.onbranch` 中的换行和过滤配置没有在写文件时生效。Orca 对这类预制结果改用正常检出，并在目标工作树上下文核对可复用性。

[分配](../../../crates/worktree-git/src/allocation.rs#L131)已直接使用带分支的原生命令，保持这条路径。[分配预查](../../../apps/desktop/host/src/git/worktree.rs#L10)和[恢复预查](../../../apps/desktop/host/src/git/workspace_recovery.rs#L166)却从来源读取过滤与存储。来源只能证明其上下文中的事实。切到目标工作树后重新解析当前属性、转换及存储，按目标版本核验。无法事前确定的内容用不隐式下载的检出和本地补齐处理。不要为条件配置增加禁用分支，也不要引入模板缓存。

### H02 命令失败后可能留下三类资源

[Orca #60791 · 94c5f1fb](https://github.com/stablyai/orca/commit/94c5f1fb0456990ed06a2bb271dbac44fc9d2ba1) 修复了检出钩子或必要过滤器失败后遗留的新分支、登记、目录和重试改名。Orca 用创建前路径不存在的证据、登记对应的新分支和引用旧值限制回滚。只有分支残留时还核对其创建历史。

[当前分配](../../../crates/worktree-git/src/allocation.rs#L112)在命令非零时会提前返回。把命令前已有的路径、登记和引用检查结果交给原请求。失败后逐项对账，不能只根据同名或同一 OID 认领资源。已有分支、后来推进的引用、外部编辑、超时或未知结果不得自动回滚。仅当原请求已有清理权且能证明安全时按旧值清除本次残留。缺证据时保留原错误和现场，不另起同名加后缀的工作树。

### H03 目录位置不能证明创建归属，删除中断要能继续

[Zed #58275 · 29622911](https://github.com/zed-industries/zed/commit/29622911de00305340012f798f17c04a274f4b31) 修复用户手建的工作树被自动归档，记录创建事实并在删除前核对登记目录是否已被替换。[t3code #44406 · 9a66ff1e](https://github.com/pingdotgg/t3code/commit/9a66ff1e319c112807d0cf59dd4e358bb1ba6ce1) 修复删除部分文件后丢失工作树连接，先移除普通内容，最后处理顶层 `.git`。

Sdable 已有[登记与反向指针核验](../../../crates/worktree-git/src/registration.rs#L132)、[分段终结](../../../crates/worktree-git/src/cleanup.rs#L259)和[保留 .git 的测试](../../../apps/desktop/host/src/git/cleanup_worker/tests.rs#L40)。复用上游的同路径重建和只读目录反例。沿用现有资源身份与清理回执，无需新增另一份数据库或把时间戳作为唯一凭证。

## 钩子、签名与提交

### H04 静默等待和提交检查要分别处理

[Zed #61185 · 2a983bca](https://github.com/zed-industries/zed/commit/2a983bca8616c6d8ad111667a5ed6064cc3cbb61) 的 17 秒 SSH 等待逻辑误用于 Git，早先单独运行 pre-commit 再用 no-verify 提交的绕行方案漏掉 commit-msg，慢 post-commit 仍会超时。修复让 Git 自己执行钩子，SSH 超时回到 SSH 连接。[Zed #62357 · 64d14ea8](https://github.com/zed-industries/zed/commit/64d14ea81fa7887834fa9f58b6f9e3acf786a788) 的签名包装器曾阻止系统 pinentry，后续恢复调用用户配置的程序。

[命令执行](../../../apps/desktop/host/src/git/execution.rs#L200)沿用当前整步期限、取消和进程回收，不以暂时没有输出或没有凭据提示推断失败。最终提交原生运行一次。保留获准的系统签名代理及图形提示能力，不引入代签、收集口令、静默重试或取消所有期限。签名无法完成时回报真实原因。提交后钩子出现诊断时按 Git 的实际退出状态和提交对象结算。

### H05 已审消息里的井号行会丢失

[Orca #80270 · 31d2cccc](https://github.com/stablyai/orca/commit/31d2cccc67f5c1d5a0ab044bf99fe5759a3f6e31) 修复冲突继续时删掉以井号开头的标题和议题号，区分已准备的正文与 Git 生成的编辑提示。

[现有消息构造](../../../apps/desktop/host/src/git/execution.rs#L39)保留正文。切换到原生最终提交时，对已经审定、无需编辑的完整消息局部使用 `git commit --cleanup=verbatim -F -`，保留原有末尾换行约定。提交后逐字节核对正文和唯一标记，钩子仍可拒绝，实质性修改交回复核。不能全局改写 commit.cleanup，也不能把这个参数套到用户交互式编辑及遗留变基上。

### H06 大量输出、语言环境和继承的仓库路径

[t3code #34889 · 080b10c4](https://github.com/pingdotgg/t3code/commit/080b10c408d68825eb648e9aaf53719590052051) 的成功检出因输出超过 1 MB 被误判失败，修复后仍持续消费输出。[t3code #27778 · acd2db9c](https://github.com/pingdotgg/t3code/commit/acd2db9c5e16417218458bf088e929c05cfaf27c) 修正进度解析强制 LC_ALL=C 导致钩子继承错误语言环境。[t3code #42063 · 38634aa6](https://github.com/pingdotgg/t3code/commit/38634aa6a5414baa3a00df5554c8c8a42dacabb5) 修复从钩子启动时相对 GIT_DIR 污染另一个目录的仓库发现。

[输出通道](../../../apps/desktop/host/src/control_plane/process/output/capture.rs#L26)已有持续读取、临时缓冲和诊断截断。[执行环境](../../../apps/desktop/host/src/git/execution.rs#L145)已清除指向其他仓库的变量。保留这些处理，在 Git 调用层补集成测试。清理 Host 入口的外部注入，Git 启动钩子时自行提供的正确变量保留。机器结果需完整，诊断可以有界截断。不得为解析进度统一改写用户字符环境。

## LFS 与材料核验

### H07 状态扫描会写 LFS 对象，取消还可能遗留临时文件

[t3code #56735 · 20a25f27](https://github.com/pingdotgg/t3code/commit/20a25f27097fd328270ea3b7a845a707da7b8166) 给 status、工作差异及分支统计使用操作私有的 lfs.storage，随扫描释放临时目录，避免被中断的 clean 把临时副本留在项目。[Zed #25927 · 95446195](https://github.com/zed-industries/zed/commit/95446195aff0b9b00dcb5e8ce0af4a3869e26da9) 修复 LFS 临时写入触发文件监听、监听引起重扫、重扫再写入的循环。

这是替代 [process-probe](../../../apps/desktop/host/src/git/lfs/binding.rs#L55) 的首选验证路径。仅在确需原生 clean 且拥有相应执行权限的观察子进程内给出独立临时存储。使用受管临时目录，避开项目、共享存储和被观察路径。真实可用性、历史、保留与交付仍按原存储独立读取。临时对象不得计为已保存，不得误把临时目录缺件投影成真实缺件。纯元数据读取不触发转换。

这会产生临时磁盘写入，成本随处理内容增长。验证容量、并发、缓存命中和大文件耗时，子进程收束后清理，崩溃按所有权回收。无空间或无法保证隔离时不得退回用户存储执行 clean。无法等价覆盖的读取先沿用已证明必要的最小探测。观察过程对项目文件、索引、配置、钩子和持久对象保持零写入。没有对应监听链时不增加目录忽略表，存在事件驱动刷新时只抑制本次私有临时写入，不能屏蔽真正的对象到达事件。

### H08 过去的过滤规则与当前对象可用性各有依据

[Orca #58104 · c0d724b3](https://github.com/stablyai/orca/commit/c0d724b3762f8b65c082cde4556276f9e8e75672) 处理移除 LFS 配置后用指针覆盖原件的问题。[Orca #58121 · a2bbe16f](https://github.com/stablyai/orca/commit/a2bbe16f681b9b85ee6ef54adc66875c9d39c435) 随即修正过度拦截普通指针文本的情况。[Orca #58176 · 88864165](https://github.com/stablyai/orca/commit/888641653c589309a329ea9913b42a811d955952) 改用捕获时的过滤信息帮助恢复。[Orca #71114 · 298f1879](https://github.com/stablyai/orca/commit/298f18793d86a081555996a2b2159114eef14a44) 处理本地对象晚到或被外部清理时预览缓存过期的问题。

[文件保护](../../../apps/desktop/host/src/git/lfs/guard.rs#L122)已经区分前后版本。复用捕获时的有效属性、受管路径、对象标识和长度等现有证据，必要时仅补足过滤别名与受管事实，不能保存可执行命令再重放。结合当前规则和工作文件核实，既防止占位覆盖原件，也允许普通指针形文本。未命中不固化为永久缺件，明确重查、补齐或存储切换后重新核验。已缓存成功也不能证明当前可取回。预览不借 smudge 联网。

### H09 状态干净仍可能有被索引标记隐藏的修改

[Orca #81940 · 32f793d6](https://github.com/stablyai/orca/commit/32f793d60ccaedab0af14787e2b8ccde4c80d057) 发现 skip-worktree 和 assume-unchanged 下的实际编辑不会出现在普通状态中。通过 `ls-files --sparse -v --stage -z` 定位标记，保持稀疏索引，区分目录、子模块及实际文件，再比较内容。

[状态](../../../crates/worktree-git/src/status.rs#L10)和[精确材料](../../../apps/desktop/host/src/git/exact_material.rs#L121)依赖 status 与 diff。只在需要保证不会覆盖、错误封存或误交付的具体路径复用定向核验。对实际存在的标记文件先比较原始内容，再在允许时按有效转换核实。稀疏检出中按规则缺席的文件不视为删除。不得清除标记、全库展开、把隐藏修改自动纳入候选或给普通打开增加全量扫描。独立读取标记，避免把稀疏目录交给只解析文件的索引入口。

### H10 暂停的操作可能持有唯一编辑

[Orca #86269 · 3a765aa0](https://github.com/stablyai/orca/commit/3a765aa0f2fbc5426ca8721056dcc0fe720c299b) 发现 rebase.autoStash 暂存的编辑只能通过工作树管理目录找到。[t3code #66636 · 80e9d12f](https://github.com/pingdotgg/t3code/commit/80e9d12fb79da1dd5dabd1a97feb81691b08996b) 在回收临时工作树前识别暂停操作，测试用例中普通状态干净，终止变基后编辑恢复。

[操作观察](../../../crates/worktree-git/src/operation.rs#L50)已有变基、合并、序列等标记，[同步](../../../apps/desktop/host/src/git/synchronization.rs#L368)已有新暂停时的 autostash 保护。复用其反例检查失败分配的补偿及未知残留的自动认领。发现独立 MERGE_AUTOSTASH 或变基暂存证据时，不得把空状态推断为本次可丢弃的空壳。核对归属，保留给原操作继续，不能自动 abort 或 apply。这个条件只影响尚未证明处置权的自动补偿。[已有明确授权的回收](../reclaim-owned-resources-without-material-gates/proposal.md)仍走原有范围和资源责任，不附加全局干净要求。

### H11 分支与路径同名、含特殊字符及超长路径列表

[Zed #63666 · 801c087a](https://github.com/zed-industries/zed/commit/801c087af22dd189dc1aa49e2f370b4f04190b19) 使用修订与路径分隔符解决分支和目录同名的歧义。[Zed #47800 · 839b4f1e](https://github.com/zed-industries/zed/commit/839b4f1e60acd6f67e9b50f6bad5bc3284835872) 将大批暂存路径用 NUL 分隔后从标准输入传递。[t3code #42333 · 8a5dbb40](https://github.com/pingdotgg/t3code/commit/8a5dbb40957efcba8cc88becbc2c67f5e7c1e67e) 在不接受全局 literal 参数的 check-ignore 中用相对路径前缀处理以冒号开头的文件名。

[指定路径读取](../../../apps/desktop/host/src/git/object_read.rs#L108)已使用字面路径和分隔符，路径总长仍随参数数量增加。保持[历史](../../../apps/desktop/host/src/git/history.rs#L76)先解析精确 OID 的做法。按子命令选择参数，使用明确的修订终止符和字面路径。新验收暂存若使用已审路径清单，使用支持 NUL 输入的原生命令。对没有相同输入能力的只读命令按字节预算分批，固定提交并去重，不能把部分结果当成全部。保留 Sdable 自有排除表达式的含义，不给所有命令强加字面模式。

## 随包工具的离线对照

2026-12-29 在两个临时仓库中使用 Git 2.56.1 和 Git LFS 3.8.1、独立 HOME、本地合成文件，未访问远端。下列结果用于判断触发条件，不代表修改后的 Sdable 已通过。

| 组 | 实际观察 |
|---|---|
| H01、H02 | 主分支 eol 为 lf，目标分支由 includeIf.onbranch 设为 crlf，原生带分支检出确实写入 CRLF。post-checkout 返回 1 后工作树连接文件和分支登记仍存在 |
| H04、H05 | pre-commit 与 commit-msg 依次各运行一次。后者拒绝后 HEAD 未动。commit.cleanup=strip 将两行以井号开头的已审正文删光，仅剩标记。单次指定 verbatim 后标题、议题号和标记全部保留 |
| H06 | post-checkout 写入 1,100,000 字节，Git 总 stderr 1,100,040 字节，返回 0，目标 HEAD 正确。未模拟 Host 输出截断 |
| H07、H08 | 64 KiB 文件未暂存修改，私有存储和默认存储的 status 输出逐字节相同。前者只在私有目录生成新对象，默认调用会在真实存储生成对象。另测自定义共享存储和别名驱动，status 与 diff 均识别修改，扫描前后仓库内文件清单及各文件摘要一致。尚未验证大文件、进程强杀及空间耗尽 |
| H09、H10 | 两种索引标记下分别修改文件，status 和 diff 均为空，索引标记仍可见。带 autostash 的交互变基暂停时状态为空，管理目录存在暂存记录，测试结束时主动 abort 后原编辑可读 |

## 实施时补查的提交

下表根据补丁和用例区分上游具体做法与在 Sdable 中的适用范围。未运行上游桌面应用。

| 来源 | 故障和处理 | Sdable 采用的部分 |
| --- | --- | --- |
| [Orca #72346](https://github.com/stablyai/orca/commit/df7ea0add7f180832b1cee098100f448207438b1) | 用 Git 按配置名称查询条件包含。存在分支条件时放弃预制目录，按目标分支正常检出 | 保留带分支的原生检出。可能存在不同存储时，来源缺件不能单独证明目标缺件。在目标上查属性、存储和文件内容，重建同样处理 |
| [Orca #87378](https://github.com/stablyai/orca/commit/42df1832c7e730b783fd8ed7cd374305b405b64d) | 用户隐藏未跟踪文件后，默认清理会误判 | 保持原始状态查询显式列出全部未跟踪文件。新增回归在 status.showUntrackedFiles=no 下检查钩子输出和后添加的普通文件 |
| [Zed #54612](https://github.com/zed-industries/zed/commit/b830524713a0f41a83f8bdb2809e640f150d71dd)、[t3code #66141](https://github.com/pingdotgg/t3code/commit/142829be3352fce8ab2553835b320c5cb4ebbeff) | Zed 切回工作树误跑创建任务，t3code 预制工作树提前运行检出钩子会用错路径或分支 | 只在真实创建时接收输出。直接 worktree add 由 Git 触发一次，切回、复用和回执恢复不手动运行。Zed 的编辑器任务与 Git 钩子分开看待 |
| [t3code #40419](https://github.com/pingdotgg/t3code/commit/3b15a01fca4bb76328e592e7706d3a888d16cf18)、[#48259](https://github.com/pingdotgg/t3code/commit/d264d9ce06483b987afa1005b9eab70da4dbf824) | 钩子可能已经创建依赖链接，失败后重启又可能漏做初始化 | 保留已存在的输出，区分登记与初始化成功。失败不能自动交付。Sdable 额外核验已审输入，只对新登记且成功检出的未跟踪输出记录路径、类型、执行位和内容摘要，复用时不扩大记录范围 |
| [Zed #47800](https://github.com/zed-industries/zed/commit/839b4f1e60acd6f67e9b50f6bad5bc3284835872) | 大量路径直接传参超过系统上限 | 试归档和验收暂存用 NUL 分隔的标准输入传递字面排除路径，避免特殊字符误排除同名文件 |
| [t3code #65917](https://github.com/pingdotgg/t3code/commit/2c637eeb75658ea54f71bdb4fa1ff48471dab08f)、[#67445](https://github.com/pingdotgg/t3code/commit/4e6e08a95d3f60bfa2f522f5860162b6b8a113ce) | 多个树反复检查同一指针，超时后旧索引让未改动大文件反复过滤 | 在一次材料扫描内按 Git 对象去重，不跨请求缓存可用性。暂存前用 ls-files 查未跟踪项，避免再次让 status 调用过滤器。没有引入跨会话的检查点索引缓存 |
| [Orca #58176](https://github.com/stablyai/orca/commit/888641653c589309a329ea9913b42a811d955952) | 清除过滤器配置后仍须区分受管内容与普通文本 | 在有写入权且文件核验成功后，按版本和路径保存受管事实。读取时仍让客户端识别指针，重新核对对象及摘要，不保存过滤命令。未曾捕获的旧版本不推测别名 |

三个仓库的提交检索没有找到适用于 Sdable 逐对象授权的定制 LFS 传输和锁处理补丁。这个检索结果不证明上游产品不支持这些功能，也不作为禁止某种服务商的依据。
