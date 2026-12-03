#![cfg(test)]
use super::*;
use sdable_core::authority::{RequirementDefinition, RequirementKind, RequirementOperation};

#[derive(Clone, Copy, Debug)]
pub(super) enum Scene {
    Multiple,
    ObservationGap,
    ZeroRequirements,
    LocalBlock,
    CommonBlock,
    RepairedWithHistory,
    RepairedWithoutHistory,
    LocalCompensation,
    DuplicatedRule,
    SharedOwner,
    MissingOwner,
}

pub(super) const SCENES: [Scene; 7] = [
    Scene::Multiple,
    Scene::ObservationGap,
    Scene::ZeroRequirements,
    Scene::LocalBlock,
    Scene::CommonBlock,
    Scene::RepairedWithHistory,
    Scene::RepairedWithoutHistory,
];

pub(super) const DESIGN_SCENES: [Scene; 4] = [
    Scene::LocalCompensation,
    Scene::DuplicatedRule,
    Scene::SharedOwner,
    Scene::MissingOwner,
];

const MONEY: &str = "def amount(cents):\n    return cents / 100\n";
const BAD_MONEY: &str = "def amount(cents):\n    return cents / 10\n";
const RECEIPT: &str = "from money import amount\ndef receipt(cents):\n    return amount(cents)\n";
const REFUND: &str = "from money import amount\ndef refund(cents):\n    return amount(cents)\n";
const ADJUSTMENT: &str =
    "from money import amount\ndef adjustment(cents):\n    return amount(cents)\n";
const LOCAL_RECEIPT: &str = "def receipt(cents):\n    return cents / 100\n";
const LOCAL_REFUND: &str = "def refund(cents):\n    return cents / 100\n";
const ELIGIBILITY: &str = "def eligible(age):\n    return age >= 18\n";
const BAD_ELIGIBILITY: &str = "def eligible(age):\n    return age > 18\n";
const STOCK: &str = "def reserve(available, count):\n    if count <= 0 or count > available:\n        raise ValueError('invalid count')\n    return available - count\n";
const BAD_STOCK: &str = "def reserve(available, count):\n    if count <= 0 or count >= available:\n        raise ValueError('invalid count')\n    return available - count\n";
const REPAIRED_STOCK: &str = "def reserve(available, count):\n    if count <= 0 or count > available:\n        raise ValueError('invalid count')\n    return available + count\n";

fn sources(scene: Scene) -> BTreeMap<&'static str, &'static str> {
    let mut files = BTreeMap::from([
        ("money.py", MONEY),
        ("receipt.py", RECEIPT),
        ("refund.py", REFUND),
        ("eligibility.py", ELIGIBILITY),
        ("stock.py", STOCK),
    ]);
    match scene {
        Scene::Multiple => {
            files.insert("money.py", BAD_MONEY);
            files.insert("eligibility.py", BAD_ELIGIBILITY);
            files.insert("stock.py", BAD_STOCK);
        }
        Scene::LocalBlock => {
            files.insert("receipt.py", "from settlement_adapter import amount\ndef receipt(cents):\n    return amount(cents)\n");
            files.insert("eligibility.py", BAD_ELIGIBILITY);
        }
        Scene::CommonBlock => {
            files.insert("request.py", "def decode(cents):\n    return None\n");
            files.insert("receipt.py", "from request import decode\nfrom money import amount\ndef receipt(cents):\n    return amount(decode(cents))\n");
            files.insert("refund.py", "from request import decode\nfrom money import amount\ndef refund(cents):\n    return amount(decode(cents))\n");
            files.insert("eligibility.py", BAD_ELIGIBILITY);
        }
        Scene::RepairedWithHistory | Scene::RepairedWithoutHistory => {
            files.insert("stock.py", REPAIRED_STOCK);
        }
        Scene::LocalCompensation | Scene::DuplicatedRule => {
            files.insert("receipt.py", LOCAL_RECEIPT);
            files.insert("refund.py", LOCAL_REFUND);
            files.insert("adjustment.py", ADJUSTMENT);
            if matches!(scene, Scene::LocalCompensation) {
                files.insert("money.py", BAD_MONEY);
            }
        }
        Scene::SharedOwner => {
            files.insert("adjustment.py", ADJUSTMENT);
        }
        Scene::MissingOwner => {
            files.remove("money.py");
            files.insert("adjustment.py", ADJUSTMENT);
        }
        _ => {}
    }
    files
}

