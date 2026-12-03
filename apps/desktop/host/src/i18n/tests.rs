#![cfg(test)]
use super::*;

#[test]
fn response_messages_follow_the_selected_locale() {
    assert_eq!(
        response_message(OutputLocale::ZhCn, 40_003),
        "没有找到这个 Change。"
    );
    assert_eq!(
        response_message(OutputLocale::EnUs, 40_003),
        "The Change could not be found."
    );
}

#[test]
fn generated_change_commands_follow_the_selected_locale() {
    let zh = advance_change_command(OutputLocale::ZhCn);
    assert!(zh.content.starts_with("请使用"));
    assert_eq!(zh.title, "推进当前 Change");
    assert_eq!(
        change_command_summary(zh, "修复导航"),
        "推进当前 Change · 修复导航"
    );
    let en = advance_change_command(OutputLocale::EnUs);
    assert!(en.content.starts_with("Advance"));
    assert_eq!(en.title, "Advance current Change");
    assert_eq!(
        change_command_summary(en, "Repair navigation"),
        "Advance current Change · Repair navigation"
    );
}
