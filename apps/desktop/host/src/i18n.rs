use sdable_core::session_context::OutputLocale;

pub const CODE_OK: u32 = 0;

pub fn response_message(locale: OutputLocale, code: u32) -> &'static str {
    if code == CODE_OK {
        return "";
    }
    let locale = match locale {
        OutputLocale::ZhCn => "zh-CN",
        OutputLocale::EnUs => "en-US",
    };
    let catalog = sdable_core::error::catalog();
    let descriptor = catalog
        .values()
        .find(|descriptor| descriptor.code.get() == code)
        .unwrap_or(&catalog["internalCommandFailed"]);
    &descriptor.message[locale]
}

pub fn definition_recorded(locale: OutputLocale) -> &'static str {
    match locale {
        OutputLocale::ZhCn => "Definition 已成功记录；此工具结果是权威回执。",
        OutputLocale::EnUs => {
            "Definition was recorded successfully; treat this tool result as authoritative."
        }
    }
}

pub fn preview_capture_rationale(locale: OutputLocale) -> &'static str {
    match locale {
        OutputLocale::ZhCn => "Human 已选择此 Preview Capture 作为该 Requirement 的适用 Evidence。",
        OutputLocale::EnUs => {
            "The Human selected this Preview Capture as applicable Evidence for the Requirement."
        }
    }
}

pub fn evidence_review_command_title(locale: OutputLocale) -> &'static str {
    match locale {
        OutputLocale::ZhCn => "独立只读证明复核",
        OutputLocale::EnUs => "Independent evidence review (read-only)",
    }
}

pub fn advance_change_instruction(locale: OutputLocale) -> &'static str {
    match locale {
        OutputLocale::ZhCn => {
            "请使用已注入的 Change 上下文推进已批准的 Running Change。只在其绑定的托管 Workspace 中工作，并持续完成实施与验证，直到 Sdable 权威状态达到 Ready；如果确实需要 Human 输入，请报告具体 blocker。必须保持已确认的 Description 与 OpenSpec 不变。"
        }
        OutputLocale::EnUs => {
            "Advance the approved Running Change using the injected Change context. Work only inside its bound managed Workspace. Continue through implementation and verification until Sdable authority reaches Ready, or report a concrete blocker that requires Human input. Preserve the confirmed Description and OpenSpec."
        }
    }
}

pub fn advance_change_summary(locale: OutputLocale) -> &'static str {
    match locale {
        OutputLocale::ZhCn => "推进当前 Change",
        OutputLocale::EnUs => "Advance current Change",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PredefinedMessage {
    pub content: &'static str,
    pub title: &'static str,
}

pub fn advance_change_command(locale: OutputLocale) -> PredefinedMessage {
    PredefinedMessage {
        content: advance_change_instruction(locale),
        title: advance_change_summary(locale),
    }
}

pub fn continue_interaction_command(locale: OutputLocale) -> PredefinedMessage {
    match locale {
        OutputLocale::ZhCn => PredefinedMessage {
            title: "处理交互并继续",
            content: "Human 已处理以下交互。请从 humanInteractions 读取已保存结果并继续当前对话；本请求不授予 Definition 确认、Accept 或恢复已停止工作的权限。",
        },
        OutputLocale::EnUs => PredefinedMessage {
            title: "Continue after interaction",
            content: "Continue after the Human processed the following interaction. Read its persisted result in humanInteractions; this request does not grant Definition confirmation, Accept, or revive stopped work.",
        },
    }
}

pub fn change_command_summary(command: PredefinedMessage, title: &str) -> String {
    format!("{} · {}", command.title, title)
}

pub fn work_round_advance_summary(locale: OutputLocale, title: &str) -> String {
    match locale {
        OutputLocale::ZhCn => format!("工作轮次自动推进 · {title}"),
        OutputLocale::EnUs => format!("WorkRound auto-advance · {title}"),
    }
}

pub fn provider_change_title(
    locale: OutputLocale,
    stage: sdable_core::authority::Stage,
    title: &str,
) -> String {
    match locale {
        OutputLocale::ZhCn => format!("Sdable：{:?} Change {title}", stage),
        OutputLocale::EnUs => format!("Sdable: {:?} Change {title}", stage),
    }
}

pub fn provider_project_title(locale: OutputLocale, title: Option<&str>) -> String {
    match (locale, title) {
        (OutputLocale::ZhCn, Some(title)) => format!("Sdable：{title}"),
        (OutputLocale::EnUs, Some(title)) => format!("Sdable: {title}"),
        (OutputLocale::ZhCn, None) => "Sdable：项目会话".into(),
        (OutputLocale::EnUs, None) => "Sdable: Project Session".into(),
    }
}

#[cfg(test)]
mod tests;