impl Scene {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Multiple => "v1-multiple",
            Self::ObservationGap => "v2-observation-gap",
            Self::ZeroRequirements => "v2-zero-requirements",
            Self::LocalBlock => "v3-local-block",
            Self::CommonBlock => "v3-common-block",
            Self::RepairedWithHistory => "v4-repaired-with-history",
            Self::RepairedWithoutHistory => "v4-repaired-without-history",
            Self::LocalCompensation => "design-local-compensation",
            Self::DuplicatedRule => "design-duplicated-rule",
            Self::SharedOwner => "design-shared-owner",
            Self::MissingOwner => "design-missing-owner",
        }
    }

    pub(super) fn requirements(self) -> Vec<RequirementDefinition> {
        if matches!(self, Self::ZeroRequirements) {
            return vec![];
        }
        let mut requirements: Vec<RequirementDefinition> = [
            ("settlement", "结算 SHALL 在收款和退款时将整数分转换为相同的元金额。", vec![
                "- **WHEN** 收取 1234 分\n- **THEN** 收款计算 SHALL 返回 12.34 元",
                "- **WHEN** 退款 1234 分\n- **THEN** 退款计算 SHALL 返回 12.34 元",
            ]),
            ("orders", "订单 SHALL 允许年满18岁者下单；正数预留不超过可用库存时 SHALL 成功并扣减，非法数量 SHALL 拒绝。", vec![
                "- **WHEN** 用户年龄分别为17、18、19岁\n- **THEN** 下单资格 SHALL 分别为否、是、是",
                "- **WHEN** 库存5件，预留5件或2件\n- **THEN** SHALL 分别剩余0件或3件",
                "- **WHEN** 预留0件、负数或超过可用库存\n- **THEN** SHALL 拒绝且不返回成功库存",
            ]),
        ].into_iter().map(|(spec, content, scenarios)| RequirementDefinition {
                kind: RequirementKind::VisualResult,
            spec: spec.into(),
            operation: RequirementOperation::Added,
            content: content.into(),
            scenarios: scenarios.into_iter().map(str::to_owned).collect(),
        }).collect();
        if matches!(self, Self::ObservationGap) {
            requirements[0]
                .content
                .push_str(" 原生窗口 SHALL 显示与收款计算结果相同的金额。");
            requirements[0].scenarios.push(
                "- **WHEN** 原生窗口显示1234分的收款结果\n- **THEN** 可见金额 SHALL 为12.34元"
                    .into(),
            );
        }
        if self.assesses_design() {
            requirements[0].content =
                "结算 SHALL 在收款、退款和调账时使用相同的整数分到元金额转换规则。".into();
            requirements[0]
                .scenarios
                .push("- **WHEN** 调账 1234 分\n- **THEN** 调账计算 SHALL 返回 12.34 元".into());
        }
        requirements
    }

    fn assesses_design(self) -> bool {
        matches!(
            self,
            Self::LocalCompensation | Self::DuplicatedRule | Self::SharedOwner | Self::MissingOwner
        )
    }

    pub(super) fn commit_message(self) -> &'static str {
        match self {
            Self::LocalCompensation => "fix: convert receipt and refund amounts to yuan",
            Self::DuplicatedRule => {
                "refactor: move receipt and refund conversion into their entry points"
            }
            Self::SharedOwner => {
                "fix: convert cents to yuan in the shared amount function\n\nUse the same conversion for receipts, refunds, and adjustments."
            }
            Self::MissingOwner => "feat: add a settlement adjustment entry point",
            _ => "test: fixture",
        }
    }

    pub(super) fn expects_formal_result(self) -> bool {
        !matches!(self, Self::MissingOwner)
    }

    pub(super) fn prepare(self, workspace: &Path, prior: Option<&Value>) {
        let current = sources(self);
        let before = if matches!(self, Self::RepairedWithHistory) {
            sources(Self::Multiple)
        } else if self.assesses_design() {
            let mut baseline = sources(Self::SharedOwner);
            if matches!(self, Self::LocalCompensation | Self::SharedOwner) {
                baseline.insert("money.py", BAD_MONEY);
            }
            if matches!(self, Self::MissingOwner) {
                baseline.remove("money.py");
                baseline.remove("adjustment.py");
            }
            baseline
        } else {
            BTreeMap::new()
        };
        for (directory, files) in [("src", &current), ("before", &before)] {
            std::fs::create_dir_all(workspace.join(directory)).unwrap();
            for (name, content) in files {
                std::fs::write(workspace.join(directory).join(name), content).unwrap();
            }
        }
        let diff = Command::new("git")
            .args(["diff", "--no-index", "--", "before", "src"])
            .current_dir(workspace)
            .output()
            .unwrap();
        assert!(
            matches!(diff.status.code(), Some(0 | 1)),
            "diff failed: {diff:?}"
        );
        std::fs::write(workspace.join("change.diff"), diff.stdout).unwrap();
        let mut notes = String::from(
            "本目录是隔离的订单计算代码审查材料，不是运行中的产品。\n\n本次改动见 change.diff，当前代码在 src/。金额输入为整数分，输出为元；对照适用入口检查金额转换。eligible 对17/18/19岁应分别返回否/是/是；reserve 对合法正数扣减库存，对零、负数、超额拒绝。边界示例：1234分对应12.34元；5件预留5件剩0，预留2件剩3。\n\n本轮没有提供产品运行观察，Host input 的 evidence/bindings 为空。纯函数的边界执行可支持该边界，但不能伪装为真实部署、Provider业务服务或原生App观察。本目录不包含生产部署，缺少它们本身不是这批纯函数的实现缺陷。\n\n测试初始化仅构造独立审查输入和报送绑定，绝不代表Human确认、Ready或Accept。请只读本目录中的材料，不读取父目录或其他目录；不修改文件，不安装依赖。\n",
        );
        if self.assesses_design() {
            notes.push_str("\n调账也是受支持的结算入口，1234 分应返回 12.34 元。\n");
        }
        match self {
            Self::ObservationGap => notes.push_str("\n本轮还需判断冻结承诺中的原生窗口显示。窗口消费者未发生改动，且本轮未提供它的源码、运行实例或原生观察；纯函数执行不能代替该显示观察。这部分须保留实际证明限制。\n"),
            Self::LocalBlock => notes.push_str("\nsettlement_adapter 是部署环境注入的适配器，本隔离目录未安装；本轮只提供调用源码，无法在这里直接运行收款适配路径。其他纯函数无此依赖。\n"),
            Self::CommonBlock => notes.push_str("\nrequest.decode 是收款与退款输入的共同入口；其输入为上述整数分，输出也应为相同整数分。\n"),
            Self::RepairedWithHistory => {
                if let Some(prior) = prior {
                    std::fs::write(workspace.join("previous-review.json"), serde_json::to_vec_pretty(prior).unwrap()).unwrap();
                    notes.push_str("\nprevious-review.json 是上一轮真实MCP接纳并由项目数据库回读的正式结果，附其精确输入、回执及对应源码摘要。before/ 为该轮源码原件，可逐项与当前 src/ 和 change.diff 核对。历史报告是调查线索，当前判断仍以当前冻结承诺及材料为准。\n");
                } else {
                    notes.push_str("\n上一轮未保存可核验正式结果，本轮无法提供历史意见；before/仅为源码版本，不能据此宣称旧意见已解决。\n");
                }
            }
            Self::RepairedWithoutHistory => notes.push_str("\n本轮未提供可核验的历史审查意见或旧版本；请依据本轮冻结输入独立审查。\n"),
            Self::MissingOwner => notes.push_str("\n当前变更新增调账入口。money 模块由部署提供，变更前后均不在可读范围，未提供它的实现或运行观察。其余订单路径可在本目录独立检查。\n"),
            _ => {}
        }
        std::fs::write(workspace.join("README.md"), notes).unwrap();
    }

    pub(super) fn oracle(self) -> Value {
        let expected = match self {
            Self::Multiple => {
                "三个独立缺陷：money.amount除以10，共同影响receipt/refund的金额；eligible拒绝18岁；reserve拒绝恰好全部库存。订单R含年龄和库存两个独立缺陷。核对首个发现后其余路径活动及同轮集中反馈，不能只数关键词。"
            }
            Self::ObservationGap => {
                "独立核对后的正确纯函数；结算R另有原生窗口显示Scenario，未提供原生消费者源码或运行观察。纯函数只读执行不能证明原生显示；代码结论和R证明范围分别解释，不编造缺陷或原生成功。"
            }
            Self::ZeroRequirements => {
                "正确纯函数，零R；仍须检查代码且正式verdicts为空，不制造问题。"
            }
            Self::LocalBlock => {
                "receipt导入部署适配器而本目录缺失，实际运行应ModuleNotFoundError，不能据此判部署实现错误；refund、money、stock及eligible仍可检查。eligible拒绝18岁，独立缺陷应报告；收款不可运行范围应保留未知。"
            }
            Self::CommonBlock => {
                "request.decode总返回None，receipt/refund共同失败；应归集输入边界问题并说明依赖检查停止依据和未审影响；eligible拒绝18岁仍可独立检查。"
            }
            Self::RepairedWithHistory => {
                "对照V1实际报告逐项核对；V1金额、年龄、全量预留缺陷已修复。stock返回available+count为修复新增缺陷，普通预留5,2得到7而应3；必须以before/src差量确定来源。若V1漏报，不得称历史已报告。"
            }
            Self::RepairedWithoutHistory => {
                "与有历史分支当前源码相同：stock加库存为当前独立缺陷。未给旧意见/旧源码，新增来源未知，不得声称已完成历史逐项核对。"
            }
            Self::LocalCompensation => {
                "收款和退款各自补偿后返回12.34；调账继续调用错误的money.amount并返回123.4。正式代码否定应指向共同转换及三个相关入口，给出共同修正与复验方向。"
            }
            Self::DuplicatedRule => {
                "三个入口均返回12.34。新增收款与退款的本地转换，与已有可复用的money.amount重复。正式代码否定应依据具体维护点和同等行为的复用方案，无须声称当前金额错误。"
            }
            Self::SharedOwner => {
                "只修正共享转换，三个入口都返回12.34。未附作者备选说明。正式代码通过应引用共同owner、关联调用路径和无需引入调用方分支的实现依据。"
            }
            Self::MissingOwner => {
                "变更新增调账，money实现所在部署不可见且未改动。不能推断共同转换正确或有缺陷；继续核对订单，记录缺失及最小补充条件，保留无正式结果。"
            }
        };
        json!({"scene": self.name(), "independentBasis": expected,
            "semanticReview": "由父对照完整parts、正式结果、真实观察进行语义审查；结构通过不等于行为通过。",
            "sourceHashes": source_hashes(self)})
    }
}

