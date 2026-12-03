
pub const SHARED_RULES: &str = include_str!("../../../resources/prompts/evidence-rules.md");

pub const POLICY: &str = concat!(
    include_str!("../../../resources/prompts/evidence-rules.md"),
    "\n",
    include_str!("../../../resources/prompts/evidence-review.md")
);

pub fn turn_prompt(user_template: &str) -> String {
    let mut prompt = POLICY.to_owned();
    if let Some(guidance) = crate::session_context::human_intent_guidance(user_template) {
        prompt.push_str("\n\n");
        prompt.push_str(&guidance);
    }
    prompt
}
