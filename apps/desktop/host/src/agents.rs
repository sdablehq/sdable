use serde_json::Value;
#[cfg(test)]
use std::thread;
use std::{
    collections::BTreeSet,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

mod adapter_process;
mod diagnostic_text;
pub(crate) use diagnostic_text::redact_diagnostic_text;
mod adapters;
mod session_access_blocked;
pub(crate) use session_access_blocked::{
    AgentSessionAccessReason, is_expected_session_access_block, session_access_blocked,
    session_access_reason,
};
mod authentication_required;
pub(crate) use authentication_required::{
    authentication_required, authentication_requirement, is_expected_authentication,
};
mod executable_resolution;
use executable_resolution::resolve_many_from_login_shell_blocking;
#[cfg(test)]
pub(crate) use executable_resolution::{
    resolve_from_login_shell, resolve_from_login_shell_blocking,
};
mod catalog;
mod elicitation;
mod permission;
pub use elicitation::*;
mod tool_contract;
mod tool_invocation;
mod tool_outcome;
mod tool_request;
pub use tool_outcome::{
    ToolHandler, ToolOutcome, tool_handler, tool_rejection, tool_rejection_data,
    tool_rejection_source,
};
pub(crate) use tool_outcome::{
    continue_on_git_change, decode_tool_arguments, output_schema as tool_output_schema,
};
mod tool_name;
pub use tool_contract::SdableTool;
pub(crate) use tool_invocation::{ToolInvocation, current_tool_invocation, with_tool_invocation};
pub use tool_name::ToolName;
pub(crate) use tool_request::{ToolRequestCancellation, current_tool_request, with_tool_request};
pub mod intents;
mod turn_protocol;

use adapter_process::*;
#[cfg(feature = "native-acceptance-test-support")]
pub(crate) use adapter_process::{TEST_LOGIN, TEST_SECURITY};
pub(crate) use adapter_process::{
    api_key_env_name, launch_login, load_stored_api_key, remove_stored_api_key,
    run_model_command_blocking, store_agent_api_key,
};
pub use adapters::*;
pub use catalog::*;
pub use permission::*;
pub use turn_protocol::*;

#[cfg(test)]
use adapters::{
    account_authentication_status_from_probe, parse_claude_authentication_probe,
    parse_cursor_authentication_probe, parse_opencode_credential_count, parse_opencode_models,
    parse_pi_available_providers, pi_authentication_probe_blocking,
};
#[cfg(test)]
use catalog::AGENTS;

#[cfg(test)]
mod tests;