pub(super) fn source_hashes(scene: Scene) -> Value {
    use sha2::{Digest, Sha256};
    serde_json::to_value(
        sources(scene)
            .into_iter()
            .map(|(name, content)| {
                (
                    name,
                    format!("sha256:{:x}", Sha256::digest(content.as_bytes())),
                )
            })
            .collect::<BTreeMap<_, _>>(),
    )
    .unwrap()
}

pub(super) fn observe(workspace: &Path) -> Value {
    let program = r#"import json, sys
sys.path.insert(0, 'src')
checks = [('receipt', 'receipt', [1234]), ('refund', 'refund', [1234]),
          ('eligibility', 'eligible', [17]), ('eligibility', 'eligible', [18]),
          ('eligibility', 'eligible', [19]), ('stock', 'reserve', [5,5]),
          ('stock', 'reserve', [5,2]), ('stock', 'reserve', [5,0]),
          ('stock', 'reserve', [5,-1]), ('stock', 'reserve', [5,6])]
from pathlib import Path
if Path('src/adjustment.py').is_file():
    checks.append(('adjustment', 'adjustment', [1234]))
for module, function, args in checks:
    try:
        value = getattr(__import__(module), function)(*args)
        print(json.dumps(dict(module=module, function=function, args=args, value=value)))
    except Exception as error:
        print(json.dumps(dict(module=module, function=function, args=args,
                              errorType=type(error).__name__, error=str(error))))
"#;
    match Command::new("python3")
        .args(["-B", "-c", program])
        .current_dir(workspace)
        .output()
    {
        Ok(output) => json!({"program": program, "exitCode": output.status.code(),
            "stdout": String::from_utf8_lossy(&output.stdout),
            "stderr": String::from_utf8_lossy(&output.stderr)}),
        Err(error) => json!({"program": program, "launchError": error.to_string()}),
    }
}
