//! 内置 Skill Handlers
//!
//! 每个 Handler 独立实现，遵循单一职责原则

mod list_tasks;
mod list_entries;
mod search;
mod create_task;
mod create_entry;
mod complete_task;
mod delete_task;
mod help;
mod conversation;

pub use list_tasks::ListTasksHandler;
pub use list_entries::ListEntriesHandler;
pub use search::SearchHandler;
pub use create_task::CreateTaskHandler;
pub use create_entry::CreateEntryHandler;
pub use complete_task::CompleteTaskHandler;
pub use delete_task::DeleteTaskHandler;
pub use help::HelpHandler;
pub use conversation::ConversationHandler;

use super::handler::BoxedHandler;

/// 注册所有内置 Handlers
pub fn register_builtin_handlers() -> Vec<BoxedHandler> {
    vec![
        Box::new(ListTasksHandler),
        Box::new(ListEntriesHandler),
        Box::new(SearchHandler),
        Box::new(CreateTaskHandler),
        Box::new(CreateEntryHandler),
        Box::new(CompleteTaskHandler),
        Box::new(DeleteTaskHandler),
        Box::new(HelpHandler),
        Box::new(ConversationHandler),
    ]
}

