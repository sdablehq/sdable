use super::*;
use sdable_core::error::ErrorInput;
use serde::Deserialize;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInputOption {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInputQuestion {
    pub id: String,
    pub header: String,
    pub question: String,
    pub options: Vec<UserInputOption>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInputArgs {
    pub questions: Vec<UserInputQuestion>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInputAnswer {
    pub answers: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserInputResponse {
    pub answers: BTreeMap<String, UserInputAnswer>,
    pub cancelled: bool,
}
impl UserInputArgs {
    pub fn validate(&self) -> Result<(), ErrorInput> {
        if !(1..=3).contains(&self.questions.len()) {
            return Err("Provide 1 to 3 questions".into());
        }
        let mut ids = BTreeSet::new();
        for question in &self.questions {
            let bounded = |text: &str, max| !text.trim().is_empty() && text.chars().count() <= max;
            if !bounded(&question.id, 64)
                || !question
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                || !ids.insert(&question.id)
                || !bounded(&question.header, 24)
                || !bounded(&question.question, 2000)
                || !(2..=3).contains(&question.options.len())
            {
                return Err("Invalid question id, header, text or option count".into());
            }
            let mut labels = BTreeSet::new();
            for option in &question.options {
                if !bounded(&option.label, 200)
                    || option
                        .description
                        .as_deref()
                        .is_some_and(|text| !bounded(text, 500))
                    || !labels.insert(option.label.trim())
                {
                    return Err(
                        "Options need distinct nonempty labels and any description must be short"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}

impl UserInputResponse {
    pub(crate) fn validate(&self, questions: &[UserInputQuestion]) -> Result<(), ErrorInput> {
        if self.cancelled {
            return if self.answers.is_empty() {
                Ok(())
            } else {
                Err("Cancelled input cannot contain answers".into())
            };
        }
        if self.answers.len() != questions.len() {
            return Err("Answer every question".into());
        }
        for question in questions {
            let answer = self
                .answers
                .get(&question.id)
                .ok_or("Missing question answer")?;
            if answer.answers.len() != 1
                || answer.answers[0].trim().is_empty()
                || answer.answers[0].chars().count() > 4000
            {
                return Err("Each question requires one nonempty option or custom answer".into());
            }
        }
        Ok(())
    }
}

impl SessionController {
    pub fn request_user_input(
        &self,
        session_id: &str,
        turn_id: &str,
        args: UserInputArgs,
    ) -> Result<Value, ErrorInput> {
        self.request_interaction(
            session_id,
            turn_id,
            super::super::capabilities::InteractionPayload::Questions(args),
        )
    }
}
